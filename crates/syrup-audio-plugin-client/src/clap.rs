//! The CLAP plugin wrapper.

mod events;
mod extensions;
mod factory;
mod gui;
mod instance;
mod presets;

pub use clap_sys::entry::clap_plugin_entry;
pub use clap_sys::version::CLAP_VERSION;
pub use factory::{Factory, Registration};

#[doc(hidden)]
#[macro_export]
macro_rules! export_clap {
    ($($plugin:ty),+) => {
        #[doc(hidden)]
        mod syrup_clap_entry {
            use super::*;

            static FACTORY: $crate::clap::Factory =
                $crate::clap::Factory::new(&[$($crate::clap::Registration::of::<$plugin>()),+]);

            unsafe extern "C" fn init(_path: *const ::core::ffi::c_char) -> bool {
                true
            }

            unsafe extern "C" fn deinit() {}

            unsafe extern "C" fn get_factory(
                id: *const ::core::ffi::c_char,
            ) -> *const ::core::ffi::c_void {
                // SAFETY: the host passes a valid string, as CLAP requires.
                unsafe { FACTORY.get(id) }
            }

            #[allow(non_upper_case_globals)]
            #[unsafe(no_mangle)]
            pub static clap_entry: $crate::clap::clap_plugin_entry = $crate::clap::clap_plugin_entry {
                clap_version: $crate::clap::CLAP_VERSION,
                init: Some(init),
                deinit: Some(deinit),
                get_factory: Some(get_factory),
            };
        }
    };
}
