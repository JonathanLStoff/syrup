use std::ffi::{CStr, c_char};
use std::ptr;
use std::rc::Rc;

use clap_sys::ext::context_menu::*;
use clap_sys::ext::gui::*;
use clap_sys::ext::params::{CLAP_EXT_PARAMS, clap_host_params};
use clap_sys::ext::state::{CLAP_EXT_STATE, clap_host_state};
use clap_sys::host::clap_host;
use clap_sys::id::CLAP_INVALID_ID;
use clap_sys::plugin::clap_plugin;
use syrup_audio_processors_headless::{EditorHost, ParamEdit, ParamStore, Plugin};

use super::instance::{Instance, host_extension, instance};
use crate::editor::{Session, has_editor, window_from_pointer};
use crate::render::contain;

#[cfg(windows)]
const WINDOW_API: &CStr = CLAP_WINDOW_API_WIN32;
#[cfg(target_os = "macos")]
const WINDOW_API: &CStr = CLAP_WINDOW_API_COCOA;
#[cfg(target_os = "ios")]
const WINDOW_API: &CStr = CLAP_WINDOW_API_UIKIT;
#[cfg(not(any(windows, target_vendor = "apple")))]
const WINDOW_API: &CStr = CLAP_WINDOW_API_X11;

struct Host {
    host: *const clap_host,
    params: ParamStore,
    session: std::rc::Weak<Session>,
}

impl EditorHost for Host {
    fn params(&self) -> &ParamStore {
        &self.params
    }

    fn edit(&self, edit: ParamEdit) {
        self.params.edit(edit);
        // SAFETY: the host outlives the plugin, and an editor closes before its plugin.
        unsafe {
            let params = host_extension::<clap_host_params>(self.host, CLAP_EXT_PARAMS);
            if let Some(request_flush) = params.and_then(|params| params.request_flush) {
                request_flush(self.host);
            }
        }
    }

    fn state_changed(&self) {
        // SAFETY: the host outlives the plugin, and an editor closes before its plugin.
        unsafe {
            let state = host_extension::<clap_host_state>(self.host, CLAP_EXT_STATE);
            if let Some(mark_dirty) = state.and_then(|state| state.mark_dirty) {
                mark_dirty(self.host);
            }
        }
    }

    fn request_size(&self, width: u32, height: u32) -> bool {
        let Some(session) = self.session.upgrade() else {
            return false;
        };
        let (width, height) = session.to_host((width, height));
        // SAFETY: the host outlives the plugin, and an editor closes before its plugin.
        let accepted = unsafe {
            let gui = host_extension::<clap_host_gui>(self.host, CLAP_EXT_GUI);
            gui.and_then(|gui| gui.request_resize)
                .is_some_and(|request| request(self.host, width, height))
        };
        if accepted {
            session.set_size((width, height));
        }
        accepted
    }

    fn show_menu(&self, index: Option<usize>, x: u32, y: u32) -> bool {
        let Some(session) = self.session.upgrade() else {
            return false;
        };
        let (x, y) = session.to_host((x, y));
        let target = clap_context_menu_target {
            kind: index.map_or(CLAP_CONTEXT_MENU_TARGET_KIND_GLOBAL, |_| {
                CLAP_CONTEXT_MENU_TARGET_KIND_PARAM
            }),
            id: index.map_or(CLAP_INVALID_ID, |index| self.params.host_id(index)),
        };
        // SAFETY: the host outlives the plugin, and an editor closes before its plugin.
        unsafe {
            let menu = host_extension::<clap_host_context_menu>(self.host, CLAP_EXT_CONTEXT_MENU)
                .or_else(|| host_extension(self.host, CLAP_EXT_CONTEXT_MENU_COMPAT));
            menu.is_some_and(|menu| {
                menu.can_popup.is_some_and(|can| can(self.host))
                    && menu
                        .popup
                        .is_some_and(|popup| popup(self.host, &target, 0, x as i32, y as i32))
            })
        }
    }
}

#[cfg(not(any(windows, target_vendor = "apple")))]
mod host_timer {
    use std::ffi::c_void;
    use std::ptr;

    use clap_sys::ext::timer_support::*;
    use clap_sys::host::clap_host;
    use clap_sys::id::{CLAP_INVALID_ID, clap_id};
    use clap_sys::plugin::clap_plugin;

    use super::host_extension;

