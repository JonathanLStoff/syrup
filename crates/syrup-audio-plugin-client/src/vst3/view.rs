use std::cell::RefCell;
use std::ffi::{CStr, c_void};
use std::rc::{Rc, Weak};

use syrup_audio_processors_headless::{EditorHost, ParamEdit, ParamStore};
use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{Class, ComPtr, ComRef, ComWrapper};

use crate::editor::{Session, window_from_pointer};
use crate::render::contain;

#[cfg(windows)]
const PLATFORM: FIDString = kPlatformTypeHWND;
#[cfg(target_os = "macos")]
const PLATFORM: FIDString = kPlatformTypeNSView;
#[cfg(target_os = "ios")]
const PLATFORM: FIDString = kPlatformTypeUIView;
#[cfg(not(any(windows, target_vendor = "apple")))]
const PLATFORM: FIDString = kPlatformTypeX11EmbedWindowID;

pub(super) type Handler = Rc<RefCell<Option<ComPtr<IComponentHandler>>>>;

/// Asks the host to stop and start the plugin if a parameter needs that.
pub(super) fn follow_restart(params: &ParamStore, handler: &Handler) {
    let handler = handler.borrow().clone();
    if let Some(handler) = handler.filter(|_| params.take_restart()) {
        // SAFETY: the handler is a live host object, and only the main thread calls this.
        unsafe { handler.restartComponent(RestartFlags_::kLatencyChanged as i32) };
    }
}

struct Host {
    params: ParamStore,
    handler: Handler,
    frame: RefCell<Option<ComPtr<IPlugFrame>>>,
    view: std::cell::Cell<*mut IPlugView>,
    session: Weak<Session>,
}

impl EditorHost for Host {
    fn params(&self) -> &ParamStore {
        &self.params
    }

    fn edit(&self, edit: ParamEdit) {
        if let ParamEdit::Change { index, value } = edit {
            self.params.set(index, value);
        }
        let Some(handler) = self.handler.borrow().clone() else {
            return;
        };
        // SAFETY: the handler is a live host object, and editors run on the main thread.
        unsafe {
            match edit {
                ParamEdit::Begin { index } => handler.beginEdit(self.params.host_id(index)),
                ParamEdit::Change { index, value } => handler.performEdit(
                    self.params.host_id(index),
                    self.params.spec(index).to_normalized(value),
                ),
                ParamEdit::End { index } => handler.endEdit(self.params.host_id(index)),
            }
        };
        follow_restart(&self.params, &self.handler);
    }

    fn state_changed(&self) {
        let handler = self.handler.borrow().clone();
        if let Some(handler) = handler.and_then(|handler| handler.cast::<IComponentHandler2>()) {
            // SAFETY: the handler is a live host object, and editors run on the main thread.
            unsafe { handler.setDirty(1) };
        }
    }

    fn request_size(&self, width: u32, height: u32) -> bool {
        let frame = self.frame.borrow().clone();
        let (Some(session), Some(frame)) = (self.session.upgrade(), frame) else {
            return false;
        };
        let size = session.to_host((width, height));
        let mut rect = rect(size);
        // SAFETY: the frame is a live host object, and the view exists while its editor is open.
        let accepted = unsafe { frame.resizeView(self.view.get(), &mut rect) } == kResultOk;
        if accepted {
            session.set_size(size);
        }
        accepted
    }

    fn show_menu(&self, index: Option<usize>, x: u32, y: u32) -> bool {
        let handler = self.handler.borrow().clone();
        let handler = handler.and_then(|handler| handler.cast::<IComponentHandler3>());
        let (Some(session), Some(handler)) = (self.session.upgrade(), handler) else {
            return false;
        };
        let (x, y) = session.to_host((x, y));
        let id = index.map(|index| self.params.host_id(index));
        let id = id.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
        // SAFETY: the handler is a live host object, the view exists while its editor is open, and
        // the caller owns the menu that the host returns.
        unsafe {
            ComPtr::from_raw(handler.createContextMenu(self.view.get(), id))
                .is_some_and(|menu| menu.popup(x as UCoord, y as UCoord) == kResultOk)
        }
    }
}

fn rect((width, height): (u32, u32)) -> ViewRect {
    ViewRect {
        left: 0,
        top: 0,
        right: width as int32,
        bottom: height as int32,
    }
}

fn size_of(rect: &ViewRect) -> (u32, u32) {
    let length = |from: int32, to: int32| u32::try_from(to.saturating_sub(from)).unwrap_or(0);
    (length(rect.left, rect.right), length(rect.top, rect.bottom))
}

const fn answer(value: bool) -> tresult {
    if value { kResultTrue } else { kResultFalse }
}

#[cfg(not(any(windows, target_vendor = "apple")))]
mod host_timer {
    use vst3::Steinberg::Linux::*;
    use vst3::Steinberg::*;
    use vst3::{Class, ComPtr, ComWrapper};

    const INTERVAL_MILLISECONDS: u64 = 16;

    struct Pump;

    impl Class for Pump {
        type Interfaces = (ITimerHandler,);
    }

    impl ITimerHandlerTrait for Pump {
        unsafe fn onTimer(&self) {
            syrup_events::pump();
        }
    }

    /// The host runs the only loop here, so messages arrive through a timer of the host.
    pub(super) struct HostTimer {
        run_loop: ComPtr<IRunLoop>,
        handler: ComPtr<ITimerHandler>,
    }

