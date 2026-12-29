use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use baseview::dpi::{LogicalSize, PhysicalSize, Size as NativeSize};
use baseview::{
    DamageArea, EventStatus, HandlerError, MouseButton, MouseCursor, MouseEvent, PlatformHandle,
    ScrollDelta, TimerHandle, Window, WindowContext, WindowEvent, WindowHandler, WindowSettings,
    WindowSize, WindowWaker,
};
use cursor_icon::CursorIcon;
use keyboard_types::{Key, KeyState, KeyboardEvent, Modifiers};
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, WindowHandle};
use syrup_events::contain;
use syrup_graphics::geometry::{Point, Rect, Size, Vec2};
use syrup_graphics::{Color, WindowRenderer};

use crate::access_bridge::Bridge;
use crate::popup::Screen;
use crate::tree::{ComponentId, Tree};
use crate::widgets::{Menus, run_shortcut};
use crate::{Event, KeyPress, MenuBar, Pointer, PointerButton, Wheel};

/// How far one step of a mouse wheel scrolls, in points.
const WHEEL_STEP: f64 = 40.0;
const RETRY: Duration = Duration::from_millis(100);
/// Windows reports every redraw as damage, so animations there run on a timer and only changes
/// ask for a redraw.
const HAS_FRAME_TIMER: bool = cfg!(windows);
const FRAME: Duration = Duration::from_millis(15);
/// Keeps animations from jumping after a pause.
const LONGEST_FRAME: Duration = Duration::from_millis(100);

#[derive(Debug, thiserror::Error)]
#[error("the window did not open: {0}")]
pub struct WindowError(String);

/// Where a [`ChildWindow`] opens.
#[derive(Clone, Copy, Debug)]
pub struct WindowOptions {
    /// The window of the host.
    pub parent: RawWindowHandle,
    /// In the units of the parent: pixels on Windows and Linux, and points on macOS.
    pub size: (u32, u32),
    /// How much larger to draw than the system already does for this screen.
    pub zoom: f64,
    pub background: Color,
}

type Task = Box<dyn FnOnce(&mut Shown) + Send>;

/// Changes a window from anywhere.
#[derive(Clone)]
struct Remote {
    tasks: mpsc::Sender<Task>,
    waker: WindowWaker,
}

impl Remote {
    fn run(&self, task: impl FnOnce(&mut Shown) + Send + 'static) {
        if self.tasks.send(Box::new(task)).is_ok() {
            self.waker.request_poll();
        }
    }
}

/// A window inside of another one, such as the editor of a plugin in its host.
///
/// Its [`Tree`] lives on the thread of the window. That is the message thread on Windows and
/// macOS, and a thread of its own on Linux.
pub struct ChildWindow {
    window: Window,
    remote: Remote,
    zoom: Cell<f64>,
}

impl std::fmt::Debug for ChildWindow {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ChildWindow")
            .field("is_open", &self.window.is_open())
            .finish_non_exhaustive()
    }
}

struct Parent(RawWindowHandle);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: whoever opens a window promises that the parent stays valid.
        Ok(unsafe { WindowHandle::borrow_raw(self.0) })
    }
}

fn native((width, height): (u32, u32)) -> NativeSize {
    if cfg!(target_os = "macos") {
        LogicalSize::new(width, height).into()
    } else {
        PhysicalSize::new(width, height).into()
    }
}

fn failed(error: baseview::Error) -> WindowError {
    WindowError(error.to_string())
}

/// The window of an app of its own.
pub struct AppWindow {
    title: String,
    size: (f64, f64),
    min_size: Option<(f64, f64)>,
    is_resizable: bool,
    background: Color,
    menus: Option<Box<dyn FnOnce() -> MenuBar + Send>>,
}

