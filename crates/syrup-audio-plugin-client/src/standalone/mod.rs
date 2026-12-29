//! Runs a plugin as an app of its own.

mod menu;

use std::cell::Cell;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use raw_window_handle::HasWindowHandle;
use syrup_audio_processors_headless::{EditorHost, ParamEdit, ParamStore, Plugin, PluginError};
use syrup_core::files::Location;
use syrup_gui_extra::WebEvents;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize, Size};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::app::App;
use crate::editor::Session;
use menu::AppMenu;

const DEVICE_INTERVAL: Duration = Duration::from_millis(500);
/// Linux has no message loop of its own, so messages wait for this long there.
const LOOP_INTERVAL: Duration =
    Duration::from_millis(if cfg!(target_os = "linux") { 16 } else { 50 });

/// Opens the plugin's window and plays through the devices of this computer. It returns when the
/// user closes the window. Call it from `main`.
///
/// Devices, parameters and the plugin's own data are kept for the next time. The argument
/// `--settings` opens the audio and MIDI settings at the start.
pub fn run<P: Plugin>() -> Result<(), PluginError> {
    let descriptor = P::descriptor();
    let folder = Location::Settings.for_product(&descriptor.vendor, &descriptor.name)?;
    let app = App::<P>::open(&folder)?;
    let is_asked = std::env::args_os().any(|argument| argument == "--settings");
    let mut builder = EventLoop::builder();
    #[cfg(target_os = "linux")]
    winit::platform::x11::EventLoopBuilderExtX11::with_x11(&mut builder);
    let event_loop = builder.build()?;
    let mut shell = Shell {
        wants_settings: Rc::new(Cell::new(is_asked || app.needs_settings())),
        app,
        main: None,
        settings: None,
        menu: None,
        next_poll: Instant::now() + DEVICE_INTERVAL,
        error: None,
    };
    event_loop.run_app(&mut shell)?;
    shell.error.map_or(Ok(()), Err)
}

struct Shell<P: Plugin> {
    app: App<P>,
    wants_settings: Rc<Cell<bool>>,
    main: Option<Pane>,
    settings: Option<(Pane, WebEvents)>,
    menu: Option<AppMenu>,
    next_poll: Instant,
    error: Option<PluginError>,
}

/// A window with an editor in it.
struct Pane {
    session: Rc<Session>,
    window: Rc<Window>,
}

struct Host {
    params: ParamStore,
    session: Weak<Session>,
    window: Weak<Window>,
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
        let (Some(session), Some(window)) = (self.session.upgrade(), self.window.upgrade()) else {
            return false;
        };
        let size = session.to_host((width, height));
        if let Some(size) = window.request_inner_size(to_window(size)) {
            session.set_size(from_window(size, &window));
        }
        true
    }

    fn wants_keyboard(&self) -> bool {
        false
    }

    fn show_menu(&self, _index: Option<usize>, _x: u32, _y: u32) -> bool {
        self.wants_settings.set(true);
        true
    }
}

/// Editors count in points on macOS and in pixels elsewhere.
fn to_window((width, height): (u32, u32)) -> Size {
    if cfg!(target_os = "macos") {
        LogicalSize::new(width, height).into()
    } else {
        PhysicalSize::new(width, height).into()
    }
}

fn from_window(size: PhysicalSize<u32>, window: &Window) -> (u32, u32) {
    if cfg!(target_os = "macos") {
        size.to_logical::<u32>(window.scale_factor()).into()
    } else {
        size.into()
    }
}

impl Pane {
    fn open(
        event_loop: &ActiveEventLoop,
        title: &str,
        session: Rc<Session>,
        params: &ParamStore,
        wants_settings: &Rc<Cell<bool>>,
        prepare: impl FnOnce(&Window) -> Result<(), PluginError>,
    ) -> Result<Self, PluginError> {
        let window = event_loop.create_window(
            Window::default_attributes()
                .with_title(title)
                .with_visible(false)
                .with_resizable(session.can_resize())
                .with_inner_size(to_window(session.size())),
        )?;
        if !cfg!(target_os = "macos") {
            session.set_scale(window.scale_factor());
        }
        prepare(&window)?;
        let window = Rc::new(window);
        let host = Host {
            params: params.clone(),
            session: Rc::downgrade(&session),
            window: Rc::downgrade(&window),
            wants_settings: Rc::clone(wants_settings),
        };
        let _ = window.request_inner_size(to_window(session.size()));
        session.open(window.window_handle()?.as_raw(), Rc::new(host))?;
        window.set_visible(true);
        Ok(Self { session, window })
    }

    fn receive(&self, event: &WindowEvent) {
        match event {
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                let size = from_window(self.window.inner_size(), &self.window);
                let nearest = self.session.constrain(size);
                if nearest != size {
                    let _ = self.window.request_inner_size(to_window(nearest));
                }
                self.session.set_size(nearest);
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } if !cfg!(target_os = "macos") => {
                self.session.set_scale(*scale_factor);
                let _ = self
                    .window
                    .request_inner_size(to_window(self.session.size()));
            }
            _ => {}
        }
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        self.session.close();
    }
}

impl<P: Plugin> Shell<P> {
    fn open_main(&mut self, event_loop: &ActiveEventLoop) -> Result<(), PluginError> {
        let editor = self.app.editor().ok_or("the plugin has no window")?;
        let menu = AppMenu::new()?;
        let pane = Pane::open(
            event_loop,
            &self.app.descriptor().name,
            Session::with(editor),
            self.app.params(),
            &self.wants_settings,
            |window| menu.attach(window),
        )?;
        self.menu = Some(menu);
        self.main = Some(pane);
        Ok(())
    }

    fn open_settings(&mut self, event_loop: &ActiveEventLoop) -> Result<(), PluginError> {
        if let Some((pane, _)) = &self.settings {
            pane.window.focus_window();
            return Ok(());
        }
        let editor = self.app.settings();
        let events = editor.events();
        let pane = Pane::open(
            event_loop,
            "Audio and MIDI settings",
            Session::with(Box::new(editor)),
            &ParamStore::new(Vec::new())?,
            &Rc::default(),
            |_| Ok(()),
        )?;
        self.settings = Some((pane, events));
        Ok(())
    }
}

impl<P: Plugin> ApplicationHandler for Shell<P> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.main.is_none() {
            if let Err(error) = self.open_main(event_loop) {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let is_settings = |(pane, _): &(Pane, WebEvents)| pane.window.id() == id;
        let is_settings = self.settings.as_ref().is_some_and(is_settings);
        if matches!(event, WindowEvent::CloseRequested) {
            self.settings = None;
            if !is_settings {
                event_loop.exit();
            }
        } else if is_settings {
            self.settings
                .iter()
                .for_each(|(pane, _)| pane.receive(&event));
        } else if let Some(pane) = &self.main {
            pane.receive(&event);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if cfg!(target_os = "linux") {
            syrup_events::pump();
        }
        if self.menu.as_ref().is_some_and(AppMenu::wants_settings) {
            self.wants_settings.set(true);
        }
        if self.wants_settings.take() {
            if let Err(error) = self.open_settings(event_loop) {
                eprintln!("SYRUP could not open the settings: {error}");
            }
        }
        if Instant::now() >= self.next_poll {
            self.next_poll = Instant::now() + DEVICE_INTERVAL;
            let events = self.settings.as_ref().map(|(_, events)| events);
            self.app.poll(events);
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + LOOP_INTERVAL));
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.app.save();
        self.settings = None;
        self.main = None;
    }
}
