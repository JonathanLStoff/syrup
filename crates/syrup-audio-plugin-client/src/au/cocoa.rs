use std::ffi::{CStr, c_void};
use std::path::Path;
use std::ptr;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, AnyProtocol, ClassBuilder, Sel};
use objc2::{ClassType, sel};
use objc2_app_kit::NSView;
use objc2_core_foundation::{CFRetained, CFString, CFURL, CGSize};
use syrup_audio_processors_headless::Plugin;

use super::abi::*;
use super::view::view_of;
use crate::apple::class_name;
use crate::render::contain;

unsafe extern "C-unwind" fn interface_version(_this: *mut AnyObject, _selector: Sel) -> u32 {
    0
}

unsafe extern "C-unwind" fn view_for<P: Plugin>(
    _this: *mut AnyObject,
    _selector: Sel,
    unit: AudioUnit,
    _size: CGSize,
) -> *mut NSView {
    contain(ptr::null_mut(), || {
        // SAFETY: the host passes a live unit.
        unsafe { view_of::<P>(unit) }.map_or(ptr::null_mut(), Retained::autorelease_ptr)
    })
}

fn factory_class<P: Plugin>() -> Option<&'static AnyClass> {
    let name = class_name("ViewFactory", &P::descriptor().id);
    if let Some(class) = AnyClass::get(&name) {
        return Some(class);
    }
    let mut class = ClassBuilder::new(&name, objc2::runtime::NSObject::class())?;
    if let Some(protocol) = AnyProtocol::get(c"AUCocoaUIBase") {
        class.add_protocol(protocol);
    }
    // SAFETY: both functions have the types that `AUCocoaUIBase` gives these methods.
    unsafe {
        class.add_method(
            sel!(interfaceVersion),
            interface_version as unsafe extern "C-unwind" fn(_, _) -> _,
        );
        class.add_method(
            sel!(uiViewForAudioUnit:withSize:),
            view_for::<P> as unsafe extern "C-unwind" fn(_, _, _, _) -> _,
        );
    }
    Some(class.register())
}

#[repr(C)]
struct LibraryInfo {
    file: *const std::ffi::c_char,
    base: *mut c_void,
    symbol: *const std::ffi::c_char,
    address: *mut c_void,
}

unsafe extern "C" {
    fn dladdr(address: *const c_void, info: *mut LibraryInfo) -> i32;
}

/// The bundle that this code was loaded from.
fn bundle() -> Option<CFRetained<CFURL>> {
    let mut info = LibraryInfo {
        file: ptr::null(),
        base: ptr::null_mut(),
        symbol: ptr::null(),
        address: ptr::null_mut(),
    };
    // SAFETY: the address is in this library, and a name that is found lives as long as it.
    let file = unsafe {
        if dladdr(bundle as *const c_void, &mut info) == 0 || info.file.is_null() {
            return None;
        }
        CStr::from_ptr(info.file)
    };
    let bundle = Path::new(file.to_str().ok()?).ancestors().nth(3)?;
    CFURL::from_directory_path(bundle)
}

pub(super) fn info<P: Plugin>() -> Option<ViewInfo> {
    let class = factory_class::<P>()?;
    let name = CFString::from_str(class.name().to_str().ok()?);
    Some(ViewInfo {
        bundle: CFRetained::into_raw(bundle()?).as_ptr().cast(),
        class: CFRetained::into_raw(name).as_ptr(),
    })
}