impl std::fmt::Debug for AppWindow {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AppWindow")
            .field("title", &self.title)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl AppWindow {
    pub fn new(title: impl Into<String>, width: f64, height: f64) -> Self {
        Self {
            title: title.into(),
            size: (width, height),
            min_size: None,
            is_resizable: true,
            background: Color::BLACK,
            menus: None,
        }
    }

    pub fn min_size(mut self, width: f64, height: f64) -> Self {
        self.min_size = Some((width, height));
        self
    }

    /// Keeps the user from changing the size.
    pub fn fixed_size(mut self) -> Self {
        self.is_resizable = false;
        self
    }

    /// The color where no component draws.
    pub fn background(mut self, background: Color) -> Self {
        self.background = background;
        self
    }

    /// Adds menus: at the top of the window on Windows and Linux, and at the top of the screen on
    /// macOS.
    pub fn menus(mut self, build: impl FnOnce() -> MenuBar + Send + 'static) -> Self {
        self.menus = Some(Box::new(build));
        self
    }

    /// Opens the window and waits until the user closes it. Call this on the main thread.
    pub fn run(self, build: impl FnOnce() -> Tree + Send + 'static) -> Result<(), WindowError> {
        let size = |(width, height)| LogicalSize::<f64>::new(width, height);
        let title = self.title.clone();
        let settings = WindowSettings::new()
            .with_title(self.title)
            .with_size(size(self.size))
            .with_min_size::<LogicalSize<f64>>(self.min_size.map(size))
            .with_resizable(self.is_resizable);
        let kind = Kind::App {
            title,
            menus: self.menus,
        };
        let handler = Handler::builder(kind, 1.0, self.background, mpsc::channel(), build);
        let window = Window::create(settings, handler).map_err(failed)?;
        window.run_until_closed().map_err(failed)
    }
}

impl ChildWindow {
    /// Opens a window that fills its parent. The parent must stay valid until the window is
    /// dropped.
    ///
    /// `build` makes the components. It runs on the thread of the window.
    pub fn open(
        options: WindowOptions,
        build: impl FnOnce() -> Tree + Send + 'static,
    ) -> Result<Self, WindowError> {
        let parent = Parent(options.parent);
        let is_known = matches!(
            options.parent,
            RawWindowHandle::Win32(_)
                | RawWindowHandle::AppKit(_)
                | RawWindowHandle::Xlib(_)
                | RawWindowHandle::Xcb(_)
        );
        if !is_known {
            return Err(WindowError("the kind of the parent is unknown".to_owned()));
        }
        let settings = WindowSettings::new()
            .with_parent(&parent)
            .with_size(native(options.size));
        let (tasks, waiting) = mpsc::channel();
        let zoom = options.zoom;
        let channel = (tasks.clone(), waiting);
        let handler = Handler::builder(Kind::Child, zoom, options.background, channel, build);
        let window = Window::create(settings, handler).map_err(failed)?;
        window.show().map_err(failed)?;
        Ok(Self {
            remote: Remote {
                tasks,
                waker: window.waker(),
            },
            window,
            zoom: Cell::new(zoom),
        })
    }

    /// Follows the parent. The units are those of [`WindowOptions`].
    pub fn set_size(&self, size: (u32, u32), zoom: f64) {
        if self.zoom.replace(zoom) != zoom {
            self.remote.run(move |shown| shown.tree.zoom = zoom);
        }
        if let Err(error) = self.window.resize(native(size)) {
            tracing::warn!("the window kept its size: {error}");
        }
    }

    pub fn set_visible(&self, is_visible: bool) {
        let result = if is_visible {
            self.window.show()
        } else {
            self.window.hide()
        };
        if let Err(error) = result {
            tracing::warn!("the window did not change: {error}");
        }
    }

