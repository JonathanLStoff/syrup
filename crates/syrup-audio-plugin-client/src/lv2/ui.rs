use std::cell::Cell;
use std::ffi::{CStr, c_char, c_void};
use std::ptr;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use raw_window_handle::RawWindowHandle;
use syrup_audio_processors_headless::{EditorHost, ParamEdit, ParamStore, Plugin};

use super::abi::*;
use super::instance::instance;
use super::ports::{PortMap, to_port};
use crate::editor::{Session, window_from_pointer};
use crate::render::contain;

struct Ui {
    session: Rc<Session>,
    host: Rc<Host>,
}

struct Host {
    params: ParamStore,
    ports: PortMap,
    write: Write,
    controller: *mut c_void,
    touch: Option<*const Touch>,
    resize: Option<*const Resize>,
    state_changed: Arc<AtomicBool>,
    session: Weak<Session>,
    is_sending: Cell<bool>,
}

impl Host {
    /// Passes changes from the interface to the host, whose ports hold the values.
    fn send_edits(&self) {
        if self.is_sending.replace(true) {
            return;
        }
        while let Some(edit) = self.params.next_edit() {
            let touch = |index: usize, is_held: bool| {
                if let Some(touch) = self.touch {
                    // SAFETY: the host keeps its features while the interface exists.
                    unsafe { ((*touch).touch)((*touch).handle, self.port(index), is_held) };
                }
            };
            match edit {
                ParamEdit::Begin { index } => touch(index, true),
                ParamEdit::Change { index, value } => {
                    let value = to_port(&self.params, index, value);
                    let value_pointer = ptr::from_ref(&value).cast();
                    // SAFETY: the controller belongs to this function, and the host copies the
                    // number. The protocol 0 stands for one number.
                    unsafe { (self.write)(self.controller, self.port(index), 4, 0, value_pointer) };
                }
                ParamEdit::End { index } => touch(index, false),
            }
        }
        self.is_sending.set(false);
    }

    fn port(&self, index: usize) -> u32 {
        self.ports.param(index) as u32
    }

    fn resize_to(&self, (width, height): (u32, u32)) -> bool {
        self.resize.is_some_and(|resize| {
            // SAFETY: the host keeps its features while the interface exists.
            unsafe { ((*resize).resize)((*resize).handle, width as i32, height as i32) == 0 }
        })
    }
}

impl EditorHost for Host {
    fn params(&self) -> &ParamStore {
        &self.params
    }

    fn edit(&self, edit: ParamEdit) {
        self.params.edit(edit);
        self.send_edits();
    }

    fn state_changed(&self) {
        self.state_changed.store(true, Ordering::Relaxed);
    }

    fn request_size(&self, width: u32, height: u32) -> bool {
        let Some(session) = self.session.upgrade() else {
            return false;
        };
        let size = session.to_host((width, height));
        let is_accepted = self.resize_to(size);
        if is_accepted {
            session.set_size(size);
        }
        is_accepted
    }
}

/// The window that the editor made inside of its parent. Hosts arrange this one.
#[cfg(windows)]
fn child_of(parent: *mut c_void) -> Option<*mut c_void> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GW_CHILD, GetWindow};
    // SAFETY: the system checks the handle.
    let child = unsafe { GetWindow(parent, GW_CHILD) };
    (!child.is_null()).then_some(child)
}

#[cfg(target_os = "macos")]
fn child_of(parent: *mut c_void) -> Option<*mut c_void> {
    // SAFETY: the host passed a live view.
    let parent = unsafe { &*parent.cast::<objc2_app_kit::NSView>() };
    let child = parent.subviews().lastObject()?;
    Some(ptr::from_ref(&*child).cast_mut().cast())
}

