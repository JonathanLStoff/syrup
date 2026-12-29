use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;

use raw_window_handle::RawWindowHandle;
use syrup_audio_processors_headless::{
    Editor, EditorBounds, EditorHost, EditorWindow, Plugin, PluginError,
};
use syrup_events::Attachment;

/// An editor as a host sees it, in the host's own units.
///
/// Opening a WebView runs the host's messages, so the host can call any of these while `open` is
/// still busy. Such a call only records what it wants, and `open` applies it at the end.
pub(crate) struct Session {
    editor: RefCell<Box<dyn Editor>>,
    can_resize: bool,
    points: Cell<(u32, u32)>,
    host_scale: Cell<Option<f64>>,
    screen_scale: Cell<f64>,
    is_visible: Cell<bool>,
    is_wanted: Cell<bool>,
    messages: RefCell<Option<Attachment>>,
}

pub(crate) fn has_editor<P: Plugin>(plugin: &mut P) -> bool {
    cfg!(feature = "webview") || plugin.editor().is_some()
}

pub(crate) fn create_editor<P: Plugin>(plugin: &mut P) -> Option<Box<dyn Editor>> {
    let editor = plugin.editor();
    #[cfg(feature = "webview")]
    let editor = editor.or_else(|| {
        let descriptor = P::descriptor();
        let mut editor = syrup_gui_extra::WebEditor::generic(&descriptor.vendor, &descriptor.name);
        if descriptor.kind == syrup_audio_processors_headless::PluginKind::Instrument {
            editor = editor.with_keyboard();
        }
        Some(Box::new(editor))
    });
    editor
}

impl Session {
    pub(crate) fn new<P: Plugin>(plugin: &mut P) -> Option<Rc<Self>> {
        Some(Self::with(create_editor(plugin)?))
    }

    pub(crate) fn with(editor: Box<dyn Editor>) -> Rc<Self> {
        Rc::new(Self {
            can_resize: editor.can_resize(),
            points: Cell::new(editor.size()),
            editor: RefCell::new(editor),
            host_scale: Cell::new(None),
            screen_scale: Cell::new(system_scale()),
            is_visible: Cell::new(true),
            is_wanted: Cell::new(false),
            messages: RefCell::new(None),
        })
    }

    pub(crate) fn can_resize(&self) -> bool {
        self.can_resize
    }

    fn scale(&self) -> f64 {
        self.host_scale.get().unwrap_or(self.screen_scale.get())
    }

    pub(crate) fn set_scale(&self, scale: f64) -> bool {
        if cfg!(target_vendor = "apple") || !(0.25..=16.0).contains(&scale) {
            return false;
        }
        self.host_scale.set(Some(scale));
        self.apply();
        true
    }

    pub(crate) fn to_host(&self, (width, height): (u32, u32)) -> (u32, u32) {
        let convert = |points: u32| (f64::from(points) * self.scale()).round() as u32;
        (convert(width), convert(height))
    }

    fn to_points(&self, (width, height): (u32, u32)) -> (u32, u32) {
        let convert = |units: u32| (f64::from(units) / self.scale()).round() as u32;
        (convert(width), convert(height))
    }

    pub(crate) fn size(&self) -> (u32, u32) {
        self.to_host(self.points.get())
    }

    /// The nearest size the editor can have.
    pub(crate) fn constrain(&self, size: (u32, u32)) -> (u32, u32) {
        let (width, height) = self.to_points(size);
        match self.editor.try_borrow() {
            Ok(editor) => {
                let points = editor.constrain(width, height);
                if points == (width, height) {
                    size
                } else {
                    self.to_host(points)
                }
            }
            Err(_) => self.size(),
        }
    }

    pub(crate) fn set_size(&self, size: (u32, u32)) {
        self.points.set(self.to_points(size));
        self.apply();
    }

    pub(crate) fn set_visible(&self, visible: bool) {
        self.is_visible.set(visible);
        self.apply();
    }

    fn bounds(&self) -> EditorBounds {
        let (width, height) = self.size();
        EditorBounds {
            width,
            height,
            zoom: self.scale() / self.screen_scale.get(),
        }
    }

    fn apply(&self) {
        if !self.is_wanted.get() {
            return;
        }
        if let Ok(mut editor) = self.editor.try_borrow_mut() {
            editor.set_bounds(self.bounds());
            editor.set_visible(self.is_visible.get());
        }
    }

    pub(crate) fn open(
        &self,
        parent: RawWindowHandle,
        host: Rc<dyn EditorHost>,
    ) -> Result<(), PluginError> {
        let Ok(mut editor) = self.editor.try_borrow_mut() else {
            return Err("the editor is already opening".into());
        };
        editor.close();
        self.messages.replace(Some(syrup_events::attach()?));
        let before = self.size();
        self.screen_scale.set(window_scale(parent));
        self.is_wanted.set(true);
        let window = EditorWindow {
            parent,
            bounds: self.bounds(),
        };
        let result = editor.open(window, Rc::clone(&host));
        if result.is_err() || !self.is_wanted.get() {
            self.is_wanted.set(false);
            editor.close();
            self.messages.take();
            return result;
        }
        editor.set_bounds(self.bounds());
        editor.set_visible(self.is_visible.get());
        drop(editor);
        if self.size() != before {
            let (width, height) = self.points.get();
            host.request_size(width, height);
        }
        Ok(())
    }

    pub(crate) fn close(&self) {
        self.is_wanted.set(false);
        if let Ok(mut editor) = self.editor.try_borrow_mut() {
            editor.close();
            self.messages.take();
        }
    }
}

/// The window handle for a pointer the host gave, on systems whose windows are pointers.
pub(crate) fn window_from_pointer(window: *mut c_void) -> Option<RawWindowHandle> {
    let window = NonNull::new(window)?;
    #[cfg(windows)]
    let handle = RawWindowHandle::Win32(raw_window_handle::Win32WindowHandle::new(
        std::num::NonZeroIsize::new(window.as_ptr() as isize)?,
    ));
    #[cfg(target_os = "macos")]
    let handle = RawWindowHandle::AppKit(raw_window_handle::AppKitWindowHandle::new(window));
    #[cfg(target_os = "ios")]
    let handle = RawWindowHandle::UiKit(raw_window_handle::UiKitWindowHandle::new(window));
    #[cfg(not(any(windows, target_vendor = "apple")))]
    let handle = RawWindowHandle::Xlib(raw_window_handle::XlibWindowHandle::new(
        window.as_ptr() as std::ffi::c_ulong
    ));
    Some(handle)
}

#[cfg(windows)]
fn system_scale() -> f64 {
    // SAFETY: this has no requirements.
    f64::from(unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForSystem() }) / 96.0
}

#[cfg(windows)]
fn window_scale(window: RawWindowHandle) -> f64 {
    let RawWindowHandle::Win32(window) = window else {
        return system_scale();
    };
    // SAFETY: the system checks the handle and returns zero for one that is not valid.
    match unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForWindow(window.hwnd.get() as _) } {
        0 => system_scale(),
        dpi => f64::from(dpi) / 96.0,
    }
}

#[cfg(not(windows))]
fn system_scale() -> f64 {
    1.0
}

#[cfg(not(windows))]
fn window_scale(_window: RawWindowHandle) -> f64 {
    1.0
}