    /// Changes the components from any code that has the window. It runs soon, on the thread of
    /// the window.
    pub fn run(&self, task: impl FnOnce(&mut Tree) + Send + 'static) {
        self.remote.run(|shown| task(&mut shown.tree));
    }
}

enum Kind {
    Child,
    App {
        title: String,
        menus: Option<Box<dyn FnOnce() -> MenuBar + Send>>,
    },
}

/// A part of the interface in a window of its own, such as a menu. The components stay in the tree
/// of the main window, which draws here and gets the input.
struct Popup {
    owner: ComponentId,
    area: Rect,
    /// Where the window is on the screen.
    place: Option<[i32; 4]>,
    renderer: WindowRenderer<PlatformHandle>,
    handle: PlatformHandle,
    /// On Linux, its thread sends what was drawn as soon as it wakes up.
    window: Window,
}

struct PopupHandler {
    remote: Remote,
    index: usize,
}

impl WindowHandler for PopupHandler {
    fn draw(&self) -> Result<(), HandlerError> {
        Ok(())
    }

    fn damage(&self, _area: DamageArea<'_>) {
        self.remote.run(|shown| shown.draw_popups(true));
    }

    fn resized(&self, _size: WindowSize) -> Result<(), HandlerError> {
        Ok(())
    }

    fn on_event(&self, event: baseview::Event) -> EventStatus {
        let index = self.index;
        let baseview::Event::Mouse(event) = event else {
            return EventStatus::Ignored;
        };
        self.remote.run(move |shown| {
            if let Some(popup) = shown.popups.get(index) {
                let corner = popup.area.origin();
                shown.mouse(event, corner.to_vec2());
            }
        });
        EventStatus::Captured
    }
}

/// How often screen readers hear of changes.
const TELL: Duration = Duration::from_millis(100);

fn listens(remote: &Remote) -> impl FnMut() + Send + 'static {
    let remote = remote.clone();
    move || {
        remote.run(|shown| {
            if let Some(access) = &mut shown.access {
                access.forget();
            }
            shown.told = Instant::now().checked_sub(TELL);
        });
    }
}

fn requests(remote: &Remote) -> impl FnMut(accesskit::ActionRequest) + Send + 'static {
    let remote = remote.clone();
    move |request| {
        remote.run(move |shown| {
            if let Some(access) = &shown.access {
                access.answer(request, &mut shown.tree);
            }
        });
    }
}

/// The host of a plugin knows the scale of a screen on Linux, and passes it as the zoom.
fn scale(size: WindowSize, zoom: f64, is_child: bool) -> f64 {
    if is_child && cfg!(target_os = "linux") {
        zoom
    } else {
        size.scale_factor * zoom
    }
}

struct Shown {
    tree: Tree,
    renderer: WindowRenderer<PlatformHandle>,
    context: WindowContext,
    size: WindowSize,
    zoom: f64,
    is_child: bool,
    pointer: Pointer,
    /// How many buttons are down.
    buttons: u32,
    cursor: CursorIcon,
    /// What had the keyboard when the window lost it.
    focus: Option<ComponentId>,
    last_frame: Option<Instant>,
    /// Whether the system had no room for the last picture.
    is_blocked: bool,
    is_redraw_asked: bool,
    popups: Vec<Popup>,
    screen: Option<Rc<Screen>>,
    remote: Remote,
    background: Color,
    title: String,
    access: Option<Bridge>,
    /// When screen readers last heard of changes. `None` until one listens.
    told: Option<Instant>,
    menus: Option<Menus>,
    #[cfg(any(windows, target_os = "macos"))]
    app_menu: Option<crate::app_menu::AppMenu>,
}

type Waiting = Box<dyn FnOnce(&mut Shown)>;

struct Handler {
    shown: RefCell<Shown>,
    /// What the system sent while the components were busy.
    waiting: RefCell<VecDeque<Waiting>>,
    tasks: mpsc::Receiver<Task>,
}