    const INTERVAL_MILLISECONDS: u32 = 16;

    static TABLE: clap_plugin_timer_support = clap_plugin_timer_support {
        on_timer: Some(on_timer),
    };

    unsafe extern "C" fn on_timer(_plugin: *const clap_plugin, _timer: clap_id) {
        syrup_events::pump();
    }

    pub(in crate::clap) fn table() -> *const c_void {
        ptr::from_ref(&TABLE).cast()
    }

    /// The host runs the only loop here, so messages arrive through a timer of the host.
    pub(super) fn start(host: *const clap_host) -> Option<clap_id> {
        let mut timer = CLAP_INVALID_ID;
        // SAFETY: the host outlives the plugin, and `timer` is writable.
        let started = unsafe {
            host_extension::<clap_host_timer_support>(host, CLAP_EXT_TIMER_SUPPORT)?
                .register_timer?(host, INTERVAL_MILLISECONDS, &mut timer)
        };
        started.then_some(timer)
    }

    pub(super) fn stop(host: *const clap_host, timer: clap_id) {
        // SAFETY: the host outlives the plugin, and `timer` came from this host.
        unsafe {
            let timers = host_extension::<clap_host_timer_support>(host, CLAP_EXT_TIMER_SUPPORT);
            if let Some(unregister) = timers.and_then(|timers| timers.unregister_timer) {
                unregister(host, timer);
            }
        }
    }
}

#[cfg(not(any(windows, target_vendor = "apple")))]
pub(super) use host_timer::table as timer_table;

pub(super) struct Table<P>(std::marker::PhantomData<P>);

impl<P: Plugin> Table<P> {
    pub(super) const GUI: clap_plugin_gui = clap_plugin_gui {
        is_api_supported: Some(is_api_supported::<P>),
        get_preferred_api: Some(preferred_api),
        create: Some(create::<P>),
        destroy: Some(destroy::<P>),
        set_scale: Some(set_scale::<P>),
        get_size: Some(size::<P>),
        can_resize: Some(can_resize::<P>),
        get_resize_hints: Some(resize_hints::<P>),
        adjust_size: Some(adjust_size::<P>),
        set_size: Some(set_size::<P>),
        set_parent: Some(set_parent::<P>),
        set_transient: Some(set_transient),
        suggest_title: Some(suggest_title),
        show: Some(show::<P>),
        hide: Some(hide::<P>),
    };
}

impl<P: Plugin> Instance<P> {
    pub(super) fn close_editor(&self) {
        #[cfg(not(any(windows, target_vendor = "apple")))]
        if let Some(timer) = self.timer.take() {
            host_timer::stop(self.host, timer);
        }
        let session = self.editor.borrow_mut().take();
        if let Some(session) = session {
            contain((), || session.close());
        }
    }
}

/// Runs `run` with the open editor. It keeps the editor alive even if the host destroys it
/// meanwhile.
fn with_session<P: Plugin, R>(
    plugin: *const clap_plugin,
    fallback: R,
    run: impl FnOnce(&Instance<P>, &Rc<Session>) -> R,
) -> R {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(plugin) };
    let session = instance.editor.borrow().clone();
    match session {
        Some(session) => contain(fallback, || run(instance, &session)),
        None => fallback,
    }
}

unsafe extern "C" fn is_api_supported<P: Plugin>(
    plugin: *const clap_plugin,
    api: *const c_char,
    is_floating: bool,
) -> bool {
    // SAFETY: the host passes our live plugin and a valid string.
    let (instance, api) = unsafe { (instance::<P>(plugin), CStr::from_ptr(api)) };
    // SAFETY: CLAP calls every editor function on the main thread.
    let exists = || contain(false, || has_editor(unsafe { instance.main() }));
    !is_floating && api == WINDOW_API && exists()
}

unsafe extern "C" fn preferred_api(
    _plugin: *const clap_plugin,
    api: *mut *const c_char,
    is_floating: *mut bool,
) -> bool {
    // SAFETY: the host passes writable values.
    unsafe {
        *api = WINDOW_API.as_ptr();
        *is_floating = false;
    }
    true
}

