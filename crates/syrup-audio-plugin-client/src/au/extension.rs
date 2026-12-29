//! Audio Units version 3. An app extension runs the version 2 plugin behind Apple's
//! `AUAudioUnitV2Bridge`.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_void};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};

use objc2::encode::{Encode, Encoding};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, AnyProtocol, Bool, ClassBuilder, Sel};
use objc2::{msg_send, sel};
#[cfg(target_os = "macos")]
use objc2_app_kit::NSView as View;
use objc2_core_foundation::{CFString, CGPoint, CGRect, CGSize};
#[cfg(target_os = "ios")]
use objc2_ui_kit::UIView as View;

use super::abi::*;
use super::factory::Registration;
use crate::render::contain;

const STATE: &CStr = c"syrupState";
const CONTROLLER: &CStr = c"SyrupAudioUnitController";
/// `kAudioComponentFlag_SandboxSafe`
const SANDBOX_SAFE: u32 = 2;

static IS_EXTENSION: AtomicBool = AtomicBool::new(false);

/// Makes the editor of a unit in this process.
pub(super) type MakeView = fn(AudioUnit) -> Option<Retained<View>>;

pub type Factory = unsafe extern "C" fn(*const ComponentDescription) -> *mut c_void;

// SAFETY: this is the layout of `AudioComponentDescription`.
unsafe impl Encode for ComponentDescription {
    const ENCODING: Encoding = Encoding::Struct("AudioComponentDescription", &[u32::ENCODING; 5]);
}

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    #[link_name = "AudioComponentRegister"]
    fn register_component(
        description: *const ComponentDescription,
        name: *const CFString,
        version: u32,
        factory: Factory,
    ) -> *mut c_void;
}

unsafe extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_sync_f(
        queue: *const c_void,
        context: *mut c_void,
        work: unsafe extern "C" fn(*mut c_void),
    );
    fn pthread_main_np() -> i32;
}

/// Turns the description of the extension into that of the plugin inside of it, and back. With the
/// same description for both, the bridge finds the extension instead of the plugin.
fn swapped(description: ComponentDescription) -> ComponentDescription {
    ComponentDescription {
        manufacturer: description.manufacturer ^ u32::from_be_bytes([0x20; 4]),
        ..description
    }
}

/// The description of the plugin that the system wants the factory to make.
pub(super) fn requested(description: ComponentDescription) -> ComponentDescription {
    if IS_EXTENSION.load(Ordering::Relaxed) {
        swapped(description)
    } else {
        description
    }
}

/// Runs `work` on the main thread and waits for it.
fn on_main<R>(work: impl FnOnce() -> R) -> R {
    struct Job<F, R> {
        work: Option<F>,
        result: Option<R>,
    }
    unsafe extern "C" fn run<F: FnOnce() -> R, R>(job: *mut c_void) {
        // SAFETY: the caller passes its own job and waits for this.
        let job = unsafe { &mut *job.cast::<Job<F, R>>() };
        job.result = job
            .work
            .take()
            .and_then(|work| std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).ok());
    }
    fn start<F: FnOnce() -> R, R>(work: F) -> Option<R> {
        let mut job = Job {
            work: Some(work),
            result: None,
        };
        // SAFETY: the queue always exists, and the job lives until the call returns.
        unsafe {
            dispatch_sync_f(
                &raw const _dispatch_main_q,
                (&raw mut job).cast(),
                run::<F, R>,
            );
        }
        job.result
    }
    // SAFETY: this has no requirements.
    if unsafe { pthread_main_np() } != 0 {
        return work();
    }
    start(work).unwrap_or_else(|| panic!("the work on the main thread panicked"))
}

/// Runs `work` on the thread that owns the plugin. Hosts of version 2 use that thread themselves,
/// and the system calls extensions on any thread.
pub(super) fn on_owner<R>(work: impl FnOnce() -> R) -> R {
    if IS_EXTENSION.load(Ordering::Relaxed) {
        on_main(work)
    } else {
        work()
    }
}

/// What the view controller of the extension holds. It belongs to the main thread.
#[derive(Default)]
struct State {
    unit: RefCell<Option<Retained<AnyObject>>>,
    view: Cell<Option<MakeView>>,
    is_shown: Cell<bool>,
}