impl Handler {
    fn builder(
        kind: Kind,
        zoom: f64,
        background: Color,
        (sender, tasks): (mpsc::Sender<Task>, mpsc::Receiver<Task>),
        build: impl FnOnce() -> Tree + Send + 'static,
    ) -> impl FnOnce(WindowContext) -> Result<Self, HandlerError> + Send + 'static {
        move |context| {
            let is_child = matches!(kind, Kind::Child);
            let size = context.size();
            let scale = scale(size, zoom, is_child);
            let handle = context.platform_handle();
            let pixels = (size.physical.width, size.physical.height);
            let renderer = WindowRenderer::new(handle, pixels, scale, background)?;
            let remote = Remote {
                tasks: sender,
                waker: context.waker(),
            };
            let shown = Shown {
                tree: build(),
                renderer,
                context: context.clone(),
                size,
                zoom,
                is_child,
                pointer: Pointer::default(),
                buttons: 0,
                cursor: CursorIcon::Default,
                focus: None,
                last_frame: None,
                is_blocked: false,
                is_redraw_asked: false,
                popups: Vec::new(),
                screen: Screen::new().map(Rc::new),
                remote: remote.clone(),
                background,
                title: match &kind {
                    Kind::App { title, .. } => title.clone(),
                    Kind::Child => String::new(),
                },
                access: Bridge::new(&context, listens(&remote), requests(&remote)),
                told: None,
                menus: None,
                #[cfg(any(windows, target_os = "macos"))]
                app_menu: None,
            };
            let handler = Self {
                shown: RefCell::new(shown),
                waiting: RefCell::new(VecDeque::new()),
                tasks,
            };
            handler.run(Shown::place);
            if let Kind::App { title, menus } = kind {
                remote.run(move |shown| {
                    shown.add_menus(&title, menus.map(|build| build()));
                    shown.place();
                });
            }
            if HAS_FRAME_TIMER {
                context.create_timer(FRAME)?;
            }
            Ok(handler)
        }
    }

    /// Changes the window, now or as soon as the change that is running is over.
    fn run(&self, change: impl FnOnce(&mut Shown) + 'static) {
        self.waiting.borrow_mut().push_back(Box::new(change));
        let Ok(mut shown) = self.shown.try_borrow_mut() else {
            return;
        };
        loop {
            let Some(change) = self.waiting.borrow_mut().pop_front() else {
                break;
            };
            contain(|| change(&mut shown));
        }
        contain(|| shown.settle());
    }
}

impl Shown {
    fn scale(&self) -> f64 {
        scale(self.size, self.zoom, self.is_child)
    }

    fn place(&mut self) {
        let scale = self.scale();
        let pixels = self.size.physical;
        self.renderer.resize((pixels.width, pixels.height), scale);
        let size = Size::new(f64::from(pixels.width), f64::from(pixels.height)) / scale;
        let root = self.tree.root();
        if let Some(screen) = self.screen.clone() {
            let (window, unit) = (self.context.platform_handle(), self.unit());
            self.tree
                .set_popup_space(move || Some(screen.room(&window)?.scale_from_origin(1.0 / unit)));
        }
        self.tree.zoom = self.zoom;
        self.tree.set_bounds(root, size.to_rect());
        self.tree.repaint(root);
    }

    /// How many units of the system make up a point.
    fn unit(&self) -> f64 {
        if cfg!(target_os = "macos") {
            self.zoom
        } else {
            self.scale()
        }
    }

