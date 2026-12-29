use std::ffi::c_void;
use std::fmt::Write;
use std::ptr;

use objc2::rc::Retained;
#[cfg(target_os = "macos")]
use objc2_app_kit::NSView as View;
#[cfg(target_os = "ios")]
use objc2_ui_kit::UIView as View;
use syrup_audio_processors_headless::host_presets::au_component_type;
use syrup_audio_processors_headless::{AuIds, ParamStore, Plugin, PluginDescriptor, PluginKind};

use super::abi::{AudioUnit, ComponentDescription, code};
use super::extension::{MakeView, requested};
use super::instance;
use super::view::view_of;
use crate::WriteText;
use crate::editor::Session;

/// One plugin type offered by a binary.
#[derive(Clone, Copy, Debug)]
pub struct Registration {
    descriptor: fn() -> PluginDescriptor,
    ids: Option<AuIds>,
    create: fn(ComponentDescription) -> *mut c_void,
    view: MakeView,
    editor_size: fn() -> Option<(u32, u32)>,
}

fn editor_size<P: Plugin>() -> Option<(u32, u32)> {
    let params = ParamStore::new(P::params()).ok()?;
    let session = Session::new(&mut P::new(&params))?;
    Some(session.size())
}

fn view<P: Plugin>(unit: AudioUnit) -> Option<Retained<View>> {
    // SAFETY: only the extension calls this, with the live unit of its bridge.
    unsafe { view_of::<P>(unit) }
}

impl Registration {
    pub const fn of<P: Plugin>() -> Self {
        Self {
            descriptor: P::descriptor,
            ids: P::AU,
            create: instance::create::<P>,
            view: view::<P>,
            editor_size: editor_size::<P>,
        }
    }

    pub(super) fn view(&self) -> MakeView {
        self.view
    }

    /// The first size of the editor, from a plugin made only for this.
    pub(super) fn editor_size(&self) -> Option<(u32, u32)> {
        (self.editor_size)()
    }

    /// The description, name and version of the plugin, if it has [`Plugin::AU`].
    pub(super) fn component(&self) -> Option<(ComponentDescription, String, u32)> {
        let descriptor = (self.descriptor)();
        let name = format!("{}: {}", descriptor.vendor, descriptor.name);
        Some((self.description()?, name, version(&descriptor.version)))
    }

    pub(super) fn is(&self, wanted: &ComponentDescription) -> bool {
        self.description().is_some_and(|description| {
            (
                description.kind,
                description.subtype,
                description.manufacturer,
            ) == (wanted.kind, wanted.subtype, wanted.manufacturer)
        })
    }

    fn description(&self) -> Option<ComponentDescription> {
        let ids = self.ids?;
        let descriptor = (self.descriptor)();
        Some(ComponentDescription {
            kind: code(au_component_type(&descriptor)),
            subtype: code(&ids.subtype),
            manufacturer: code(&ids.manufacturer),
            flags: 0,
            flags_mask: 0,
        })
    }
}

/// Creates the plugin that macOS asks for, or returns null.
///
/// # Safety
///
/// `wanted` must be null or point to a valid description.
pub unsafe fn create(plugins: &[Registration], wanted: *const ComponentDescription) -> *mut c_void {
    // SAFETY: the caller promises a valid description.
    let Some(wanted) = (unsafe { wanted.as_ref() }) else {
        return ptr::null_mut();
    };
    let wanted = requested(*wanted);
    let found = plugins.iter().find(|plugin| plugin.is(&wanted));
    found.map_or(ptr::null_mut(), |plugin| {
        plugin.description().map_or(ptr::null_mut(), plugin.create)
    })
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A version such as 1.2.3 as macOS compares it.
fn version(text: &str) -> u32 {
    let mut parts = text
        .split(['.', '-', '+'])
        .map(|part| part.parse().unwrap_or(0));
    let mut next = |most: u32| parts.next().unwrap_or(0).min(most);
    (next(0x7FFF) << 16 | next(0xFF) << 8 | next(0xFF)).max(1)
}

/// Writes the entries of `AudioComponents` for the `Info.plist` of the bundle. It writes nothing
/// if no plugin has [`Plugin::AU`].
///
/// # Safety
///
/// `write` must accept `target` and any text.
pub unsafe fn components(plugins: &[Registration], target: *mut c_void, write: WriteText) {
    let mut text = String::new();
    for plugin in plugins {
        let (Some(ids), descriptor) = (plugin.ids, (plugin.descriptor)()) else {
            continue;
        };
        let name = format!("{}: {}", descriptor.vendor, descriptor.name);
        let about = if descriptor.description.is_empty() {
            &descriptor.name
        } else {
            &descriptor.description
        };
        let _ = write!(text, "    <dict>\n      <key>version</key>\n");
        let _ = writeln!(
            text,
            "      <integer>{}</integer>",
            version(&descriptor.version)
        );
        for (key, value) in [
            ("name", name.as_str()),
            ("description", about),
            ("factoryFunction", "syrup_au_factory"),
            (
                "type",
                &String::from_utf8_lossy(au_component_type(&descriptor)),
            ),
            ("subtype", &String::from_utf8_lossy(&ids.subtype)),
            ("manufacturer", &String::from_utf8_lossy(&ids.manufacturer)),
        ] {
            let _ = writeln!(
                text,
                "      <key>{key}</key>\n      <string>{}</string>",
                xml(value)
            );
        }
        let tag = match descriptor.kind {
            PluginKind::Instrument => "Synthesizer",
            _ => "Effects",
        };
        let _ = write!(
            text,
            "      <key>tags</key>\n      <array>\n        <string>{tag}</string>\n      </array>\n"
        );
        text.push_str("    </dict>\n");
    }
    // SAFETY: the caller promises that `write` accepts this.
    unsafe { write(target, text.as_ptr(), text.len()) };
}
