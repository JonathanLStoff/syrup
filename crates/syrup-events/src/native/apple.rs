use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr;

use objc2_core_foundation::{
    CFAbsoluteTimeGetCurrent, CFRetained, CFRunLoop, CFRunLoopTimer, kCFRunLoopCommonModes,
};

const POLL_SECONDS: f64 = 0.015;

thread_local! {
    static TIMER: RefCell<Option<CFRetained<CFRunLoopTimer>>> = const { RefCell::new(None) };
}

unsafe extern "C-unwind" fn fire(_timer: *mut CFRunLoopTimer, _info: *mut c_void) {
    crate::manager::contain(crate::pump);
}

pub(crate) fn start() -> bool {
    // SAFETY: the callback matches the expected signature and uses no context.
    let timer = unsafe {
        CFRunLoopTimer::new(
            None,
            CFAbsoluteTimeGetCurrent(),
            POLL_SECONDS,
            0,
            0,
            Some(fire),
            ptr::null_mut(),
        )
    };
    let (Some(timer), Some(current)) = (timer, CFRunLoop::current()) else {
        return false;
    };
    // SAFETY: the mode is a constant that lives as long as the process.
    current.add_timer(Some(&timer), unsafe { kCFRunLoopCommonModes });
    TIMER.set(Some(timer));
    true
}

pub(crate) fn stop() {
    if let Some(timer) = TIMER.take() {
        timer.invalidate();
    }
}

pub(crate) fn wake() {}

pub(crate) fn run() {
    CFRunLoop::run();
}

pub(crate) fn quit() {
    if let Some(current) = CFRunLoop::current() {
        current.stop();
    }
}
