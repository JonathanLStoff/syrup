use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleHandleExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WAKE: u32 = WM_APP + 1;
const POLL_MILLISECONDS: u32 = 15;

static WINDOW: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(ptr::null_mut());

/// The class name includes an address, because several plugins built with SYRUP can share one
/// process and each needs its own class.
fn class_name() -> Vec<u16> {
    let name = format!("SyrupMessages{:p}", &raw const WINDOW);
    name.encode_utf16().chain([0]).collect()
}

fn this_module() -> HINSTANCE {
    let mut module = ptr::null_mut();
    let flags =
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    // SAFETY: the address lies inside this module, and `module` is writable.
    unsafe { GetModuleHandleExW(flags, (&raw const WINDOW).cast(), &mut module) };
    module
}

unsafe extern "system" fn receive(
    window: HWND,
    message: u32,
    first: WPARAM,
    second: LPARAM,
) -> LRESULT {
    if message == WAKE || message == WM_TIMER {
        crate::manager::contain(crate::pump);
        return 0;
    }
    // SAFETY: these are the arguments the system passed in.
    unsafe { DefWindowProcW(window, message, first, second) }
}

pub(crate) fn start() -> bool {
    let name = class_name();
    // SAFETY: every field is plain data for which zero is valid.
    let mut class: WNDCLASSW = unsafe { std::mem::zeroed() };
    class.lpfnWndProc = Some(receive);
    class.hInstance = this_module();
    class.lpszClassName = name.as_ptr();
    // SAFETY: the class and name are valid for each call, and `stop` undoes both.
    unsafe {
        if RegisterClassW(&class) == 0 {
            return false;
        }
        let window = CreateWindowExW(
            0,
            name.as_ptr(),
            ptr::null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            ptr::null_mut(),
            class.hInstance,
            ptr::null(),
        );
        if window.is_null() || SetTimer(window, 1, POLL_MILLISECONDS, None) == 0 {
            if !window.is_null() {
                DestroyWindow(window);
            }
            UnregisterClassW(name.as_ptr(), class.hInstance);
            return false;
        }
        WINDOW.store(window, Ordering::Release);
    }
    true
}

pub(crate) fn stop() {
    let window = WINDOW.swap(ptr::null_mut(), Ordering::AcqRel);
    // SAFETY: `start` created both on this thread.
    unsafe {
        DestroyWindow(window);
        UnregisterClassW(class_name().as_ptr(), this_module());
    }
}

pub(crate) fn wake() {
    let window = WINDOW.load(Ordering::Acquire);
    if !window.is_null() {
        // SAFETY: posting to a window from any thread is allowed, even one just destroyed.
        unsafe { PostMessageW(window, WAKE, 0, 0) };
    }
}

pub(crate) fn run() {
    // SAFETY: `message` is writable and only used after the system fills it.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

pub(crate) fn quit() {
    // SAFETY: this has no requirements.
    unsafe { PostQuitMessage(0) };
}
