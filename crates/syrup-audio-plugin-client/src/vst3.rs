//! The VST3 plugin wrapper.

#![allow(clippy::unnecessary_cast)]

mod component;
mod events;
mod factory;
mod view;

pub use factory::{Registration, factory, module_info};

#[doc(hidden)]
#[macro_export]
macro_rules! export_vst3 {
    ($($plugin:ty),+) => {
        #[doc(hidden)]
        mod syrup_vst3_entry {
            use super::*;

            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            pub extern "system" fn GetPluginFactory() -> *mut ::core::ffi::c_void {
                $crate::vst3::factory(&[$($crate::vst3::Registration::of::<$plugin>()),+])
            }

            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn syrup_vst3_module_info(
                target: *mut ::core::ffi::c_void,
                write: $crate::WriteText,
            ) {
                let plugins = &[$($crate::vst3::Registration::of::<$plugin>()),+];
                // SAFETY: `cargo syrup` passes a function that accepts its target.
                unsafe { $crate::vst3::module_info(plugins, target, write) }
            }

            #[cfg(windows)]
            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            pub extern "system" fn InitDll() -> bool {
                true
            }

            #[cfg(windows)]
            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            pub extern "system" fn ExitDll() -> bool {
                true
            }

            #[cfg(target_vendor = "apple")]
            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            pub extern "system" fn bundleEntry(_bundle: *mut ::core::ffi::c_void) -> bool {
                true
            }

            #[cfg(target_vendor = "apple")]
            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            pub extern "system" fn bundleExit() -> bool {
                true
            }

            #[cfg(all(unix, not(target_vendor = "apple")))]
            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            pub extern "system" fn ModuleEntry(_library: *mut ::core::ffi::c_void) -> bool {
                true
            }

            #[cfg(all(unix, not(target_vendor = "apple")))]
            #[allow(non_snake_case)]
            #[unsafe(no_mangle)]
            pub extern "system" fn ModuleExit() -> bool {
                true
            }
        }
    };
}