    impl HostTimer {
        pub(super) fn start(frame: &ComPtr<IPlugFrame>) -> Option<Self> {
            let run_loop = frame.cast::<IRunLoop>()?;
            let handler = ComWrapper::new(Pump).to_com_ptr::<ITimerHandler>()?;
            // SAFETY: both are live objects.
            let result = unsafe { run_loop.registerTimer(handler.as_ptr(), INTERVAL_MILLISECONDS) };
            (result == kResultOk).then_some(Self { run_loop, handler })
        }
    }

    impl Drop for HostTimer {
        fn drop(&mut self) {
            // SAFETY: both are live objects, and `start` registered this handler.
            unsafe { self.run_loop.unregisterTimer(self.handler.as_ptr()) };
        }
    }
}

/// The window of one plugin instance.
pub(super) struct View {
    session: Rc<Session>,
    host: Rc<Host>,
    #[cfg(not(any(windows, target_vendor = "apple")))]
    timer: RefCell<Option<host_timer::HostTimer>>,
}

impl Class for View {
    type Interfaces = (IPlugView, IPlugViewContentScaleSupport);
}

impl View {
    pub(super) fn create(
        session: Rc<Session>,
        params: ParamStore,
        handler: Handler,
    ) -> *mut IPlugView {
        let host = Rc::new(Host {
            params,
            handler,
            frame: RefCell::new(None),
            view: std::cell::Cell::new(std::ptr::null_mut()),
            session: Rc::downgrade(&session),
        });
        let view = ComWrapper::new(Self {
            session,
            host: Rc::clone(&host),
            #[cfg(not(any(windows, target_vendor = "apple")))]
            timer: RefCell::new(None),
        });
        let view = view
            .to_com_ptr::<IPlugView>()
            .map_or(std::ptr::null_mut(), ComPtr::into_raw);
        host.view.set(view);
        view
    }
}

impl Drop for View {
    fn drop(&mut self) {
        let session = Rc::clone(&self.session);
        contain((), || session.close());
    }
}

impl IPlugViewTrait for View {
    unsafe fn isPlatformTypeSupported(&self, kind: FIDString) -> tresult {
        if kind.is_null() {
            return kResultFalse;
        }
        // SAFETY: the host passes a valid string, and ours is a constant.
        answer(unsafe { CStr::from_ptr(kind) == CStr::from_ptr(PLATFORM) })
    }

    unsafe fn attached(&self, parent: *mut c_void, kind: FIDString) -> tresult {
        // SAFETY: the host passes a valid string.
        if unsafe { self.isPlatformTypeSupported(kind) } != kResultTrue {
            return kInvalidArgument;
        }
        let Some(parent) = window_from_pointer(parent) else {
            return kInvalidArgument;
        };
        contain(kInternalError, || {
            let session = Rc::clone(&self.session);
            let host: Rc<dyn EditorHost> = Rc::<Host>::clone(&self.host);
            match session.open(parent, host) {
                Ok(()) => {
                    #[cfg(not(any(windows, target_vendor = "apple")))]
                    {
                        let frame = self.host.frame.borrow().clone();
                        let timer = frame.as_ref().and_then(host_timer::HostTimer::start);
                        if timer.is_none() {
                            eprintln!("SYRUP cannot run the editor: the host has no run loop");
                            session.close();
                            return kResultFalse;
                        }
                        self.timer.replace(timer);
                    }
                    kResultOk
                }
                Err(error) => {
                    eprintln!("SYRUP could not open the editor: {error}");
                    kResultFalse
                }
            }
        })
    }

    unsafe fn removed(&self) -> tresult {
        #[cfg(not(any(windows, target_vendor = "apple")))]
        drop(self.timer.take());
        contain((), || self.session.close());
        kResultOk
    }

    unsafe fn onWheel(&self, _distance: f32) -> tresult {
        kResultFalse
    }

    unsafe fn onKeyDown(&self, _key: char16, _code: int16, _modifiers: int16) -> tresult {
        kResultFalse
    }

    unsafe fn onKeyUp(&self, _key: char16, _code: int16, _modifiers: int16) -> tresult {
        kResultFalse
    }

    unsafe fn getSize(&self, size: *mut ViewRect) -> tresult {
        if size.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: the host passes writable space for the size.
        unsafe { *size = rect(self.session.size()) };
        kResultOk
    }

    unsafe fn onSize(&self, size: *mut ViewRect) -> tresult {
        // SAFETY: the host passes null or a valid size.
        let Some(size) = (unsafe { size.as_ref() }) else {
            return kInvalidArgument;
        };
        contain((), || self.session.set_size(size_of(size)));
        kResultOk
    }

    unsafe fn onFocus(&self, _state: TBool) -> tresult {
        kResultOk
    }

    unsafe fn setFrame(&self, frame: *mut IPlugFrame) -> tresult {
        // SAFETY: the host passes null or a live frame.
        let frame = unsafe { ComRef::from_raw(frame) }.map(|frame| frame.to_com_ptr());
        let old = self.host.frame.replace(frame);
        drop(old);
        kResultOk
    }

    unsafe fn canResize(&self) -> tresult {
        answer(self.session.can_resize())
    }

    unsafe fn checkSizeConstraint(&self, size: *mut ViewRect) -> tresult {
        // SAFETY: the host passes null or a size that can be read and written.
        let Some(size) = (unsafe { size.as_mut() }) else {
            return kInvalidArgument;
        };
        let (width, height) = contain(self.session.size(), || {
            self.session.constrain(size_of(size))
        });
        size.right = size.left + width as int32;
        size.bottom = size.top + height as int32;
        kResultTrue
    }
}

impl IPlugViewContentScaleSupportTrait for View {
    unsafe fn setContentScaleFactor(&self, factor: f32) -> tresult {
        answer(contain(false, || self.session.set_scale(f64::from(factor))))
    }
}