    #[cfg(target_os = "linux")]
    fn add_menus(&mut self, _title: &str, menus: Option<MenuBar>) {
        if let Some(bar) = menus {
            self.menus = Some(Rc::clone(&bar.menus));
            self.tree.add_bar(bar);
        }
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn add_menus(&mut self, title: &str, menus: Option<MenuBar>) {
        use crate::app_menu::{AppMenu, Choice};

        if cfg!(windows) && menus.is_none() {
            return;
        }
        let menus = menus.unwrap_or_default().menus;
        self.menus = Some(Rc::clone(&menus));
        let remote = self.remote.clone();
        let chosen = move |id| {
            remote.run(move |shown| {
                let choice = shown.app_menu.as_mut().and_then(|menu| menu.take(&id));
                match choice {
                    Some(Choice::Line(pick)) => pick(&mut shown.tree),
                    #[cfg(target_os = "macos")]
                    Some(Choice::Quit) => shown.context.request_close(),
                    None => {}
                }
                shown.tree.menus_changed();
            });
        };
        let menu = AppMenu::new(
            menus,
            #[cfg(target_os = "macos")]
            title,
            chosen,
        );
        let menu = menu.and_then(|menu| {
            menu.attach(&self.context)?;
            Ok(menu)
        });
        match menu {
            Ok(menu) => self.app_menu = Some(menu),
            Err(error) => tracing::warn!("{title} has no menus: {error}"),
        }
        self.tree.menus_changed();
    }

    /// Asks for the lines of the native menus again if they changed.
    fn refresh_menus(&mut self) {
        let is_new = self.tree.take_new_menus();
        #[cfg(any(windows, target_os = "macos"))]
        if let Some(menu) = self.app_menu.as_mut().filter(|_| is_new)
            && let Err(error) = menu.refresh(&mut self.tree)
        {
            tracing::warn!("the menus are not complete: {error}");
        }
        #[cfg(target_os = "linux")]
        let _ = is_new;
    }

    fn add_popup(&self, owner: ComponentId, area: Rect) -> Result<Popup, WindowError> {
        let other = |error: &dyn std::fmt::Display| WindowError(error.to_string());
        let screen = self.screen.as_ref();
        let screen = screen.ok_or_else(|| other(&"the screen is unknown"))?;
        let size = area.scale_from_origin(self.unit()).size().ceil();
        let settings = WindowSettings::new()
            .with_size(native((size.width as u32, size.height as u32)))
            .with_resizable(false);
        let (sender, handle) = mpsc::channel();
        let (remote, index) = (self.remote.clone(), self.popups.len());
        let window = Window::create(settings, move |context| {
            let _ = sender.send(context.platform_handle());
            Ok(PopupHandler { remote, index })
        });
        let window = window.map_err(failed)?;
        let handle = handle.recv().map_err(|error| other(&error))?;
        screen
            .prepare(&handle)
            .ok_or_else(|| other(&"it has no frame"))?;
        let scale = self.scale();
        let pixels = area.scale_from_origin(scale).size().ceil();
        let pixels = (pixels.width as u32, pixels.height as u32);
        let renderer = WindowRenderer::new(handle.clone(), pixels, scale, self.background)
            .map_err(|error| other(&error))?;
        Ok(Popup {
            owner,
            area,
            place: None,
            renderer,
            handle,
            window,
        })
    }

    /// Opens, moves and closes the windows for parts of the interface.
    fn arrange_popups(&mut self) {
        let wanted: Vec<_> = self.tree.popups().collect();
        self.popups.truncate(wanted.len());
        let (scale, unit) = (self.scale(), self.unit());
        let mut is_new = false;
        for (index, (owner, area)) in wanted.into_iter().enumerate() {
            if let Some(popup) = self.popups.get_mut(index) {
                if popup.area.size() != area.size() {
                    let pixels = area.scale_from_origin(scale).size().ceil();
                    let pixels = (pixels.width as u32, pixels.height as u32);
                    popup.renderer.resize(pixels, scale);
                }
                is_new |= popup.area != area || popup.owner != owner;
                (popup.owner, popup.area) = (owner, area);
            } else {
                match self.add_popup(owner, area) {
                    Ok(popup) => self.popups.push(popup),
                    Err(error) => {
                        tracing::warn!("{error}");
                        self.tree.remove(owner);
                        return;
                    }
                }
                is_new = true;
            }
        }
        let is_dirty = self.tree.take_dirty_popups();
        if is_new || is_dirty {
            self.draw_popups(false);
        }
        let Some(screen) = &self.screen else {
            return;
        };
        let window = self.context.platform_handle();
        for popup in &mut self.popups {
            let area = popup.area.scale_from_origin(unit);
            let old = popup.place;
            screen.place(&window, &popup.handle, area, &mut popup.place);
            if old.is_none() {
                self.tree.repaint(popup.owner);
            }
        }
    }

    fn draw_popups(&mut self, is_damaged: bool) {
        let tree = &mut self.tree;
        for popup in &mut self.popups {
            let (owner, area) = (popup.owner, popup.area);
            let areas = if is_damaged {
                Vec::new()
            } else {
                vec![area.size().to_rect()]
            };
            let result = popup.renderer.draw(&areas, |graphics, _| {
                tree.paint_popup(owner, area, graphics)
            });
            if let Err(error) = result {
                tracing::warn!("a popup stayed empty: {error}");
            }
            if cfg!(target_os = "linux") {
                popup.window.waker().request_poll();
            }
        }
    }

    /// Tells screen readers what changed, now and then.
    fn tell(&mut self) {
        let Some((access, told)) = self.access.as_mut().zip(self.told) else {
            return;
        };
        if told.elapsed() >= TELL {
            let scale = scale(self.size, self.zoom, self.is_child);
            access.update(&mut self.tree, &self.title, scale);
            self.told = Some(Instant::now());
        } else if !HAS_FRAME_TIMER {
            self.context.request_redraw_after(TELL);
        }
    }

    /// Shows what a change did.
    fn settle(&mut self) {
        self.tell();
        self.refresh_menus();
        self.arrange_popups();
        if self.tree.zoom != self.zoom {
            self.zoom = self.tree.zoom;
            self.place();
        }
        let cursor = self.tree.cursor(self.pointer.position);
        if cursor != self.cursor {
            self.cursor = cursor;
            if let Err(error) = self.context.set_mouse_cursor(native_cursor(cursor)) {
                tracing::debug!("the mouse pointer kept its look: {error}");
            }
        }
        if self.is_blocked {
            self.context.request_redraw_after(RETRY);
        } else if self.tree.is_dirty() || (self.tree.is_animated() && !HAS_FRAME_TIMER) {
            self.is_redraw_asked = true;
            self.context.request_redraw();
        }
    }

    fn animate(&mut self) {
        let now = Instant::now();
        if self.tree.is_animated() {
            let elapsed = self.last_frame.map_or(Duration::ZERO, |last| now - last);
            self.tree.frame(elapsed.min(LONGEST_FRAME));
            self.last_frame = Some(now);
        } else {
            self.last_frame = None;
        }
    }

    fn draw(&mut self) -> Result<(), HandlerError> {
        self.is_redraw_asked = false;
        if !HAS_FRAME_TIMER {
            self.animate();
        }
        let areas = self.tree.take_dirty();
        if areas.is_empty() {
            return Ok(());
        }
        let tree = &mut self.tree;
        let is_shown = self
            .renderer
            .draw(&areas, |graphics, area| tree.paint(graphics, area))?;
        self.is_blocked = !is_shown;
        if self.is_blocked {
            for area in areas {
                self.tree.repaint_area(self.tree.root(), area);
            }
        }
        Ok(())
    }

    /// `corner` is where the window that got the event is in the main one.
    fn mouse(&mut self, event: MouseEvent, corner: Vec2) -> bool {
        match event {
            MouseEvent::CursorMoved {
                position,
                modifiers,
            } => {
                self.pointer.position =
                    (Point::new(position.x, position.y).to_vec2() / self.scale() + corner)
                        .to_point();
                self.pointer.modifiers = modifiers;
                self.tree.input(&Event::Move(self.pointer))
            }
            MouseEvent::ButtonPressed { button, modifiers } => {
                let Some(button) = our_button(button) else {
                    return false;
                };
                self.buttons += 1;
                self.pointer.modifiers = modifiers;
                if self.buttons > 1 {
                    return true;
                }
                self.pointer.button = button;
                let is_used = self.tree.input(&Event::Down(self.pointer));
                if self.tree.focus().is_some()
                    && let Err(error) = self.context.focus()
                {
                    tracing::debug!("the window did not get the keyboard: {error}");
                }
                is_used
            }
            MouseEvent::ButtonReleased { button, modifiers } => {
                if our_button(button).is_none() {
                    return false;
                }
                self.buttons = self.buttons.saturating_sub(1);
                self.pointer.modifiers = modifiers;
                self.buttons > 0 || self.tree.input(&Event::Up(self.pointer))
            }
            MouseEvent::WheelScrolled { delta, modifiers } => {
                let (delta, is_smooth) = match delta {
                    ScrollDelta::Lines { x, y } => (Vec2::new(x.into(), y.into()), false),
                    ScrollDelta::Pixels { x, y } => (Vec2::new(x.into(), y.into()), true),
                };
                let unit = if is_smooth {
                    self.scale().recip()
                } else {
                    WHEEL_STEP
                };
                self.tree.input(&Event::Wheel(Wheel {
                    position: self.pointer.position,
                    delta: delta * unit,
                    is_smooth,
                    modifiers,
                }))
            }
            MouseEvent::CursorLeft => self.tree.input(&Event::Leave),
            _ => false,
        }
    }

    fn key(&mut self, event: KeyboardEvent) -> bool {
        let press = KeyPress {
            key: event.key,
            modifiers: event.modifiers,
            is_repeat: event.repeat,
        };
        if event.state == KeyState::Up {
            return self.tree.input(&Event::KeyUp(press));
        }
        let text = typed_text(&press);
        let focus = self.tree.focus();
        let is_used = self.tree.input(&Event::KeyDown(press.clone()));
        let is_same = self.tree.focus() == focus;
        let text = text.filter(|_| is_same);
        if text.is_some_and(|text| self.tree.input(&Event::Text(text))) || is_used {
            return true;
        }
        let menus = self.menus.clone();
        menus.is_some_and(|menus| run_shortcut(&menus, &press, &mut self.tree))
    }

    fn set_access_focus(&mut self, is_focused: bool) {
        if let Some(access) = &mut self.access {
            access.set_focused(is_focused);
        }
    }

    fn window(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::Focused => {
                self.set_access_focus(true);
                if self.tree.focus().is_none() {
                    self.tree.set_focus(self.focus.take());
                }
            }
            WindowEvent::Unfocused => {
                self.set_access_focus(false);
                self.focus = self.tree.focus();
                self.tree.set_focus(None);
            }
            _ => {}
        }
    }
}

