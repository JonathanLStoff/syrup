use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::net::{TcpStream, ToSocketAddrs};
use std::rc::Rc;
use std::time::{Duration, Instant};

use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, WindowHandle};
use syrup_audio_processors_headless::{EditorBounds, EditorWindow, PluginError};
use syrup_core::files::Location;
use syrup_events::{Timer, contain};
use wry::dpi;
use wry::http::HeaderValue;
use wry::{NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder};

use crate::assets::Pages;
use crate::bridge::Bridge;
use crate::page::{PageFiles, WebPage};
use crate::telemetry::{self, Telemetry};

const UPDATE_INTERVAL: Duration = Duration::from_millis(16);
const SERVER_WAIT: Duration = Duration::from_millis(200);
/// A page that crashes this often within [`CRASH_WINDOW`] does not start again.
const MOST_CRASHES: usize = 3;
const CRASH_WINDOW: Duration = Duration::from_secs(60);

/// Where a WebView finds the pages of the `syrup` protocol.
#[cfg(any(windows, target_os = "android"))]
pub const ORIGIN: &str = "http://syrup.localhost";
/// Where a WebView finds the pages of the `syrup` protocol.
#[cfg(not(any(windows, target_os = "android")))]
pub const ORIGIN: &str = "syrup://localhost";

/// Phones lay out pages for a computer screen unless the page asks for its real size.
#[cfg(any(target_os = "android", target_os = "ios"))]
const PHONE: &[&str] = &[include_str!("../assets/phone.js")];
#[cfg(not(any(target_os = "android", target_os = "ios")))]
const PHONE: &[&str] = &[];

/// Whether something listens at a web address.
fn answers(url: &str) -> bool {
    let address = url.split_once("://").map_or(url, |(_, rest)| rest);
    let address = address.split('/').next().unwrap_or_default();
    let addresses = address
        .to_socket_addrs()
        .or_else(|_| (address, 80).to_socket_addrs());
    addresses.is_ok_and(|mut addresses| {
        addresses.any(|address| TcpStream::connect_timeout(&address, SERVER_WAIT).is_ok())
    })
}

/// What a page needs to start, and to start again after a crash.
#[derive(Clone)]
pub(crate) struct Setup {
    pub(crate) vendor: String,
    pub(crate) plugin: String,
    pub(crate) pages: Pages,
    pub(crate) dev_server: Option<String>,
    pub(crate) telemetry: Telemetry,
    pub(crate) scripts: Vec<String>,
    pub(crate) is_isolated: bool,
}

impl Setup {
    pub(crate) fn page(&self, bridge: &Rc<Bridge>, post: &str, connections: &str) -> WebPage {
        let server = self.dev_server.as_deref().filter(|url| answers(url));
        let telemetry = format!("{ORIGIN}{}", telemetry::PATH);
        let start = bridge.script(&self.plugin, &telemetry, &self.telemetry.names(), post);
        WebPage {
            bridge: Rc::clone(bridge),
            scripts: [start]
                .into_iter()
                .chain(
                    PHONE
                        .iter()
                        .map(|&script| script.replace("__SYRUP_POST__", post)),
                )
                .chain(self.scripts.clone())
                .collect(),
            files: PageFiles {
                pages: self.pages,
                telemetry: self.telemetry.clone(),
                server: server.and_then(|server| HeaderValue::from_str(server).ok()),
                connections: connections.to_owned(),
            },
            origin: server.unwrap_or(ORIGIN).to_owned(),
        }
    }

    /// The page that takes the place of one that keeps crashing.
    fn stopped(&self) -> Self {
        Self {
            pages: Pages::Stopped,
            dev_server: None,
            scripts: Vec::new(),
            ..self.clone()
        }
    }
}

struct Parent(RawWindowHandle);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: the host keeps the parent window until the editor closes.
        Ok(unsafe { WindowHandle::borrow_raw(self.0) })
    }
}

fn rect(bounds: EditorBounds) -> Rect {
    #[cfg(target_vendor = "apple")]
    return Rect {
        position: dpi::LogicalPosition::new(0, 0).into(),
        size: dpi::LogicalSize::new(bounds.width, bounds.height).into(),
    };
    #[cfg(not(target_vendor = "apple"))]
    Rect {
        position: dpi::PhysicalPosition::new(0, 0).into(),
        size: dpi::PhysicalSize::new(bounds.width, bounds.height).into(),
    }
}

/// Runs what GTK has waiting. The host's loop does not know about GTK.
#[cfg(target_os = "linux")]
pub(crate) fn run_gtk() {
    for _ in 0..100 {
        if !gtk::events_pending() {
            break;
        }
        gtk::main_iteration_do(false);
    }
}

