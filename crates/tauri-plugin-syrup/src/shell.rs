use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use syrup_audio_plugin_client::app::App;
use syrup_audio_processors_headless::{
    Editor, EditorHost, ParamEdit, ParamStore, Plugin, PluginError,
};
use syrup_events::contain;
use syrup_gui_extra::http::{Request, Response};
use syrup_gui_extra::{PageFiles, WebEditor, WebEvents, WebPage};
use tauri::window::Color;
use tauri::{AppHandle, LogicalSize, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::phone::{self, PhoneFiles};
use crate::{CONNECTIONS, POST};

pub(crate) const MAIN: &str = "main";
pub(crate) const SETTINGS: &str = "syrup-settings";
const UPDATE_INTERVAL: Duration = Duration::from_millis(16);
const DEVICE_INTERVAL: Duration = Duration::from_millis(500);
/// Phones end an app without a word, so it saves while it runs.
const SAVE_INTERVAL: Option<Duration> = if cfg!(mobile) {
    Some(Duration::from_secs(2))
} else {
    None
};

thread_local! {
    static SHELL: RefCell<Option<Rc<dyn Running>>> = const { RefCell::new(None) };
}

#[derive(Clone)]
enum WindowFiles {
    Page(PageFiles),
    Phone(PhoneFiles),
}

/// The files of each window, by its label.
#[derive(Clone, Default)]
pub(crate) struct Files(Arc<Mutex<Vec<(String, WindowFiles)>>>);

impl Files {
    fn list(&self) -> MutexGuard<'_, Vec<(String, WindowFiles)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn respond(
        &self,
        label: &str,
        request: &Request<Vec<u8>>,
    ) -> Option<Response<Cow<'static, [u8]>>> {
        let files = {
            let list = self.list();
            let (_, files) = list.iter().find(|(window, _)| window == label)?;
            files.clone()
        };
        Some(match files {
            WindowFiles::Page(files) => files.respond(request),
            WindowFiles::Phone(files) => files.respond(request),
        })
    }

    fn set(&self, label: &str, files: WindowFiles) {
        let mut list = self.list();
        list.retain(|(window, _)| window != label);
        list.push((label.to_owned(), files));
    }
}

/// Whether two addresses share scheme, host and port. `Url::origin` never matches for the `syrup`
/// scheme.
fn is_same_place(one: &Url, other: &Url) -> bool {
    let place = |url: &Url| {
        let host = url.host_str().map(str::to_owned);
        (url.scheme().to_owned(), host, url.port_or_known_default())
    };
    place(one) == place(other)
}

/// A page with what it needs, before its window opens.
struct Content {
    page: WebPage,
    events: WebEvents,
    /// The page's host resizes this window.
    window: Rc<RefCell<Option<WebviewWindow>>>,
    editor: Box<dyn Editor>,
}

/// An open page. Computers give each its own window, and phones show all in one.
struct Pane {
    label: &'static str,
    page: WebPage,
    window: WebviewWindow,
    events: WebEvents,
    /// Keeps what the page's callbacks use.
    _editor: Box<dyn Editor>,
}

struct Shell<P: Plugin> {
    app: RefCell<App<P>>,
    handle: AppHandle,
    files: Files,
    panes: RefCell<Vec<Rc<Pane>>>,
    wants_settings: Rc<Cell<bool>>,
    polled: Cell<Instant>,
    saved: Cell<Instant>,
    is_running: Arc<AtomicBool>,
}

trait Running {
    #[cfg(desktop)]
    fn ask_for_settings(&self);
    fn message(&self, label: &str, text: &str);
    fn update(&self);
    fn close(&self, label: &str);
}

struct Host {
    params: ParamStore,
    window: Rc<RefCell<Option<WebviewWindow>>>,
    wants_settings: Rc<Cell<bool>>,
}

impl EditorHost for Host {
    fn params(&self) -> &ParamStore {
        &self.params
    }

    fn edit(&self, edit: ParamEdit) {
        self.params.edit(edit);
    }

    fn request_size(&self, width: u32, height: u32) -> bool {
        let window = self.window.borrow();
        let resize = |window: &WebviewWindow| window.set_size(LogicalSize::new(width, height));
        cfg!(desktop) && window.as_ref().is_some_and(|window| resize(window).is_ok())
    }