/// The text of a key, if it is not part of a shortcut. Alt types letters on macOS, and together
/// with Ctrl also on Windows.
fn typed_text(press: &KeyPress) -> Option<String> {
    let Key::Character(text) = &press.key else {
        return None;
    };
    let has = |modifier| press.modifiers.contains(modifier);
    let is_shortcut = if cfg!(target_os = "macos") {
        has(Modifiers::META) || has(Modifiers::CONTROL)
    } else {
        has(Modifiers::META) || has(Modifiers::CONTROL) != has(Modifiers::ALT)
    };
    let is_text = !is_shortcut && !text.chars().any(char::is_control);
    is_text.then(|| text.clone())
}

impl WindowHandler for Handler {
    fn draw(&self) -> Result<(), HandlerError> {
        let Ok(mut shown) = self.shown.try_borrow_mut() else {
            return Ok(());
        };
        let mut result = Ok(());
        contain(|| result = shown.draw());
        contain(|| shown.settle());
        result
    }

    fn damage(&self, area: DamageArea<'_>) {
        let areas: Vec<_> = match area {
            DamageArea::Rect(area) => vec![area],
            DamageArea::Rects(areas) => areas.to_vec(),
            _ => Vec::new(),
        };
        self.run(move |shown| {
            if HAS_FRAME_TIMER && shown.is_redraw_asked {
                return;
            }
            let root = shown.tree.root();
            if areas.is_empty() {
                shown.tree.repaint(root);
            }
            let scale = shown.scale();
            for area in areas {
                let (corner, size) = (area.position(), area.size());
                let corner = Point::new(corner.x.into(), corner.y.into());
                let size = Size::new(size.width.into(), size.height.into());
                let area = Rect::from_origin_size(corner, size);
                shown
                    .tree
                    .repaint_area(root, area.scale_from_origin(scale.recip()));
            }
        });
    }

