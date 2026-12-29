//! The AAX plugin wrapper, built against the AAX SDK in `SYRUP_AAX_SDK_PATH`.

mod effect;
mod instance;
mod offline;
mod pages;
mod stems;

pub use effect::Registration;
#[doc(hidden)]
pub use effect::Write;
#[doc(hidden)]
pub use pages::page_tables;

#[cfg(syrup_aax_sdk)]
#[doc(hidden)]
pub mod entry;

#[cfg(syrup_aax_sdk)]
#[doc(hidden)]
#[macro_export]
macro_rules! export_aax {
    ($($plugin:ty),+) => {
        #[doc(hidden)]
        mod syrup_aax_entry {
            use super::*;
            use ::core::ffi::c_void;

            const EFFECTS: &[$crate::aax::Registration] =
                &[$($crate::aax::Registration::of::<$plugin>()),+];

            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn syrup_aax_page_tables(
                target: *mut c_void,
                write: $crate::aax::Write,
            ) {
                // SAFETY: `cargo syrup` passes a function that accepts its target.
                unsafe { $crate::aax::page_tables(EFFECTS, target, write) }
            }

            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            pub unsafe extern "system" fn ACFRegisterPlugin(
                host: *mut c_void,
                definition: *mut *mut c_void,
            ) -> i32 {
                // SAFETY: the host passes what ACF requires.
                unsafe { $crate::aax::entry::register_plugin(EFFECTS, host, definition) }
            }

            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            pub unsafe extern "system" fn ACFRegisterComponent(
                host: *mut c_void,
                index: u32,
                definition: *mut *mut c_void,
            ) -> i32 {
                // SAFETY: the host passes what ACF requires.
                unsafe { $crate::aax::entry::register_component(host, index, definition) }
            }

            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            pub unsafe extern "system" fn ACFGetClassFactory(
                host: *mut c_void,
                id: *const c_void,
                kind: *const c_void,
                factory: *mut *mut c_void,
            ) -> i32 {
                // SAFETY: the host passes what ACF requires.
                unsafe { $crate::aax::entry::get_class_factory(host, id, kind, factory) }
            }

            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            pub unsafe extern "system" fn ACFCanUnloadNow(host: *mut c_void) -> i32 {
                // SAFETY: the host passes what ACF requires.
                unsafe { $crate::aax::entry::can_unload_now(host) }
            }

            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            pub unsafe extern "system" fn ACFStartup(host: *mut c_void) -> i32 {
                // SAFETY: the host passes what ACF requires.
                unsafe { $crate::aax::entry::startup(host) }
            }

            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            pub unsafe extern "system" fn ACFShutdown(host: *mut c_void) -> i32 {
                // SAFETY: the host passes what ACF requires.
                unsafe { $crate::aax::entry::shutdown(host) }
            }

            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            pub unsafe extern "system" fn ACFGetSDKVersion(version: *mut u64) -> i32 {
                // SAFETY: the host passes what ACF requires.
                unsafe { $crate::aax::entry::get_sdk_version(version) }
            }
        }
    };
}

#[cfg(not(syrup_aax_sdk))]
#[doc(hidden)]
#[macro_export]
macro_rules! export_aax {
    ($($plugin:ty),+) => {
        ::core::compile_error!(
            "AAX needs the AAX SDK. Download it from Avid and set SYRUP_AAX_SDK_PATH to its folder"
        );
    };
}