struct Plugins(&'static [Registration]);

static PLUGINS: std::sync::OnceLock<Plugins> = std::sync::OnceLock::new();

fn place(controller: &AnyObject) -> *mut *mut c_void {
    let Some(variable) = controller.class().instance_variable(STATE) else {
        return ptr::null_mut();
    };
    // SAFETY: the variable has this type in the only class that calls this.
    unsafe { variable.load_ptr::<*mut c_void>(controller) }
}

/// The state of a controller of our class.
fn state(controller: &AnyObject) -> &State {
    let place = place(controller);
    // SAFETY: only the main thread uses the variable, and it holds a pointer from `Box::into_raw`
    // until the controller goes away.
    unsafe {
        if (*place).is_null() {
            *place = Box::into_raw(Box::<State>::default()).cast();
        }
        &*(*place).cast::<State>()
    }
}

/// Puts the editor into the view of the controller when both exist.
fn connect(controller: &AnyObject) {
    let state = state(controller);
    // SAFETY: every view controller has this method.
    let is_loaded: Bool = unsafe { msg_send![controller, isViewLoaded] };
    let (Some(view), false, true) = (state.view.get(), state.is_shown.get(), is_loaded.as_bool())
    else {
        return;
    };
    let unit = state.unit.borrow().clone();
    let Some(unit) = unit else {
        return;
    };
    // SAFETY: the bridge has this property, and its unit lives as long as it.
    let unit: AudioUnit = unsafe { msg_send![&*unit, audioUnit] };
    if unit.is_null() {
        return;
    }
    let Some(view) = view(unit) else {
        return;
    };
    state.is_shown.set(true);
    // SAFETY: the view of a controller is a `View`, and the methods have these types.
    unsafe {
        let root: Retained<View> = msg_send![controller, view];
        let size = view.frame().size;
        let _: () = msg_send![controller, setPreferredContentSize: size];
        #[cfg(target_os = "macos")]
        root.setFrameSize(size);
        #[cfg(target_os = "ios")]
        view.setFrame(root.bounds());
        root.addSubview(&view);
    }
}

/// Asks the host of an extension for another size. Returns `false` if the view is in no extension.
pub(super) fn ask_for_size(view: &View, size: CGSize) -> bool {
    if !IS_EXTENSION.load(Ordering::Relaxed) {
        return false;
    }
    // SAFETY: views have these methods, and only our controllers get the last message.
    unsafe {
        let root: Option<Retained<View>> = msg_send![view, superview];
        let next: Option<Retained<AnyObject>> =
            root.and_then(|root| msg_send![&*root, nextResponder]);
        let Some(controller) = next.filter(|next| next.class().name() == CONTROLLER) else {
            return false;
        };
        let _: () = msg_send![&*controller, setPreferredContentSize: size];
    }
    true
}

unsafe extern "C-unwind" fn create_unit(
    this: *mut AnyObject,
    _selector: Sel,
    description: ComponentDescription,
    error: *mut *mut AnyObject,
) -> *mut AnyObject {
    let unit = contain(None, || {
        on_main(|| {
            let plugins = PLUGINS.get()?.0;
            let plugin = plugins.iter().find(|plugin| plugin.is(&description))?;
            // SAFETY: the class is a kind of `AUAudioUnit`, this is its usual constructor, and the
            // system passes null or a place for the error.
            let unit: Option<Retained<AnyObject>> = unsafe {
                let unit: Allocated<AnyObject> = msg_send![bridge_class()?, alloc];
                msg_send![
                    unit,
                    initWithComponentDescription: swapped(description),
                    options: 0_u32,
                    error: error
                ]
            };
            let unit = unit?;
            // SAFETY: the system passes a live controller of our class.
            let controller = unsafe { &*this };
            let state = state(controller);
            state.view.set(Some(plugin.view()));
            state.unit.replace(Some(unit.clone()));
            connect(controller);
            Some(Retained::into_raw(unit) as usize)
        })
    });
    // SAFETY: the number is a pointer from `Retained::into_raw`.
    let unit = unit.and_then(|unit| unsafe { Retained::from_raw(unit as *mut AnyObject) });
    unit.map_or(ptr::null_mut(), Retained::autorelease_ptr)
}

/// Hosts on macOS keep the size that the view has now, although the system makes the plugin later.
unsafe extern "C-unwind" fn load_view(this: *mut AnyObject, _selector: Sel) {
    let plugin = PLUGINS.get().and_then(|plugins| plugins.0.first());
    let size = contain(None, || plugin.and_then(Registration::editor_size));
    let (width, height) = size.unwrap_or((640, 400));
    let frame = CGRect::new(
        CGPoint::new(0.0, 0.0),
        CGSize::new(f64::from(width), f64::from(height)),
    );
    // SAFETY: the system passes a live controller, and this is the usual constructor of a view.
    unsafe {
        let view: Allocated<View> = msg_send![<View as objc2::ClassType>::class(), alloc];
        let view: Retained<View> = msg_send![view, initWithFrame: frame];
        let _: () = msg_send![this, setView: &*view];
        let _: () = msg_send![this, setPreferredContentSize: frame.size];
    }
}

unsafe extern "C-unwind" fn view_did_load(this: *mut AnyObject, _selector: Sel) {
    // SAFETY: the system passes a live controller of our class.
    unsafe {
        let this = &*this;
        if let Some(parent) = parent_class() {
            let _: () = msg_send![super(this, parent), viewDidLoad];
        }
        contain((), || connect(this));
    }
}

unsafe extern "C-unwind" fn dealloc(this: *mut AnyObject, _selector: Sel) {
    // SAFETY: the system calls this once, last. The variable holds a pointer from `Box::into_raw`.
    unsafe {
        let state = ptr::replace(place(&*this), ptr::null_mut()).cast::<State>();
        if !state.is_null() {
            let state = state as usize;
            contain((), || on_main(|| drop(Box::from_raw(state as *mut State))));
        }
        if let Some(parent) = parent_class() {
            let _: () = msg_send![super(this, parent), dealloc];
        }
    }
}

/// The view of a phone fits every size, because it shrinks what does not fit.
#[cfg(target_os = "ios")]
unsafe extern "C-unwind" fn supported_views(
    _this: *mut AnyObject,
    _selector: Sel,
    offered: *mut AnyObject,
) -> *mut AnyObject {
    #[repr(C)]
    struct Range(usize, usize);
    // SAFETY: this is the layout of `NSRange`.
    unsafe impl Encode for Range {
        const ENCODING: Encoding =
            Encoding::Struct("_NSRange", &[usize::ENCODING, usize::ENCODING]);
    }
    let Some(set) = AnyClass::get(c"NSIndexSet") else {
        return ptr::null_mut();
    };
    // SAFETY: the system passes a list, and both methods have these types.
    unsafe {
        let count: usize = msg_send![offered, count];
        let all: Retained<AnyObject> = msg_send![set, indexSetWithIndexesInRange: Range(0, count)];
        Retained::autorelease_ptr(all)
    }
}

fn parent_class() -> Option<&'static AnyClass> {
    AnyClass::get(c"AUViewController")
}