/// The WebView2 arguments that let test tools drive the page of a debug build, through the port in
/// `SYRUP_WEBVIEW_DEBUG_PORT`.
#[cfg(all(windows, debug_assertions))]
pub fn debug_arguments() -> Option<String> {
    let port: u16 = std::env::var("SYRUP_WEBVIEW_DEBUG_PORT")
        .ok()?
        .parse()
        .ok()?;
    Some(format!(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
         --remote-debugging-port={port}"
    ))
}

fn is_from(url: &str, origin: &str) -> bool {
    url.strip_prefix(origin)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#']))
}

/// Notices when the process behind the page ends. Without it, a crashed page stays blank.
#[cfg(windows)]
fn watch(web: &WebView, has_crashed: &Rc<Cell<bool>>) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED as BROWSER,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED as RENDERER,
    };
    let has_crashed = Rc::clone(has_crashed);
    let handler = webview2_com::ProcessFailedEventHandler::create(Box::new(move |_, event| {
        if let Some(event) = event {
            let mut kind = BROWSER;
            // SAFETY: the event is valid during this call, and `kind` outlives it.
            unsafe { event.ProcessFailedKind(&mut kind) }?;
            if kind == BROWSER || kind == RENDERER {
                has_crashed.set(true);
            }
        }
        Ok(())
    }));
    let view = wry::WebViewExtWindows::webview(web);
    let mut token = 0;
    // SAFETY: the view is alive, and it keeps the handler until it closes.
    let _ = unsafe { view.add_ProcessFailed(&handler, &mut token) };
}

struct View {
    web: WebView,
    _context: WebContext,
}

struct Shared {
    setup: Setup,
    parent: RawWindowHandle,
    bridge: Rc<Bridge>,
    /// Empty while a new page is being made. Some systems run timers during that time.
    view: RefCell<Option<Rc<View>>>,
    bounds: Cell<EditorBounds>,
    is_visible: Cell<bool>,
    has_crashed: Rc<Cell<bool>>,
    crashes: RefCell<VecDeque<Instant>>,
    is_stopped: Cell<bool>,
    #[cfg(any(target_os = "android", target_os = "ios"))]
    color: Rc<Cell<Option<wry::RGBA>>>,
}

/// The color in a message of `phone.js`.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn page_color(message: &str) -> Option<wry::RGBA> {
    let mut parts = message.strip_prefix("color ")?.split(' ');
    let mut part = || parts.next()?.parse().ok();
    Some((part()?, part()?, part()?, 255))
}

/// A page in a plugin window. It starts again when the process of the WebView ends.
pub(crate) struct Live {
    _updates: Timer,
    shared: Rc<Shared>,
}

impl Live {
    pub(crate) fn open(
        setup: &Setup,
        window: EditorWindow,
        bridge: &Rc<Bridge>,
    ) -> Result<Self, PluginError> {
        let shared = Rc::new(Shared {
            setup: setup.clone(),
            parent: window.parent,
            bridge: Rc::clone(bridge),
            view: RefCell::default(),
            bounds: Cell::new(window.bounds),
            is_visible: Cell::new(true),
            has_crashed: Rc::default(),
            crashes: RefCell::default(),
            is_stopped: Cell::new(false),
            #[cfg(any(target_os = "android", target_os = "ios"))]
            color: Rc::default(),
        });
        shared.start(setup)?;
        let updates = Timer::start(UPDATE_INTERVAL, {
            let shared = Rc::downgrade(&shared);
            move || {
                #[cfg(target_os = "linux")]
                run_gtk();
                if let Some(shared) = shared.upgrade() {
                    shared.update();
                }
            }
        });
        Ok(Self {
            _updates: updates,
            shared,
        })
    }

    pub(crate) fn set_bounds(&self, bounds: EditorBounds) {
        self.shared.bounds.set(bounds);
        if let Some(view) = self.shared.view() {
            let _ = view.web.set_bounds(rect(bounds));
            let _ = view.web.zoom(bounds.zoom);
        }
    }

    pub(crate) fn set_visible(&self, visible: bool) {
        self.shared.is_visible.set(visible);
        if let Some(view) = self.shared.view() {
            let _ = view.web.set_visible(visible);
        }
    }
}

impl Shared {
    fn view(&self) -> Option<Rc<View>> {
        self.view.borrow().clone()
    }

