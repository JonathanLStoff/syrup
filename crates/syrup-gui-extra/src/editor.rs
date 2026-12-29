use std::any::Any;
use std::cell::RefCell;
use std::net::{TcpStream, ToSocketAddrs};
use std::rc::Rc;
use std::time::Duration;

use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, WindowHandle};
use syrup_audio_processors_headless::{
    Editor, EditorBounds, EditorHost, EditorWindow, PluginError, PresetManager,
};
use syrup_core::files::Location;
use syrup_core::json::Value;
use syrup_events::{Timer, contain};
use wry::dpi;
use wry::http::HeaderValue;
use wry::{NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder};

use crate::assets::{Files, Pages};
use crate::bridge::{Bridge, Receive, WebEvents};
#[cfg(windows)]
use crate::controls::Controls;
use crate::page::{PageFiles, WebPage};
use crate::presets::SharedPresets;
use crate::telemetry::{self, Telemetry};

const UPDATE_INTERVAL: Duration = Duration::from_millis(16);
const SERVER_WAIT: Duration = Duration::from_millis(200);

#[cfg(any(windows, target_os = "android"))]
const ORIGIN: &str = "http://syrup.localhost";
#[cfg(not(any(windows, target_os = "android")))]
const ORIGIN: &str = "syrup://localhost";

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

enum Shown {
    Page {
        _updates: Timer,
        view: Rc<WebView>,
        _context: WebContext,
    },
    #[cfg(windows)]
    Controls(Controls),
}

struct Open {
    bridge: Rc<Bridge>,
    shown: Shown,
}

/// A plugin window that shows a web page, such as a React app.
pub struct WebEditor {
    vendor: String,
    plugin: String,
    size: (u32, u32),
    limits: Option<((u32, u32), (u32, u32))>,
    pages: Pages,
    dev_server: Option<String>,
    events: WebEvents,
    receive: Option<Receive>,
    telemetry: Telemetry,
    scripts: Vec<String>,
    presets: Option<SharedPresets>,
    is_isolated: bool,
    open: Option<Open>,
}

impl std::fmt::Debug for WebEditor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WebEditor")
            .field("plugin", &self.plugin)
            .field("size", &self.size)
            .field("is_open", &self.open.is_some())
            .finish_non_exhaustive()
    }
}

impl WebEditor {
    /// Shows `index.html` from `files`, which pairs each path with its contents.
    ///
    /// The vendor names the folder on this computer where the WebView keeps its data. Plugins of
    /// one vendor share it, which saves memory.
    pub fn new(vendor: &str, plugin: &str, files: Files) -> Self {
        Self {
            vendor: vendor.to_owned(),
            plugin: plugin.to_owned(),
            size: (640, 400),
            limits: None,
            pages: Pages::Files(files),
            dev_server: None,
            events: WebEvents::default(),
            receive: None,
            telemetry: Telemetry::default(),
            scripts: Vec::new(),
            presets: None,
            is_isolated: false,
            open: None,
        }
    }

    /// Shows a page with a control for every parameter.
    pub fn generic(vendor: &str, plugin: &str) -> Self {
        Self {
            pages: Pages::Generic,
            ..Self::new(vendor, plugin, &[]).resizable((320, 200), (1600, 1200))
        }
    }

    /// Adds keys that play the plugin to the page of [`WebEditor::generic`].
    pub fn with_keyboard(self) -> Self {
        self.script("window.syrupHasKeyboard = true")
    }

    /// Runs the page apart from the vendor's other plugins, with its own stored data. This uses
    /// more memory.
    pub fn isolated(mut self) -> Self {
        self.is_isolated = true;
        self
    }