#[cfg(target_os = "linux")]
fn child_of(parent: *mut c_void) -> Option<*mut c_void> {
    use x11rb::protocol::xproto::ConnectionExt;
    let (connection, _) = x11rb::connect(None).ok()?;
    let tree = connection.query_tree(parent as usize as u32).ok()?;
    let child = *tree.reply().ok()?.children.last()?;
    Some(child as usize as *mut c_void)
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn child_of(_parent: *mut c_void) -> Option<*mut c_void> {
    None
}

pub(super) unsafe extern "C" fn instantiate<P: Plugin>(
    _descriptor: *const UiDescriptor,
    _plugin_uri: *const c_char,
    _bundle: *const c_char,
    write: Option<Write>,
    controller: *mut c_void,
    widget: *mut *mut c_void,
    features: *const *const Feature,
) -> *mut c_void {
    contain(ptr::null_mut(), || {
        // SAFETY: the host passes a valid list of features.
        let (parent, plugin, map, options, touch, resize) = unsafe {
            (
                feature::<c_void>(features, UI_PARENT),
                feature::<c_void>(features, INSTANCE),
                feature::<Map>(features, URID_MAP),
                feature::<Setting>(features, OPTIONS),
                feature::<Touch>(features, UI_TOUCH),
                feature::<Resize>(features, UI_RESIZE),
            )
        };
        let (Some(parent), Some(plugin), Some(write)) = (parent, plugin, write) else {
            eprintln!("SYRUP cannot open the editor: the host does not share the plugin with it");
            return ptr::null_mut();
        };
        let Some(parent_window): Option<RawWindowHandle> = window_from_pointer(parent.cast_mut())
        else {
            return ptr::null_mut();
        };
        // SAFETY: the feature holds the handle of our own plugin, which lives longer than its
        // interface.
        let instance = unsafe { instance::<P>(plugin.cast_mut()) };
        // SAFETY: LV2 calls every function of the interface on the main thread.
        let Some(session) = Session::new(unsafe { instance.main() }) else {
            return ptr::null_mut();
        };
        if let (Some(map), Some(options)) = (map, options) {
            // SAFETY: the host passes a live map and a list that ends with a zero key, and `float`
            // stands for `f32`.
            let scale = unsafe {
                let urids = Urids::new(&*map);
                setting::<f32>(options, urids.scale, urids.float)
            };
            if let Some(scale) = scale {
                session.set_scale(f64::from(scale));
            }
        }
        let host = Rc::new(Host {
            params: instance.params.clone(),
            ports: instance.ports,
            write,
            controller,
            touch,
            resize,
            state_changed: Arc::clone(&instance.state_changed),
            session: Rc::downgrade(&session),
            is_sending: Cell::new(false),
        });
        host.resize_to(session.size());
        if let Err(error) = session.open(parent_window, Rc::clone(&host) as Rc<dyn EditorHost>) {
            eprintln!("SYRUP could not open the editor: {error}");
            return ptr::null_mut();
        }
        // SAFETY: the host passes a place for the window.
        unsafe { *widget = child_of(parent.cast_mut()).unwrap_or(parent.cast_mut()) };
        Box::into_raw(Box::new(Ui { session, host })).cast()
    })
}

pub(super) unsafe extern "C" fn cleanup(handle: *mut c_void) {
    // SAFETY: the host calls this once, last, with what `instantiate` returned.
    let ui = unsafe { Box::from_raw(handle.cast::<Ui>()) };
    contain((), move || ui.session.close());
}

/// The interface reads parameters from the plugin itself.
pub(super) unsafe extern "C" fn port_event(
    _handle: *mut c_void,
    _port: u32,
    _size: u32,
    _format: u32,
    _data: *const c_void,
) {
}

static IDLE: Idle = Idle { idle };

struct Shared(Resize);

// SAFETY: the handle is always null.
unsafe impl Sync for Shared {}

static RESIZE: Shared = Shared(Resize {
    handle: ptr::null_mut(),
    resize,
});

pub(super) unsafe extern "C" fn extension_data(uri: *const c_char) -> *const c_void {
    // SAFETY: the host passes a valid string.
    let uri = unsafe { CStr::from_ptr(uri) };
    if uri == UI_IDLE {
        ptr::from_ref(&IDLE).cast()
    } else if uri == UI_RESIZE {
        ptr::from_ref(&RESIZE.0).cast()
    } else {
        ptr::null()
    }
}

unsafe extern "C" fn idle(handle: *mut c_void) -> i32 {
    // SAFETY: the host passes what `instantiate` returned.
    let host = Rc::clone(&unsafe { &*handle.cast::<Ui>() }.host);
    contain((), || {
        #[cfg(not(any(windows, target_vendor = "apple")))]
        syrup_events::pump();
        host.send_edits();
    });
    0
}

unsafe extern "C" fn resize(handle: *mut c_void, width: i32, height: i32) -> i32 {
    // SAFETY: the host passes what `instantiate` returned.
    let session = Rc::clone(&unsafe { &*handle.cast::<Ui>() }.session);
    let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height)) else {
        return 1;
    };
    contain(1, || {
        session.set_size(session.constrain((width, height)));
        0
    })
}