    fn on_timer(&self, _timer: &TimerHandle) {
        self.run(Shown::animate);
    }

    fn poll(&self) {
        let tasks: Vec<Task> = self.tasks.try_iter().collect();
        if !tasks.is_empty() {
            self.run(move |shown| {
                for task in tasks {
                    contain(|| task(shown));
                }
            });
        }
    }

    fn resized(&self, size: WindowSize) -> Result<(), HandlerError> {
        self.run(move |shown| {
            shown.size = size;
            shown.place();
        });
        Ok(())
    }

    fn on_event(&self, event: baseview::Event) -> EventStatus {
        let is_used = std::rc::Rc::new(Cell::new(false));
        let answer = std::rc::Rc::clone(&is_used);
        self.run(move |shown| match event {
            baseview::Event::Mouse(event) => answer.set(shown.mouse(event, Vec2::ZERO)),
            baseview::Event::Keyboard(event) => answer.set(shown.key(event)),
            baseview::Event::Window(event) => shown.window(event),
            _ => {}
        });
        if is_used.get() {
            EventStatus::Captured
        } else {
            EventStatus::Ignored
        }
    }
}

fn our_button(button: MouseButton) -> Option<PointerButton> {
    Some(match button {
        MouseButton::Left => PointerButton::Left,
        MouseButton::Right => PointerButton::Right,
        MouseButton::Middle => PointerButton::Middle,
        MouseButton::Back => PointerButton::Back,
        MouseButton::Forward => PointerButton::Forward,
        _ => return None,
    })
}

