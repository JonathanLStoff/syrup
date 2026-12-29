//! The view that holds an editor on macOS, iPhone and iPad.

use std::cell::Cell;
use std::ffi::{CStr, CString, c_void};
use std::ptr;
use std::rc::Rc;

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, ClassBuilder, Sel};
use objc2::{ClassType, msg_send, sel};
#[cfg(target_os = "macos")]
use objc2_app_kit::{NSAutoresizingMaskOptions, NSView as View};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
#[cfg(target_os = "ios")]
use objc2_ui_kit::UIView as View;
use syrup_audio_processors_headless::EditorHost;

use crate::editor::{Session, window_from_pointer};
use crate::render::contain;

const SHOWN: &CStr = c"syrupShown";

/// What a view shows. Hosts put the view into a window after they get it, and a WebView opens only
/// in a view that has a window.
struct Shown {
    session: Rc<Session>,
    host: Rc<dyn EditorHost>,
    may_open: Box<dyn Fn() -> bool>,
    is_open: Cell<bool>,
    /// The part of the view that the editor fills. It shrinks editors that are larger than the
    /// screen.
    #[cfg(target_os = "ios")]
    content: Retained<View>,
}

/// A class name that no other plugin in the same process has.
pub(crate) fn class_name(role: &str, plugin: &str) -> CString {
    static HERE: u8 = 0;
    let plugin: String = plugin
        .chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() {
                letter
            } else {
                '_'
            }
        })
        .collect();
    let name = format!("Syrup{role}_{plugin}_{:x}", ptr::from_ref(&HERE) as usize);
    CString::new(name).unwrap_or_default()
}

fn place(view: &AnyObject) -> *mut *mut c_void {
    let Some(variable) = view.class().instance_variable(SHOWN) else {
        return ptr::null_mut();
    };
    // SAFETY: the variable has this type in the only class that calls this.
    unsafe { variable.load_ptr::<*mut c_void>(view) }
}

/// What a view shows, kept alive by the result.
fn shown(view: &AnyObject) -> Option<Rc<Shown>> {
    // SAFETY: the variable is null or holds a pointer from `Rc::into_raw`.
    unsafe {
        let shown = (*place(view).as_ref()?).cast::<Shown>();
        if shown.is_null() {
            return None;
        }
        Rc::increment_strong_count(shown);
        Some(Rc::from_raw(shown))
    }
}

fn points(length: f64) -> u32 {
    length.round().max(1.0) as u32
}

#[cfg(target_os = "macos")]
unsafe extern "C-unwind" fn set_frame_size(view: *mut AnyObject, _selector: Sel, size: CGSize) {
    // SAFETY: AppKit passes a live view of our class, whose parent class is `NSView`.
    let view = unsafe {
        let _: () = msg_send![super(&*view, View::class()), setFrameSize: size];
        &*view
    };
    contain((), || {
        if let Some(shown) = shown(view) {
            shown
                .session
                .set_size((points(size.width), points(size.height)));
        }
    });
}

/// Fits the editor between the notch and the other parts that the system covers.
#[cfg(target_os = "ios")]
unsafe extern "C-unwind" fn layout_subviews(view: *mut AnyObject, _selector: Sel) {
    // SAFETY: UIKit passes a live view of our class, whose parent class is `UIView`.
    let view = unsafe {
        let _: () = msg_send![super(&*view, View::class()), layoutSubviews];
        &*view.cast::<View>()
    };
    contain((), || {
        let Some(shown) = shown(view) else {
            return;
        };
        let (whole, covered) = (view.bounds().size, view.safeAreaInsets());
        let width = (whole.width - covered.left - covered.right).max(1.0);
        let height = (whole.height - covered.top - covered.bottom).max(1.0);
        let size = shown.session.constrain((points(width), points(height)));
        let (wide, high) = (f64::from(size.0), f64::from(size.1));
        let scale = (width / wide).min(height / high).min(1.0);
        shown
            .content
            .setTransform(objc2_core_foundation::CGAffineTransform {
                a: scale,
                b: 0.0,
                c: 0.0,
                d: scale,
                tx: 0.0,
                ty: 0.0,
            });
        shown
            .content
            .setBounds(CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(wide, high)));
        shown.content.setCenter(CGPoint::new(
            covered.left + width / 2.0,
            covered.top + height / 2.0,
        ));
        shown.session.set_size(size);
        fill(&shown.content);
    });
}

