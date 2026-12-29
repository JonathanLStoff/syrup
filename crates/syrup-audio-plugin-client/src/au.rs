//! The Audio Unit plugin wrapper, for version 2 and for app extensions with version 3.

mod abi;
#[cfg(target_os = "macos")]
mod cocoa;
mod events;
mod extension;
mod factory;
mod instance;
mod properties;
mod render;
mod view;
mod workgroup;

pub use abi::ComponentDescription;
#[doc(hidden)]
pub use extension::start;
pub use factory::{Registration, components, create};

#[doc(hidden)]
#[macro_export]
macro_rules! export_au {
    ($($plugin:ty),+) => {
        #[doc(hidden)]
        mod syrup_au_entry {
            use super::*;

            static PLUGINS: &[$crate::au::Registration] =
                &[$($crate::au::Registration::of::<$plugin>()),+];

            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn syrup_au_factory(
                wanted: *const $crate::au::ComponentDescription,
            ) -> *mut ::core::ffi::c_void {
                // SAFETY: macOS passes a valid description, as Audio Units require.
                unsafe { $crate::au::create(PLUGINS, wanted) }
            }

            #[unsafe(no_mangle)]
            pub extern "C" fn syrup_au_extension() -> i32 {
                $crate::au::start(PLUGINS, syrup_au_factory)
            }

            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn syrup_au_components(
                target: *mut ::core::ffi::c_void,
                write: $crate::WriteText,
            ) {
                // SAFETY: `cargo syrup` passes a function that accepts its target.
                unsafe { $crate::au::components(PLUGINS, target, write) }
            }
        }
    };
}
