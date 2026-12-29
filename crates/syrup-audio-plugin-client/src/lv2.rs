//! The LV2 plugin wrapper.

mod abi;
mod describe;
mod events;
mod instance;
mod ports;
mod ui;

use std::ffi::CString;
use std::ptr;
use std::sync::OnceLock;

use syrup_audio_processors_headless::{Plugin, PluginDescriptor};

pub use abi::{Descriptor, UiDescriptor};
pub use describe::write_file;

/// One plugin type offered by a binary.
#[derive(Clone, Copy, Debug)]
pub struct Registration {
    descriptor: fn() -> PluginDescriptor,
    plugin: fn() -> Descriptor,
    ui: fn() -> UiDescriptor,
    manifest: fn() -> Option<String>,
    details: fn() -> Option<String>,
}

impl Registration {
    pub const fn of<P: Plugin>() -> Self {
        Self {
            descriptor: P::descriptor,
            plugin: || Descriptor {
                uri: ptr::null(),
                instantiate: instance::instantiate::<P>,
                connect_port: instance::connect_port::<P>,
                activate: instance::activate::<P>,
                run: instance::run::<P>,
                deactivate: instance::deactivate::<P>,
                cleanup: instance::cleanup::<P>,
                extension_data: instance::extension_data::<P>,
            },
            ui: || UiDescriptor {
                uri: ptr::null(),
                instantiate: ui::instantiate::<P>,
                cleanup: ui::cleanup,
                port_event: ui::port_event,
                extension_data: ui::extension_data,
            },
            manifest: describe::manifest::<P>,
            details: describe::details::<P>,
        }
    }
}

struct Listed {
    plugins: Vec<Descriptor>,
    interfaces: Vec<UiDescriptor>,
    _names: Vec<CString>,
}

// SAFETY: the raw pointers lead into strings owned by the same value, which never change.
unsafe impl Send for Listed {}
// SAFETY: as above, nothing is mutated through a shared reference.
unsafe impl Sync for Listed {}

/// The list of plugins a binary offers to LV2 hosts.
pub struct Factory {
    registrations: &'static [Registration],
    listed: OnceLock<Listed>,
}

impl std::fmt::Debug for Factory {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Factory")
            .field("plugins", &self.registrations.len())
            .finish_non_exhaustive()
    }
}

impl Factory {
    pub const fn new(registrations: &'static [Registration]) -> Self {
        Self {
            registrations,
            listed: OnceLock::new(),
        }
    }

    fn listed(&'static self) -> &'static Listed {
        self.listed.get_or_init(|| {
            let mut listed = Listed {
                plugins: Vec::new(),
                interfaces: Vec::new(),
                _names: Vec::new(),
            };
            let mut keep = |name: String| {
                let name = CString::new(name).unwrap_or_default();
                let pointer = name.as_ptr();
                listed._names.push(name);
                pointer
            };
            for registration in self.registrations {
                let descriptor = (registration.descriptor)();
                for layout in descriptor.layouts() {
                    listed.plugins.push(Descriptor {
                        uri: keep(describe::plugin_uri(&descriptor, layout)),
                        ..(registration.plugin)()
                    });
                }
                listed.interfaces.push(UiDescriptor {
                    uri: keep(describe::ui_uri(&descriptor)),
                    ..(registration.ui)()
                });
            }
            listed
        })
    }

    pub fn plugin(&'static self, index: u32) -> *const Descriptor {
        let plugin = self.listed().plugins.get(index as usize);
        plugin.map_or(ptr::null(), ptr::from_ref)
    }

    pub fn interface(&'static self, index: u32) -> *const UiDescriptor {
        let interface = self.listed().interfaces.get(index as usize);
        interface.map_or(ptr::null(), ptr::from_ref)
    }
}

#[doc(hidden)]
#[macro_export]
macro_rules! export_lv2 {
    ($($plugin:ty),+) => {
        #[doc(hidden)]
        mod syrup_lv2_entry {
            use super::*;

            static PLUGINS: &[$crate::lv2::Registration] =
                &[$($crate::lv2::Registration::of::<$plugin>()),+];
            static FACTORY: $crate::lv2::Factory = $crate::lv2::Factory::new(PLUGINS);

            #[unsafe(no_mangle)]
            pub extern "C" fn lv2_descriptor(index: u32) -> *const $crate::lv2::Descriptor {
                FACTORY.plugin(index)
            }

            #[unsafe(no_mangle)]
            pub extern "C" fn lv2ui_descriptor(index: u32) -> *const $crate::lv2::UiDescriptor {
                FACTORY.interface(index)
            }

            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn syrup_lv2_manifest(
                target: *mut ::core::ffi::c_void,
                write: $crate::WriteText,
            ) {
                // SAFETY: `cargo syrup` passes a function that accepts its target.
                unsafe { $crate::lv2::write_file(PLUGINS, true, target, write) }
            }

            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn syrup_lv2_details(
                target: *mut ::core::ffi::c_void,
                write: $crate::WriteText,
            ) {
                // SAFETY: `cargo syrup` passes a function that accepts its target.
                unsafe { $crate::lv2::write_file(PLUGINS, false, target, write) }
            }
        }
    };
}