#[cfg(target_os = "ios")]
fn color_name() -> Retained<objc2_foundation::NSString> {
    objc2_foundation::NSString::from_str("backgroundColor")
}

/// Gives the space around the page the color of the page, which the editor sets on the inner view.
#[cfg(target_os = "ios")]
unsafe extern "C-unwind" fn color_changed(
    view: *mut AnyObject,
    _selector: Sel,
    _path: *mut AnyObject,
    content: *mut AnyObject,
    _change: *mut AnyObject,
    _context: *mut c_void,
) {
    // SAFETY: the system passes a live view of our class and its live inner view.
    let (view, content) = unsafe { (&*view.cast::<View>(), &*content.cast::<View>()) };
    contain((), || {
        view.setBackgroundColor(content.backgroundColor().as_deref());
        if let Some(parent) = view.superview() {
            parent.setNeedsLayout();
        }
    });
}

/// Makes the page as large as the view that holds it. `wry` sets no sizes on iOS.
#[cfg(target_os = "ios")]
fn fill(content: &View) {
    for page in content.subviews() {
        let area = content.bounds();
        page.setBounds(CGRect::new(CGPoint::new(0.0, 0.0), area.size));
        page.setCenter(CGPoint::new(area.size.width / 2.0, area.size.height / 2.0));
    }
}

unsafe extern "C-unwind" fn did_move_to_window(view: *mut AnyObject, _selector: Sel) {
    // SAFETY: the system passes a live view of our class, whose parent class is `View`.
    let view = unsafe {
        #[cfg(target_os = "macos")]
        let _: () = msg_send![super(&*view, View::class()), viewDidMoveToWindow];
        #[cfg(target_os = "ios")]
        let _: () = msg_send![super(&*view, View::class()), didMoveToWindow];
        &*view.cast::<View>()
    };
    contain((), || {
        let Some(shown) = shown(view).filter(|_| view.window().is_some()) else {
            return;
        };
        if !(shown.may_open)() || shown.is_open.replace(true) {
            return;
        }
        #[cfg(target_os = "macos")]
        let parent = ptr::from_ref(view);
        #[cfg(target_os = "ios")]
        let parent = {
            view.layoutIfNeeded();
            &raw const *shown.content
        };
        let Some(parent) = window_from_pointer(parent.cast_mut().cast()) else {
            return;
        };
        if let Err(error) = shown.session.open(parent, Rc::clone(&shown.host)) {
            eprintln!("SYRUP cannot open the editor: {error}");
        }
        #[cfg(target_os = "ios")]
        fill(&shown.content);
    });
}

unsafe extern "C-unwind" fn dealloc(view: *mut AnyObject, _selector: Sel) {
    // SAFETY: the system calls this once, last. The variable holds a pointer from `Rc::into_raw`.
    unsafe {
        let place = place(&*view);
        if !place.is_null() {
            let shown = ptr::replace(place, ptr::null_mut()).cast::<Shown>();
            if !shown.is_null() {
                let shown = Rc::from_raw(shown);
                #[cfg(target_os = "ios")]
                let _: () = msg_send![
                    &*shown.content,
                    removeObserver: view,
                    forKeyPath: &*color_name(),
                ];
                contain((), || shown.session.close());
            }
        }
        let _: () = msg_send![super(view, View::class()), dealloc];
    }
}