    fn wants_keyboard(&self) -> bool {
        false
    }

    fn show_menu(&self, _index: Option<usize>, _x: u32, _y: u32) -> bool {
        self.wants_settings.set(true);
        true
    }
}

/// Where the plugin keeps its state. Computers use the same folder as the other standalone shell.
#[cfg(desktop)]
fn folder<P: Plugin>(_: &AppHandle) -> Result<PathBuf, PluginError> {
    let descriptor = P::descriptor();
    let settings = syrup_core::files::Location::Settings;
    Ok(settings.for_product(&descriptor.vendor, &descriptor.name)?)
}

#[cfg(mobile)]
#[allow(clippy::extra_unused_type_parameters)]
fn folder<P: Plugin>(handle: &AppHandle) -> Result<PathBuf, PluginError> {
    use tauri::Manager;
    let folder = handle.path().app_config_dir()?;
    std::fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// Opens the app from the first message of the loop. Tauri locks its plugins while it reports an
/// event to one, and a new window needs them.
pub(crate) fn start<P: Plugin>(handle: &AppHandle, files: &Files) {
    let is_running = Arc::new(AtomicBool::new(true));
    let open = {
        let (handle, files, is_running) = (handle.clone(), files.clone(), is_running.clone());
        move || {
            let mut result = Ok(());
            contain(|| result = open::<P>(&handle, &files, is_running));
            if let Err(error) = result {
                eprintln!("SYRUP could not open the app: {error}");
                handle.exit(1);
            }
        }
    };
    let updates = std::thread::Builder::new().name("syrup-updates".to_owned());
    let sender = handle.clone();
    let started = updates.spawn(move || {
        if sender.run_on_main_thread(open).is_ok() {
            send_updates(&sender, &is_running);
        }
    });
    if let Err(error) = started {
        eprintln!("SYRUP could not open the app: {error}");
        handle.exit(1);
    }
}

/// Updates the windows until the app ends. A busy main thread gets one update at a time.
fn send_updates(handle: &AppHandle, is_running: &AtomicBool) {
    let is_waiting = Arc::new(AtomicBool::new(false));
    while is_running.load(Ordering::Acquire) {
        std::thread::sleep(UPDATE_INTERVAL);
        if is_waiting.swap(true, Ordering::AcqRel) {
            continue;
        }
        let is_waiting = Arc::clone(&is_waiting);
        let sent = handle.run_on_main_thread(move || {
            is_waiting.store(false, Ordering::Release);
            with_shell(|shell| shell.update());
        });
        if sent.is_err() {
            return;
        }
    }
}

fn open<P: Plugin>(
    handle: &AppHandle,
    files: &Files,
    is_running: Arc<AtomicBool>,
) -> Result<(), PluginError> {
    let app = App::<P>::open(&folder::<P>(handle)?)?;
    let is_asked = std::env::args_os().any(|argument| argument == "--settings");
    let shell = Rc::new(Shell {
        wants_settings: Rc::new(Cell::new(is_asked || app.needs_settings())),
        app: RefCell::new(app),
        handle: handle.clone(),
        files: files.clone(),
        panes: RefCell::default(),
        polled: Cell::new(Instant::now()),
        saved: Cell::new(Instant::now()),
        is_running,
    });
    #[cfg(desktop)]
    add_menu(handle)?;
    shell.open_main()?;
    SHELL.set(Some(shell));
    Ok(())
}

#[cfg(desktop)]
fn add_menu(handle: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
    let settings = "Audio and MIDI settings…";
    let settings = MenuItem::with_id(handle, SETTINGS, settings, true, None::<&str>)?;
    let quit = PredefinedMenuItem::quit(handle, None)?;
    let options = Submenu::with_items(handle, "Options", true, &[&settings, &quit])?;
    let menu = if cfg!(target_os = "macos") {
        Menu::default(handle)?
    } else {
        Menu::new(handle)?
    };
    menu.append(&options)?;
    handle.set_menu(menu)?;
    handle.on_menu_event(|_, event| {
        if event.id() == SETTINGS {
            with_shell(|shell| shell.ask_for_settings());
        }
    });
    Ok(())
}

fn with_shell(run: impl FnOnce(&dyn Running)) {
    if let Some(shell) = SHELL.with_borrow(Clone::clone) {
        contain(|| run(&*shell));
    }
}

pub(crate) fn message(label: &str, text: &str) {
    with_shell(|shell| shell.message(label, text));
}

pub(crate) fn closed(handle: &AppHandle, label: &str) {
    with_shell(|shell| shell.close(label));
    if label == MAIN {
        handle.exit(0);
    }
}

pub(crate) fn stop() {
    drop(SHELL.take());
}

impl<P: Plugin> Shell<P> {
    fn open_main(&self) -> Result<(), PluginError> {
        let (editor, name, params) = {
            let mut app = self.app.borrow_mut();
            let editor = app.editor().ok_or("the plugin has no window")?;
            (editor, app.descriptor().name.clone(), app.params().clone())
        };
        if cfg!(mobile) {
            self.open_phone(&name, params, editor)
        } else {
            self.open_window(MAIN, &name, params, editor)
        }
    }

    fn settings(&self) -> Result<(ParamStore, Box<dyn Editor>), PluginError> {
        let editor = Box::new(self.app.borrow().settings());
        Ok((ParamStore::new(Vec::new())?, editor))
    }

    fn open_settings(&self) -> Result<(), PluginError> {
        let pane = self.pane(SETTINGS);
        if cfg!(mobile) {
            if let Some(pane) = pane {
                pane.window.eval(phone::OPEN_SETTINGS)?;
            }
            return Ok(());
        }
        if let Some(pane) = pane {
            pane.window.set_focus()?;
            return Ok(());
        }
        let (params, editor) = self.settings()?;
        self.open_window(SETTINGS, "Audio and MIDI settings", params, editor)
    }

    fn content(
        &self,
        params: ParamStore,
        mut editor: Box<dyn Editor>,
        post: &str,
    ) -> Result<Content, PluginError> {
        let window = Rc::default();
        let host = Rc::new(Host {
            params,
            window: Rc::clone(&window),
            wants_settings: Rc::clone(&self.wants_settings),
        });
        let web = editor.as_any_mut().and_then(|editor| editor.downcast_mut());
        let web: &mut WebEditor = web.ok_or("Tauri can only show a WebEditor")?;
        Ok(Content {
            page: web.page(host, post, CONNECTIONS),
            events: web.events(),
            window,
            editor,
        })
    }

    fn add(&self, label: &'static str, content: Content, window: &WebviewWindow) {
        content.window.replace(Some(window.clone()));
        self.panes.borrow_mut().push(Rc::new(Pane {
            label,
            page: content.page,
            window: window.clone(),
            events: content.events,
            _editor: content.editor,
        }));
    }

    fn open_phone(
        &self,
        name: &str,
        params: ParamStore,
        editor: Box<dyn Editor>,
    ) -> Result<(), PluginError> {
        let main = self.content(params, editor, phone::POST)?;
        let (params, editor) = self.settings()?;
        let settings = self.content(params, editor, phone::POST)?;
        let is_asked = self.wants_settings.take();
        let files = PhoneFiles::new(name, &main.page, &settings.page, is_asked);
        self.files.set(MAIN, WindowFiles::Phone(files));
        let url: Url = phone::url().parse()?;
        let places = [url.clone(), main.page.url().parse()?];
        let window = WebviewWindowBuilder::new(&self.handle, MAIN, WebviewUrl::CustomProtocol(url))
            .on_navigation(move |to| places.iter().any(|place| is_same_place(to, place)))
            .background_color(Color(24, 24, 27, 255))
            .initialization_script_for_all_frames(phone::scripts(MAIN, &main.page))
            .initialization_script_for_all_frames(phone::scripts(SETTINGS, &settings.page))
            .build()?;
        self.add(MAIN, main, &window);
        self.add(SETTINGS, settings, &window);
        Ok(())
    }

    fn open_window(
        &self,
        label: &'static str,
        title: &str,
        params: ParamStore,
        editor: Box<dyn Editor>,
    ) -> Result<(), PluginError> {
        let content = self.content(params, editor, POST)?;
        let page = &content.page;
        self.files.set(label, WindowFiles::Page(page.files()));
        let url: Url = page.url().parse()?;
        let builder =
            WebviewWindowBuilder::new(&self.handle, label, WebviewUrl::CustomProtocol(url.clone()))
                .on_navigation(move |to| is_same_place(to, &url));
        let builder = page.scripts().iter().fold(builder, |builder, script| {
            builder.initialization_script(script)
        });
        #[cfg(desktop)]
        let builder = {
            let editor = &content.editor;
            let size = |(width, height): (u32, u32)| (f64::from(width), f64::from(height));
            let (width, height) = size(editor.size());
            let least = size(editor.constrain(0, 0));
            let most = size(editor.constrain(u32::MAX, u32::MAX));
            builder
                .title(title)
                .inner_size(width, height)
                .min_inner_size(least.0, least.1)
                .max_inner_size(most.0, most.1)
                .resizable(editor.can_resize())
        };
        #[cfg(mobile)]
        let _ = title;
        #[cfg(all(windows, debug_assertions))]
        let builder = match syrup_gui_extra::debug_arguments() {
            Some(arguments) => builder.additional_browser_args(&arguments),
            None => builder,
        };
        let window = builder.build()?;
        #[cfg(desktop)]
        {
            let (width, height) = content.editor.size();
            window.set_size(LogicalSize::new(width, height))?;
        }
        self.add(label, content, &window);
        Ok(())
    }

    fn pane(&self, label: &str) -> Option<Rc<Pane>> {
        let panes = self.panes.borrow();
        panes.iter().find(|pane| pane.label == label).cloned()
    }
}

impl<P: Plugin> Running for Shell<P> {
    #[cfg(desktop)]
    fn ask_for_settings(&self) {
        self.wants_settings.set(true);
    }

    fn message(&self, label: &str, text: &str) {
        if let Some(pane) = self.pane(label) {
            pane.page.message(text);
        }
    }

    fn update(&self) {
        if !cfg!(any(windows, target_vendor = "apple")) {
            syrup_events::pump();
        }
        if self.wants_settings.take()
            && let Err(error) = self.open_settings()
        {
            eprintln!("SYRUP could not open the settings: {error}");
        }
        if self.polled.get().elapsed() >= DEVICE_INTERVAL {
            self.polled.set(Instant::now());
            let settings = self.pane(SETTINGS);
            let events = settings.as_ref().map(|pane| &pane.events);
            self.app.borrow().poll(events);
        }
        if SAVE_INTERVAL.is_some_and(|interval| self.saved.get().elapsed() >= interval) {
            self.saved.set(Instant::now());
            self.app.borrow().save();
        }
        let panes = self.panes.borrow().clone();
        for pane in panes {
            for script in pane.page.update() {
                let script = if cfg!(mobile) {
                    phone::run(pane.label, &script)
                } else {
                    script
                };
                let _ = pane.window.eval(script);
            }
        }
    }

    fn close(&self, label: &str) {
        let panes = self.panes.take();
        let (closed, open) = panes
            .into_iter()
            .partition::<Vec<_>, _>(|pane| pane.window.label() == label);
        self.panes.replace(open);
        for pane in closed {
            pane.page.release();
        }
    }
}

impl<P: Plugin> Drop for Shell<P> {
    fn drop(&mut self) {
        self.is_running.store(false, Ordering::Release);
        for pane in self.panes.take() {
            pane.page.release();
        }
        self.app.borrow().save();
    }
}

#[cfg(test)]
mod tests {
    use super::is_same_place;

    fn is_same(one: &str, other: &str) -> bool {
        is_same_place(&one.parse().unwrap(), &other.parse().unwrap())
    }

    #[test]
    fn a_window_stays_at_its_page() {
        assert!(is_same(
            "syrup://localhost/",
            "syrup://localhost/more.html#top"
        ));
        assert!(is_same(
            "http://syrup.localhost/",
            "http://syrup.localhost/a"
        ));
        assert!(!is_same("syrup://localhost/", "https://localhost/"));
        assert!(!is_same("syrup://localhost/", "syrup://elsewhere/"));
        assert!(!is_same("http://localhost:5173/", "http://localhost:5174/"));
    }
}
