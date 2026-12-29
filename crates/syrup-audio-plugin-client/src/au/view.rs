use std::cell::Cell;
use std::ffi::c_void;
use std::ptr;
use std::rc::{Rc, Weak};

use objc2::rc::Retained;
#[cfg(target_os = "macos")]
use objc2_app_kit::NSView as View;
use objc2_core_foundation::CGSize;
#[cfg(target_os = "ios")]
use objc2_ui_kit::UIView as View;
use syrup_audio_processors_headless::{EditorHost, ParamEdit, ParamStore, Plugin};

use super::abi::*;
use super::extension;
use super::instance::Instance;
use super::properties::INSTANCE;
use crate::apple::editor_view;
use crate::editor::Session;

/// Where a view finds its plugin. A host can run views and plugins in different processes, where
/// the pointer means nothing.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Found {
    instance: *const c_void,
    process: u32,
}

impl Found {
    pub(super) fn new<P: Plugin>(instance: &Instance<P>) -> Self {
        Self {
            instance: ptr::from_ref(instance).cast(),
            process: std::process::id(),
        }
    }
}

struct Host {
    params: ParamStore,
    unit: Rc<Cell<AudioUnit>>,
    session: Weak<Session>,
    /// The view closes its session before it goes away.
    view: *const View,
}

impl Host {
    fn notify(&self, kind: u32, index: usize) {
        let unit = self.unit.get();
        if unit.is_null() {
            return;
        }
        let event = UnitEvent {
            kind,
            unit,
            id: self.params.host_id(index),
            scope: GLOBAL,
            element: 0,
        };
        // SAFETY: the event is valid, and the unit is live until `close` clears it.
        unsafe { notify_listeners(ptr::null_mut(), ptr::null_mut(), &event) };
    }
}

impl EditorHost for Host {
    fn params(&self) -> &ParamStore {
        &self.params
    }

    fn edit(&self, edit: ParamEdit) {
        let (kind, index) = match edit {
            ParamEdit::Begin { index } => (UnitEvent::BEGIN, index),
            ParamEdit::Change { index, value } => {
                self.params.set(index, value);
                (UnitEvent::VALUE, index)
            }
            ParamEdit::End { index } => (UnitEvent::END, index),
        };
        if !self.params.spec(index).hidden {
            self.notify(kind, index);
        }
    }

    fn request_size(&self, width: u32, height: u32) -> bool {
        if self.session.upgrade().is_none() {
            return false;
        }
        let size = CGSize::new(f64::from(width), f64::from(height));
        // SAFETY: the view is live while its session is.
        let view = unsafe { &*self.view };
        #[cfg(target_os = "macos")]
        view.setFrameSize(size);
        extension::ask_for_size(view, size) || cfg!(target_os = "macos")
    }
}

#[cfg(target_os = "macos")]
pub(super) fn exists<P: Plugin>(instance: &Instance<P>) -> bool {
    crate::render::contain(false, || instance.with_main(crate::editor::has_editor))
}

fn open<P: Plugin>(instance: &Instance<P>) -> Option<Retained<View>> {
    let session = instance.with_main(Session::new)?;
    let (params, unit) = (instance.params.clone(), Rc::clone(&instance.unit));
    let weak = Rc::downgrade(&session);
    let is_live = {
        let unit = Rc::clone(&unit);
        move || !unit.get().is_null()
    };
    let host = |view| {
        Rc::new(Host {
            params,
            unit,
            session: weak,
            view,
        }) as Rc<dyn EditorHost>
    };
    let view = editor_view(Rc::clone(&session), host, is_live)?;
    let mut sessions = instance.sessions.borrow_mut();
    sessions.retain(|session| session.strong_count() > 0);
    sessions.push(Rc::downgrade(&session));
    Some(view)
}

/// A new view for a plugin of type `P` in this process.
///
/// # Safety
///
/// `unit` must be a live Audio Unit.
pub(super) unsafe fn view_of<P: Plugin>(unit: AudioUnit) -> Option<Retained<View>> {
    let mut found = Found {
        instance: ptr::null(),
        process: 0,
    };
    let mut size = size_of::<Found>() as u32;
    // SAFETY: the caller passes a live unit, and the target has the size that it names.
    let status = unsafe {
        get_unit_property(
            unit,
            INSTANCE,
            GLOBAL,
            0,
            (&raw mut found).cast(),
            &mut size,
        )
    };
    if status != OK || found.instance.is_null() || found.process != std::process::id() {
        return None;
    }
    // SAFETY: a live plugin of this type and process gave the pointer.
    open(unsafe { &*found.instance.cast::<Instance<P>>() })
}