fn view_class() -> Option<&'static AnyClass> {
    let name = class_name("View", "");
    if let Some(class) = AnyClass::get(&name) {
        return Some(class);
    }
    let mut class = ClassBuilder::new(&name, View::class())?;
    class.add_ivar::<*mut c_void>(SHOWN);
    // SAFETY: the functions have the types of the methods they replace.
    unsafe {
        #[cfg(target_os = "macos")]
        {
            class.add_method(
                sel!(setFrameSize:),
                set_frame_size as unsafe extern "C-unwind" fn(_, _, _),
            );
            class.add_method(
                sel!(viewDidMoveToWindow),
                did_move_to_window as unsafe extern "C-unwind" fn(_, _),
            );
        }
        #[cfg(target_os = "ios")]
        {
            class.add_method(
                sel!(layoutSubviews),
                layout_subviews as unsafe extern "C-unwind" fn(_, _),
            );
            class.add_method(
                sel!(safeAreaInsetsDidChange),
                layout_subviews_later as unsafe extern "C-unwind" fn(_, _),
            );
            class.add_method(
                sel!(observeValueForKeyPath:ofObject:change:context:),
                color_changed as unsafe extern "C-unwind" fn(_, _, _, _, _, _),
            );
            class.add_method(
                sel!(didMoveToWindow),
                did_move_to_window as unsafe extern "C-unwind" fn(_, _),
            );
        }
        class.add_method(sel!(dealloc), dealloc as unsafe extern "C-unwind" fn(_, _));
    }
    Some(class.register())
}

#[cfg(target_os = "ios")]
unsafe extern "C-unwind" fn layout_subviews_later(view: *mut AnyObject, _selector: Sel) {
    // SAFETY: UIKit passes a live view.
    unsafe { &*view.cast::<View>() }.setNeedsLayout();
}

/// A view that opens the editor of `session` once it is in a window. `host` makes the editor's host
/// for the view, which outlives it. `may_open` says whether the plugin still exists.
pub(crate) fn editor_view(
    session: Rc<Session>,
    host: impl FnOnce(*const View) -> Rc<dyn EditorHost>,
    may_open: impl Fn() -> bool + 'static,
) -> Option<Retained<View>> {
    let (width, height) = session.size();
    let frame = CGRect::new(
        CGPoint::new(0.0, 0.0),
        CGSize::new(f64::from(width), f64::from(height)),
    );
    // SAFETY: the class is a kind of `View`, and this is its usual constructor.
    let view: Retained<View> = unsafe {
        let view: Allocated<View> = msg_send![view_class()?, alloc];
        msg_send![view, initWithFrame: frame]
    };
    #[cfg(target_os = "macos")]
    if session.can_resize() {
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
    }
    #[cfg(target_os = "ios")]
    let content = {
        // SAFETY: this is the usual constructor of a view.
        let content: Retained<View> = unsafe {
            let content: Allocated<View> = msg_send![View::class(), alloc];
            msg_send![content, initWithFrame: frame]
        };
        view.setAutoresizingMask(
            objc2_ui_kit::UIViewAutoresizing::FlexibleWidth
                | objc2_ui_kit::UIViewAutoresizing::FlexibleHeight,
        );
        view.setBackgroundColor(Some(&objc2_ui_kit::UIColor::blackColor()));
        view.addSubview(&content);
        // SAFETY: the view has the method that this calls, and `dealloc` ends it.
        let _: () = unsafe {
            msg_send![
                &*content,
                addObserver: &*view,
                forKeyPath: &*color_name(),
                options: 0_usize,
                context: ptr::null_mut::<c_void>(),
            ]
        };
        content
    };
    let shown = Rc::new(Shown {
        host: host(&*view),
        may_open: Box::new(may_open),
        session,
        is_open: Cell::new(false),
        #[cfg(target_os = "ios")]
        content,
    });
    // SAFETY: the view was just made with this variable, which starts as null.
    unsafe { *place(&view) = Rc::into_raw(shown).cast_mut().cast() };
    Some(view)
}
