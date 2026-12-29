//! Lets screen readers on macOS ask a view that another library made.
//!
//! `accesskit_macos::SubclassingAdapter` does the same, but it remembers the class of every view
//! for ever. The window library makes a new class for each window and destroys it, so a later
//! window could get a class that no longer exists.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::CString;
use std::rc::Rc;

use accesskit::{ActionHandler, ActivationHandler, TreeUpdate};
use accesskit_macos::Adapter;
use objc2::ffi::objc_disposeClassPair;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, ClassBuilder, Sel};
use objc2::sel;
use objc2_core_foundation::CGPoint;

struct Shared {
    adapter: Adapter,
    activation: Box<dyn ActivationHandler>,
}

thread_local! {
    static VIEWS: RefCell<HashMap<*const AnyObject, Rc<RefCell<Shared>>>> = RefCell::default();
}

/// Answers a question for a view, or with nothing if its adapter is gone or busy.
fn answer<T>(
    view: &AnyObject,
    ask: impl FnOnce(&mut Adapter, &mut dyn ActivationHandler) -> *mut T,
) -> *mut AnyObject {
    let shared = VIEWS.with_borrow(|views| views.get(&std::ptr::from_ref(view)).cloned());
    let Some(shared) = shared else {
        return std::ptr::null_mut();
    };
    let Ok(mut shared) = shared.try_borrow_mut() else {
        return std::ptr::null_mut();
    };
    let Shared {
        adapter,
        activation,
    } = &mut *shared;
    ask(adapter, &mut **activation).cast()
}

extern "C-unwind" fn children(view: &AnyObject, _selector: Sel) -> *mut AnyObject {
    answer(view, |adapter, activation| {
        adapter.view_children(activation)
    })
}

extern "C-unwind" fn focus(view: &AnyObject, _selector: Sel) -> *mut AnyObject {
    answer(view, |adapter, activation| adapter.focus(activation))
}

extern "C-unwind" fn hit_test(view: &AnyObject, _selector: Sel, point: CGPoint) -> *mut AnyObject {
    answer(view, |adapter, activation| {
        #[expect(
            clippy::missing_transmute_annotations,
            reason = "the older version cannot be named here"
        )]
        // SAFETY: both are the system's point of two numbers, from two versions of one library.
        let point = unsafe { std::mem::transmute::<CGPoint, _>(point) };
        adapter.hit_test(point, activation)
    })
}

pub(crate) struct ViewAdapter {
    view: Retained<AnyObject>,
    before: &'static AnyClass,
    class: &'static AnyClass,
    shared: Rc<RefCell<Shared>>,
}

impl ViewAdapter {
    /// # Safety
    ///
    /// `view` is a live `NSView`, and this is the main thread.
    pub(crate) unsafe fn new(
        view: *mut AnyObject,
        activation: impl ActivationHandler + 'static,
        actions: impl ActionHandler + 'static,
    ) -> Option<Self> {
        // SAFETY: the caller passes a live view.
        let view = unsafe { Retained::retain(view) }?;
        let pointer = Retained::as_ptr(&view);
        // SAFETY: a class outlives its objects, and this keeps the view.
        let before = unsafe { &*std::ptr::from_ref(view.class()) };
        let name = format!("Accessible{}", before.name().to_string_lossy());
        let mut builder = ClassBuilder::new(&CString::new(name).ok()?, before)?;
        // SAFETY: the types are the ones that `NSAccessibility` gives these methods.
        unsafe {
            builder.add_method(
                sel!(accessibilityChildren),
                children as extern "C-unwind" fn(_, _) -> _,
            );
            builder.add_method(
                sel!(accessibilityFocusedUIElement),
                focus as extern "C-unwind" fn(_, _) -> _,
            );
            builder.add_method(
                sel!(accessibilityHitTest:),
                hit_test as extern "C-unwind" fn(_, _, _) -> _,
            );
        }
        let class = builder.register();
        // SAFETY: the view is live.
        let adapter = unsafe { Adapter::new(pointer.cast_mut().cast(), false, actions) };
        let shared = Rc::new(RefCell::new(Shared {
            adapter,
            activation: Box::new(activation),
        }));
        VIEWS.with_borrow_mut(|views| views.insert(pointer, Rc::clone(&shared)));
        // SAFETY: the new class is a subclass without variables of its own.
        unsafe { AnyObject::set_class(&view, class) };
        Some(Self {
            view,
            before,
            class,
            shared,
        })
    }

    pub(crate) fn update(&mut self, update: TreeUpdate) {
        let events = self.shared.borrow_mut().adapter.update_if_active(|| update);
        if let Some(events) = events {
            events.raise();
        }
    }

    pub(crate) fn set_focused(&mut self, is_focused: bool) {
        let events = self
            .shared
            .borrow_mut()
            .adapter
            .update_view_focus_state(is_focused);
        if let Some(events) = events {
            events.raise();
        }
    }
}

impl Drop for ViewAdapter {
    fn drop(&mut self) {
        VIEWS.with_borrow_mut(|views| views.remove(&Retained::as_ptr(&self.view)));
        // The system puts its own class on top while something observes the view. Then both stay.
        if self.view.class() != self.class {
            return;
        }
        // SAFETY: the view gets the class that it was made with. After that nothing uses ours,
        // which only this view ever had.
        unsafe {
            AnyObject::set_class(&self.view, self.before);
            objc_disposeClassPair(std::ptr::from_ref(self.class).cast_mut());
        }
    }
}