    /// The first size of the window, in points.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.size = (width, height);
        self
    }

    /// Lets the user resize the window between two sizes, in points.
    pub fn resizable(mut self, smallest: (u32, u32), largest: (u32, u32)) -> Self {
        let largest = (largest.0.max(smallest.0), largest.1.max(smallest.1));
        self.limits = Some((smallest, largest));
        self
    }

    /// Loads the page from a local server such as `http://localhost:5173` in debug builds, so
    /// that changes appear without rebuilding. Release builds ignore it, and debug builds show
    /// the embedded files when the server does not run.
    pub fn dev_server(mut self, url: &str) -> Self {
        if cfg!(debug_assertions) {
            self.dev_server = Some(url.trim_end_matches('/').to_owned());
        }
        self
    }

    /// Receives what the page sends with `syrup.send(name, data)`.
    pub fn on_message(mut self, receive: impl Fn(&str, &Value, &WebEvents) + 'static) -> Self {
        self.receive = Some(Rc::new(receive));
        self
    }

    /// Lets the page list, load and save presets, for example with `<syrup-preset-bar>`.
    pub fn presets(mut self, presets: Rc<RefCell<PresetManager>>) -> Self {
        self.presets = Some(presets);
        self
    }

    /// Runs JavaScript in every page before the page's own scripts.
    pub fn script(mut self, script: &str) -> Self {
        self.scripts.push(script.to_owned());
        self
    }

    /// Offers live numbers, such as levels or a waveform, under a name.
    ///
    /// While the page shows them, `read` is called for every frame and appends the
    /// current numbers. Some systems call it on a thread of the WebView. It stops while the window is hidden.
    pub fn telemetry(self, name: &str, read: impl FnMut(&mut Vec<f32>) + Send + 'static) -> Self {
        self.telemetry.add(name, Box::new(read));
        self
    }

    /// Prepares the page for a WebView that another library made.
    ///
    /// `post` is a JavaScript function that sends a text to [`WebPage::message`], and
    /// `connections` lists what else the page may connect to, as in a content security policy.
    pub fn page(&self, host: Rc<dyn EditorHost>, post: &str, connections: &str) -> WebPage {
        self.page_for(&Rc::new(self.bridge(host)), post, connections)
    }

    fn bridge(&self, host: Rc<dyn EditorHost>) -> Bridge {
        let (events, receive) = (self.events.clone(), self.receive.clone());
        Bridge::new(host, events, receive, self.presets.clone())
    }

    fn page_for(&self, bridge: &Rc<Bridge>, post: &str, connections: &str) -> WebPage {
        let server = self.dev_server.as_deref().filter(|url| answers(url));
        let telemetry = format!("{ORIGIN}{}", telemetry::PATH);
        let start = bridge.script(&self.plugin, &telemetry, &self.telemetry.names(), post);
        WebPage {
            bridge: Rc::clone(bridge),
            scripts: [start].into_iter().chain(self.scripts.clone()).collect(),
            files: PageFiles {
                pages: self.pages,
                telemetry: self.telemetry.clone(),
                server: server.and_then(|server| HeaderValue::from_str(server).ok()),
                connections: connections.to_owned(),
            },
            origin: server.unwrap_or(ORIGIN).to_owned(),
        }
    }

    /// Sends events to the page.
    pub fn events(&self) -> WebEvents {
        self.events.clone()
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
fn run_gtk() {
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

impl Editor for WebEditor {
    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn can_resize(&self) -> bool {
        self.limits.is_some()
    }

    fn constrain(&self, width: u32, height: u32) -> (u32, u32) {
        match self.limits {
            Some((smallest, largest)) => (
                width.clamp(smallest.0, largest.0),
                height.clamp(smallest.1, largest.1),
            ),
            None => self.size,
        }
    }

    fn open(&mut self, window: EditorWindow, host: Rc<dyn EditorHost>) -> Result<(), PluginError> {
        let bridge = Rc::new(self.bridge(host));
        let page = self.open_page(window, &bridge);
        #[cfg(windows)]
        let page = page.or_else(|error| self.open_controls(window, &bridge, error));
        self.open = Some(Open {
            shown: page?,
            bridge,
        });
        Ok(())
    }

    fn close(&mut self) {
        if let Some(open) = self.open.take() {
            open.bridge.release();
            drop(open);
            #[cfg(target_os = "linux")]
            run_gtk();
        }
    }

    fn set_bounds(&mut self, bounds: EditorBounds) {
        match self.open.as_ref().map(|open| &open.shown) {
            Some(Shown::Page { view, .. }) => {
                let _ = view.set_bounds(rect(bounds));
                let _ = view.zoom(bounds.zoom);
            }
            #[cfg(windows)]
            Some(Shown::Controls(controls)) => controls.set_bounds(bounds),
            None => {}
        }
    }

    fn set_visible(&mut self, visible: bool) {
        match self.open.as_ref().map(|open| &open.shown) {
            Some(Shown::Page { view, .. }) => {
                let _ = view.set_visible(visible);
            }
            #[cfg(windows)]
            Some(Shown::Controls(controls)) => controls.set_visible(visible),
            None => {}
        }
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn Any> {
        Some(self)
    }
}

impl WebEditor {
    #[cfg(windows)]
    fn open_controls(
        &self,
        window: EditorWindow,
        bridge: &Rc<Bridge>,
        error: PluginError,
    ) -> Result<Shown, PluginError> {
        let is_missing = wry::webview_version().is_err();
        let message = if is_missing {
            let until_then = if bridge.params().is_empty() {
                ""
            } else {
                " Until then, you can use these controls."
            };
            format!(
                "{} needs Microsoft WebView2 to show its window. Install it, then open this \
                 window again.{until_then}",
                self.plugin
            )
        } else {
            format!("The window of {} could not open: {error}", self.plugin)
        };
        Controls::open(window, Rc::clone(bridge), &message, is_missing)
            .map(Shown::Controls)
            .ok_or(error)
    }

    fn open_page(&self, window: EditorWindow, bridge: &Rc<Bridge>) -> Result<Shown, PluginError> {
        #[cfg(target_os = "linux")]
        gtk::init()?;
        #[cfg(windows)]
        wry::webview_version()?;
        let name = if self.is_isolated {
            format!("{} WebView", self.plugin)
        } else {
            "SYRUP WebView".to_owned()
        };
        let folder = Location::LocalData.for_product(&self.vendor, &name)?;
        let mut context = WebContext::new(Some(folder));
        let page = self.page_for(bridge, "(text) => window.ipc.postMessage(text)", "");
        let parent = Parent(window.parent);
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
        let (files, origin) = (page.files, page.origin);
        let view = builder
            .with_bounds(rect(window.bounds))
            .with_custom_protocol("syrup".to_owned(), move |_, request| {
                files.respond(&request)
            })
            .with_ipc_handler({
                let bridge = Rc::clone(bridge);
                let origin = origin.clone();
                move |request| {
                    if is_from(&request.uri().to_string(), &origin) {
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
            .with_url(format!("{origin}/"))
            .build_as_child(&parent)?;
        let view = Rc::new(view);
        let updates = Timer::start(UPDATE_INTERVAL, {
            let (view, bridge) = (Rc::downgrade(&view), Rc::clone(bridge));
            move || {
                #[cfg(target_os = "linux")]
                run_gtk();
                let Some(view) = view.upgrade() else {
                    return;
                };
                if bridge.takes_focus_away() {
                    let _ = view.focus_parent();
                }
                for script in bridge.update() {
                    let _ = view.evaluate_script(&script);
                }
            }
        });
        Ok(Shown::Page {
            _updates: updates,
            view,
            _context: context,
        })
    }
}