fn native_cursor(cursor: CursorIcon) -> MouseCursor {
    match cursor {
        CursorIcon::Pointer | CursorIcon::Grab => MouseCursor::Hand,
        CursorIcon::Grabbing => MouseCursor::HandGrabbing,
        CursorIcon::Help => MouseCursor::Help,
        CursorIcon::Text => MouseCursor::Text,
        CursorIcon::VerticalText => MouseCursor::VerticalText,
        CursorIcon::Wait => MouseCursor::Working,
        CursorIcon::Progress => MouseCursor::PtrWorking,
        CursorIcon::NotAllowed | CursorIcon::NoDrop => MouseCursor::NotAllowed,
        CursorIcon::ZoomIn => MouseCursor::ZoomIn,
        CursorIcon::ZoomOut => MouseCursor::ZoomOut,
        CursorIcon::Alias => MouseCursor::Alias,
        CursorIcon::Copy => MouseCursor::Copy,
        CursorIcon::Move => MouseCursor::Move,
        CursorIcon::AllScroll => MouseCursor::AllScroll,
        CursorIcon::Cell => MouseCursor::Cell,
        CursorIcon::Crosshair => MouseCursor::Crosshair,
        CursorIcon::EResize => MouseCursor::EResize,
        CursorIcon::NResize => MouseCursor::NResize,
        CursorIcon::NeResize => MouseCursor::NeResize,
        CursorIcon::NwResize => MouseCursor::NwResize,
        CursorIcon::SResize => MouseCursor::SResize,
        CursorIcon::SeResize => MouseCursor::SeResize,
        CursorIcon::SwResize => MouseCursor::SwResize,
        CursorIcon::WResize => MouseCursor::WResize,
        CursorIcon::EwResize => MouseCursor::EwResize,
        CursorIcon::NsResize => MouseCursor::NsResize,
        CursorIcon::NwseResize => MouseCursor::NwseResize,
        CursorIcon::NeswResize => MouseCursor::NeswResize,
        CursorIcon::ColResize => MouseCursor::ColResize,
        CursorIcon::RowResize => MouseCursor::RowResize,
        _ => MouseCursor::Default,
    }
}