    fn start(&self, setup: &Setup) -> Result<(), PluginError> {
        let started = self.bounds.get();
        let view = self.build(setup, started)?;
        let bounds = self.bounds.get();
        if bounds != started {
            let _ = view.web.set_bounds(rect(bounds));
        }
        if bounds.zoom != 1.0 {
            let _ = view.web.zoom(bounds.zoom);
        }
        if !self.is_visible.get() {
            let _ = view.web.set_visible(false);
        }
        *self.view.borrow_mut() = Some(Rc::new(view));
        Ok(())
    }

    fn update(&self) {
        if self.has_crashed.take() {
            self.recover();
        }
        let Some(view) = self.view() else {
            return;
        };
        #[cfg(any(target_os = "android", target_os = "ios"))]
        if let Some(color) = self.color.take() {
            let _ = view.web.set_background_color(color);
        }
        if self.bridge.takes_focus_away() {
            let _ = view.web.focus_parent();
        }
        for script in self.bridge.update() {
            let _ = view.web.evaluate_script(&script);
        }
    }

    /// Makes a new page in place of the crashed one, or a message once it crashes too often.
    fn recover(&self) {
        self.bridge.unload();
        let crashed = self.view.take();
        drop(crashed);
        if self.is_stopped.get() {
            return;
        }
        let now = Instant::now();
        let mut crashes = self.crashes.borrow_mut();
        crashes.retain(|crash| now.duration_since(*crash) < CRASH_WINDOW);
        crashes.push_back(now);
        self.is_stopped.set(crashes.len() >= MOST_CRASHES);
        drop(crashes);
        let started = if self.is_stopped.get() {
            self.start(&self.setup.stopped())
        } else {
            self.start(&self.setup)
        };
        if started.is_err() {
            self.has_crashed.set(true);
        }
    }

    fn build(&self, setup: &Setup, bounds: EditorBounds) -> Result<View, PluginError> {
        #[cfg(target_os = "linux")]
        gtk::init()?;
        #[cfg(windows)]
        wry::webview_version()?;
        let name = if setup.is_isolated {
            format!("{} WebView", setup.plugin)
        } else {
            "SYRUP WebView".to_owned()
        };
        let folder = Location::LocalData.for_product(&setup.vendor, &name)?;
        let mut context = WebContext::new(Some(folder));
        let page = setup.page(&self.bridge, "(text) => window.ipc.postMessage(text)", "");
        let parent = Parent(self.parent);
        let builder = page.scripts.iter().fold(
            WebViewBuilder::new_with_web_context(&mut context),
            |builder, script| builder.with_initialization_script(script),
        );
        #[cfg(all(windows, debug_assertions))]
        let builder = match debug_arguments() {
            Some(arguments) => {
                wry::WebViewBuilderExtWindows::with_additional_browser_args(builder, arguments)
            }
            None => builder,
        };
        #[cfg(target_vendor = "apple")]
        let builder =
            wry::WebViewBuilderExtDarwin::with_on_web_content_process_terminate_handler(builder, {
                let has_crashed = Rc::clone(&self.has_crashed);
                move || has_crashed.set(true)
            });
        let (files, origin) = (page.files, page.origin);
        let web = builder
            .with_bounds(rect(bounds))
            .with_custom_protocol("syrup".to_owned(), move |_, request| {
                files.respond(&request)
            })
            .with_ipc_handler({
                let bridge = Rc::clone(&self.bridge);
                let origin = origin.clone();
                #[cfg(any(target_os = "android", target_os = "ios"))]
                let page_color_changed = Rc::clone(&self.color);
                move |request| {
                    if is_from(&request.uri().to_string(), &origin) {
                        #[cfg(any(target_os = "android", target_os = "ios"))]
                        if let Some(color) = page_color(request.body()) {
                            page_color_changed.set(Some(color));
                            return;
                        }
                        contain(|| {
                            bridge.message(request.body());
                        });
                    }
                }
            })
            .with_navigation_handler({
                let origin = origin.clone();
                move |url| is_from(&url, &origin)
            })
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_back_forward_navigation_gestures(false)
            .with_hotkeys_zoom(false)
            .with_accept_first_mouse(true)
            .with_focused(false)
            .with_background_color((24, 24, 27, 255))
            .with_devtools(cfg!(debug_assertions))
            .with_url(format!("{origin}/"));
        #[cfg(target_os = "ios")]
        let web = web.build(&parent)?;
        #[cfg(not(target_os = "ios"))]
        let web = web.build_as_child(&parent)?;
        #[cfg(windows)]
        watch(&web, &self.has_crashed);
        Ok(View {
            web,
            _context: context,
        })
    }
}