unsafe extern "C" fn create<P: Plugin>(
    plugin: *const clap_plugin,
    api: *const c_char,
    is_floating: bool,
) -> bool {
    // SAFETY: the host passes our live plugin and a valid string.
    if !unsafe { is_api_supported::<P>(plugin, api, is_floating) } {
        return false;
    }
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(plugin) };
    contain(false, || {
        // SAFETY: CLAP calls this on the main thread.
        let session = Session::new(unsafe { instance.main() });
        let exists = session.is_some();
        *instance.editor.borrow_mut() = session;
        exists
    })
}

unsafe extern "C" fn destroy<P: Plugin>(plugin: *const clap_plugin) {
    // SAFETY: the host passes our live plugin.
    unsafe { instance::<P>(plugin) }.close_editor();
}

unsafe extern "C" fn set_scale<P: Plugin>(plugin: *const clap_plugin, scale: f64) -> bool {
    with_session::<P, _>(plugin, false, |_, session| session.set_scale(scale))
}

unsafe extern "C" fn size<P: Plugin>(
    plugin: *const clap_plugin,
    width: *mut u32,
    height: *mut u32,
) -> bool {
    with_session::<P, _>(plugin, false, |_, session| {
        // SAFETY: the host passes writable numbers.
        unsafe { (*width, *height) = session.size() };
        true
    })
}

unsafe extern "C" fn can_resize<P: Plugin>(plugin: *const clap_plugin) -> bool {
    with_session::<P, _>(plugin, false, |_, session| session.can_resize())
}

unsafe extern "C" fn resize_hints<P: Plugin>(
    plugin: *const clap_plugin,
    hints: *mut clap_gui_resize_hints,
) -> bool {
    with_session::<P, _>(plugin, false, |_, session| {
        // SAFETY: the host passes writable space for the hints.
        unsafe {
            *hints = clap_gui_resize_hints {
                can_resize_horizontally: session.can_resize(),
                can_resize_vertically: session.can_resize(),
                preserve_aspect_ratio: false,
                aspect_ratio_width: 1,
                aspect_ratio_height: 1,
            };
        }
        true
    })
}

unsafe extern "C" fn adjust_size<P: Plugin>(
    plugin: *const clap_plugin,
    width: *mut u32,
    height: *mut u32,
) -> bool {
    with_session::<P, _>(plugin, false, |_, session| {
        // SAFETY: the host passes numbers that can be read and written.
        unsafe { (*width, *height) = session.constrain((*width, *height)) };
        true
    })
}

unsafe extern "C" fn set_size<P: Plugin>(
    plugin: *const clap_plugin,
    width: u32,
    height: u32,
) -> bool {
    with_session::<P, _>(plugin, false, |_, session| {
        session.set_size((width, height));
        true
    })
}

unsafe extern "C" fn set_parent<P: Plugin>(
    plugin: *const clap_plugin,
    window: *const clap_window,
) -> bool {
    with_session::<P, _>(plugin, false, |instance, session| {
        // SAFETY: the host passes a valid window whose handle matches the interface it chose.
        let Some(parent) = window_from_pointer(unsafe { (*window).specific.ptr }) else {
            return false;
        };
        let host = Rc::new(Host {
            host: instance.host,
            params: instance.params.clone(),
            session: Rc::downgrade(session),
        });
        match session.open(parent, host) {
            Ok(()) => {
                #[cfg(not(any(windows, target_vendor = "apple")))]
                match host_timer::start(instance.host) {
                    Some(timer) => instance.timer.set(Some(timer)),
                    None => {
                        eprintln!("SYRUP cannot run the editor: the host has no timers");
                        session.close();
                        return false;
                    }
                }
                true
            }
            Err(error) => {
                eprintln!("SYRUP could not open the editor: {error}");
                false
            }
        }
    })
}

unsafe extern "C" fn set_transient(
    _plugin: *const clap_plugin,
    _window: *const clap_window,
) -> bool {
    false
}

unsafe extern "C" fn suggest_title(_plugin: *const clap_plugin, _title: *const c_char) {}

unsafe extern "C" fn show<P: Plugin>(plugin: *const clap_plugin) -> bool {
    with_session::<P, _>(plugin, false, |_, session| {
        session.set_visible(true);
        true
    })
}

unsafe extern "C" fn hide<P: Plugin>(plugin: *const clap_plugin) -> bool {
    with_session::<P, _>(plugin, false, |_, session| {
        session.set_visible(false);
        true
    })
}

pub(super) fn table<P: Plugin>() -> *const std::ffi::c_void {
    ptr::from_ref(const { &Table::<P>::GUI }).cast()
}