fn bridge_class() -> Option<&'static AnyClass> {
    const NAME: &CStr = c"SyrupAudioUnit";
    if let Some(class) = AnyClass::get(NAME) {
        return Some(class);
    }
    #[allow(unused_mut)]
    let mut class = ClassBuilder::new(NAME, AnyClass::get(c"AUAudioUnitV2Bridge")?)?;
    #[cfg(target_os = "ios")]
    // SAFETY: the function has the type of the method it replaces.
    unsafe {
        class.add_method(
            sel!(supportedViewConfigurations:),
            supported_views as unsafe extern "C-unwind" fn(_, _, _) -> _,
        );
    }
    Some(class.register())
}

fn controller_class() -> Option<&'static AnyClass> {
    let mut class = ClassBuilder::new(CONTROLLER, parent_class()?)?;
    class.add_ivar::<*mut c_void>(STATE);
    if let Some(protocol) = AnyProtocol::get(c"AUAudioUnitFactory") {
        class.add_protocol(protocol);
    }
    // SAFETY: the functions have the types of the methods they implement.
    unsafe {
        class.add_method(
            sel!(createAudioUnitWithComponentDescription:error:),
            create_unit as unsafe extern "C-unwind" fn(_, _, _, _) -> _,
        );
        class.add_method(
            sel!(loadView),
            load_view as unsafe extern "C-unwind" fn(_, _),
        );
        class.add_method(
            sel!(viewDidLoad),
            view_did_load as unsafe extern "C-unwind" fn(_, _),
        );
        class.add_method(sel!(dealloc), dealloc as unsafe extern "C-unwind" fn(_, _));
    }
    Some(class.register())
}

/// Prepares the process of an app extension. The program that `cargo syrup` puts into the extension
/// calls this before it hands over to the system. Returns 0 if it worked.
pub fn start(plugins: &'static [Registration], factory: Factory) -> i32 {
    contain(1, || {
        IS_EXTENSION.store(true, Ordering::Relaxed);
        if PLUGINS.set(Plugins(plugins)).is_err() {
            return 1;
        }
        for plugin in plugins {
            let Some((description, name, version)) = plugin.component() else {
                continue;
            };
            let description = ComponentDescription {
                flags: SANDBOX_SAFE,
                ..swapped(description)
            };
            let name = CFString::from_str(&name);
            // SAFETY: the description and the name live during the call, and the factory forever.
            let component = unsafe { register_component(&description, &*name, version, factory) };
            if component.is_null() {
                eprintln!("SYRUP could not register {name}");
                return 1;
            }
        }
        i32::from(controller_class().is_none())
    })
}
