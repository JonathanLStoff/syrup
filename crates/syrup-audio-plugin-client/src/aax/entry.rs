use std::ffi::c_void;

use super::Registration;

mod bridge {
    use super::c_void;

    unsafe extern "C" {
        pub fn syrup_aax_register_plugin(
            effects: *const c_void,
            count: usize,
            host: *mut c_void,
            definition: *mut *mut c_void,
        ) -> i32;
        pub fn syrup_aax_register_component(
            host: *mut c_void,
            index: u32,
            definition: *mut *mut c_void,
        ) -> i32;
        pub fn syrup_aax_get_class_factory(
            host: *mut c_void,
            id: *const c_void,
            kind: *const c_void,
            factory: *mut *mut c_void,
        ) -> i32;
        pub fn syrup_aax_can_unload_now(host: *mut c_void) -> i32;
        pub fn syrup_aax_startup(host: *mut c_void) -> i32;
        pub fn syrup_aax_shutdown(host: *mut c_void) -> i32;
        pub fn syrup_aax_get_sdk_version(version: *mut u64) -> i32;
    }
}

/// # Safety
///
/// Only an AAX host may call this, with the arguments of `ACFRegisterPlugin`.
pub unsafe fn register_plugin(
    effects: &'static [Registration],
    host: *mut c_void,
    definition: *mut *mut c_void,
) -> i32 {
    // SAFETY: the effects live as long as the binary, and the caller promises the rest.
    unsafe {
        bridge::syrup_aax_register_plugin(effects.as_ptr().cast(), effects.len(), host, definition)
    }
}

/// # Safety
///
/// Only an AAX host may call this, with the arguments of `ACFRegisterComponent`.
pub unsafe fn register_component(
    host: *mut c_void,
    index: u32,
    definition: *mut *mut c_void,
) -> i32 {
    // SAFETY: the caller promises valid arguments.
    unsafe { bridge::syrup_aax_register_component(host, index, definition) }
}

/// # Safety
///
/// Only an AAX host may call this, with the arguments of `ACFGetClassFactory`.
pub unsafe fn get_class_factory(
    host: *mut c_void,
    id: *const c_void,
    kind: *const c_void,
    factory: *mut *mut c_void,
) -> i32 {
    // SAFETY: the caller promises valid arguments.
    unsafe { bridge::syrup_aax_get_class_factory(host, id, kind, factory) }
}

/// # Safety
///
/// Only an AAX host may call this, with the argument of `ACFCanUnloadNow`.
pub unsafe fn can_unload_now(host: *mut c_void) -> i32 {
    // SAFETY: the caller promises a valid argument.
    unsafe { bridge::syrup_aax_can_unload_now(host) }
}

/// # Safety
///
/// Only an AAX host may call this, with the argument of `ACFStartup`.
pub unsafe fn startup(host: *mut c_void) -> i32 {
    // SAFETY: the caller promises a valid argument.
    unsafe { bridge::syrup_aax_startup(host) }
}

/// # Safety
///
/// Only an AAX host may call this, with the argument of `ACFShutdown`.
pub unsafe fn shutdown(host: *mut c_void) -> i32 {
    // SAFETY: the caller promises a valid argument.
    unsafe { bridge::syrup_aax_shutdown(host) }
}

/// # Safety
///
/// Only an AAX host may call this, with the argument of `ACFGetSDKVersion`.
pub unsafe fn get_sdk_version(version: *mut u64) -> i32 {
    // SAFETY: the caller promises a valid argument.
    unsafe { bridge::syrup_aax_get_sdk_version(version) }
}
