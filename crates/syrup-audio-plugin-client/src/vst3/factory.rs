use std::ffi::{c_char, c_void};
use std::ptr;

use syrup_audio_basics::ChannelSet;
use syrup_audio_processors_headless::{Plugin, PluginDescriptor, PluginKind};
use syrup_core::json::json;
use vst3::Steinberg::Vst::{ComponentFlags_, SDKVersionString};
use vst3::Steinberg::*;
use vst3::{Class, ComPtr, ComWrapper};

use super::component::{Component, write_utf16};
use crate::render::contain;

/// One plugin type offered by a binary.
#[derive(Clone, Copy, Debug)]
pub struct Registration {
    descriptor: fn() -> PluginDescriptor,
    create: fn() -> Option<ComPtr<FUnknown>>,
}

impl Registration {
    pub const fn of<P: Plugin>() -> Self {
        Self {
            descriptor: P::descriptor,
            create: Component::<P>::create,
        }
    }
}

struct Factory {
    plugins: Vec<(PluginDescriptor, Registration)>,
}

impl Class for Factory {
    type Interfaces = (IPluginFactory3,);
}

/// Creates the object that VST3 hosts ask for plugins. The caller owns one reference.
pub fn factory(registrations: &[Registration]) -> *mut c_void {
    contain(ptr::null_mut(), || {
        let plugins = registrations
            .iter()
            .map(|registration| ((registration.descriptor)(), *registration))
            .collect();
        ComWrapper::new(Factory { plugins })
            .to_com_ptr::<IPluginFactory>()
            .map_or(ptr::null_mut(), |factory| factory.into_raw().cast())
    })
}

/// Writes the description of all plugins that hosts read from `moduleinfo.json`.
///
/// # Safety
///
/// `write` must accept `target` and any text.
pub unsafe fn module_info(
    registrations: &[Registration],
    target: *mut c_void,
    write: crate::WriteText,
) {
    let text = contain(String::new(), || {
        let plugins: Vec<_> = registrations
            .iter()
            .map(|registration| (registration.descriptor)())
            .collect();
        let classes: Vec<_> = plugins
            .iter()
            .map(|plugin| {
                json!({
                    "CID": format!("{:032X}", id_number(&plugin.id)),
                    "Category": CATEGORY,
                    "Name": plugin.name,
                    "Vendor": plugin.vendor,
                    "Version": plugin.version,
                    "SDKVersion": Factory::sdk_version(),
                    "Sub Categories": categories(plugin).split('|').collect::<Vec<_>>(),
                    "Class Flags": ComponentFlags_::kSimpleModeSupported as u32,
                    "Cardinality": PClassInfo_::ClassCardinality_::kManyInstances as i32,
                    "Snapshots": [],
                })
            })
            .collect();
        let maker = plugins.first();
        json!({
            "Name": maker.map(|plugin| &plugin.name),
            "Version": maker.map(|plugin| &plugin.version),
            "Factory Info": {
                "Vendor": maker.map(|plugin| &plugin.vendor),
                "URL": maker.map(|plugin| &plugin.url),
                "E-Mail": "",
                "Flags": {
                    "Unicode": true,
                    "Classes Discardable": false,
                    "Component Non Discardable": false,
                },
            },
            "Classes": classes,
        })
        .to_string()
    });
    // SAFETY: the caller promises that `write` accepts these.
    unsafe { write(target, text.as_ptr(), text.len()) };
}

/// The class id of a plugin, made from its permanent text id.
fn class_id(id: &str) -> TUID {
    let number = id_number(id);
    vst3::uid(
        (number >> 96) as u32,
        (number >> 64) as u32,
        (number >> 32) as u32,
        number as u32,
    )
}

fn id_number(id: &str) -> u128 {
    id.bytes().fold(
        0x6C62_272E_07BB_0142_62B8_2175_6295_C58D_u128,
        |hash, byte| {
            (hash ^ u128::from(byte)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013B)
        },
    )
}

fn write_bytes(target: &mut [c_char], text: &str) {
    let mut length = text.len().min(target.len() - 1);
    while !text.is_char_boundary(length) {
        length -= 1;
    }
    target.fill(0);
    for (target, byte) in target.iter_mut().zip(&text.as_bytes()[..length]) {
        *target = *byte as c_char;
    }
}

fn categories(descriptor: &PluginDescriptor) -> String {
    let kind = match descriptor.kind {
        PluginKind::Effect => "Fx",
        PluginKind::Instrument => "Instrument|Synth",
        PluginKind::NoteEffect => "Fx|Event",
        PluginKind::Analyzer => "Fx|Analyzer",
    };
    let mut outputs = descriptor.layouts().map(|layout| kind_of(layout.output));
    let first = outputs.next().unwrap_or_default();
    if first.is_empty() || outputs.any(|other| other != first) {
        kind.to_owned()
    } else {
        format!("{kind}|{first}")
    }
}

/// VST3's word for plugins that support only such layouts.
fn kind_of(channels: ChannelSet) -> &'static str {
    match channels {
        ChannelSet::Mono => "Mono",
        ChannelSet::Stereo => "Stereo",
        ChannelSet::Speakers(_) => "Surround",
        ChannelSet::Ambisonic(_) => "Ambisonics",
        _ => "",
    }
}

const CATEGORY: &str = "Audio Module Class";

impl Factory {
    fn get(&self, index: i32) -> Option<&PluginDescriptor> {
        let index = usize::try_from(index).ok()?;
        self.plugins.get(index).map(|(descriptor, _)| descriptor)
    }

    fn sdk_version() -> String {
        // SAFETY: the constant is a string that ends in a zero byte.
        unsafe { std::ffi::CStr::from_ptr(SDKVersionString) }
            .to_string_lossy()
            .into_owned()
    }
}

// SAFETY for every method below: the host passes pointers that are valid for the call.
#[allow(clippy::undocumented_unsafe_blocks)]
impl IPluginFactoryTrait for Factory {
    unsafe fn getFactoryInfo(&self, info: *mut PFactoryInfo) -> tresult {
        let Some(info) = (unsafe { info.as_mut() }) else {
            return kInvalidArgument;
        };
        let (vendor, url) = self.plugins.first().map_or(("", ""), |(descriptor, _)| {
            (&descriptor.vendor, &descriptor.url)
        });
        write_bytes(&mut info.vendor, vendor);
        write_bytes(&mut info.url, url);
        write_bytes(&mut info.email, "");
        info.flags = PFactoryInfo_::FactoryFlags_::kUnicode as i32;
        kResultOk
    }

    unsafe fn countClasses(&self) -> i32 {
        self.plugins.len() as i32
    }

    unsafe fn getClassInfo(&self, index: i32, info: *mut PClassInfo) -> tresult {
        let (Some(descriptor), Some(info)) = (self.get(index), unsafe { info.as_mut() }) else {
            return kInvalidArgument;
        };
        info.cid = class_id(&descriptor.id);
        info.cardinality = PClassInfo_::ClassCardinality_::kManyInstances as i32;
        write_bytes(&mut info.category, CATEGORY);
        write_bytes(&mut info.name, &descriptor.name);
        kResultOk
    }

    unsafe fn createInstance(
        &self,
        class: FIDString,
        interface: FIDString,
        object: *mut *mut c_void,
    ) -> tresult {
        if class.is_null() || interface.is_null() || object.is_null() {
            return kInvalidArgument;
        }
        unsafe { *object = ptr::null_mut() };
        let class = unsafe { class.cast::<TUID>().read_unaligned() };
        let found = self
            .plugins
            .iter()
            .find(|(descriptor, _)| class_id(&descriptor.id) == class);
        let Some((_, registration)) = found else {
            return kInvalidArgument;
        };
        let Some(instance) = contain(None, registration.create) else {
            return kResultFalse;
        };
        let unknown = instance.as_ptr();
        unsafe { ((*(*unknown).vtbl).queryInterface)(unknown, interface.cast(), object) }
    }
}

#[allow(clippy::undocumented_unsafe_blocks)]
impl IPluginFactory2Trait for Factory {
    unsafe fn getClassInfo2(&self, index: i32, info: *mut PClassInfo2) -> tresult {
        let (Some(descriptor), Some(info)) = (self.get(index), unsafe { info.as_mut() }) else {
            return kInvalidArgument;
        };
        info.cid = class_id(&descriptor.id);
        info.cardinality = PClassInfo_::ClassCardinality_::kManyInstances as i32;
        info.classFlags = ComponentFlags_::kSimpleModeSupported as u32;
        write_bytes(&mut info.category, CATEGORY);
        write_bytes(&mut info.name, &descriptor.name);
        write_bytes(&mut info.subCategories, &categories(descriptor));
        write_bytes(&mut info.vendor, &descriptor.vendor);
        write_bytes(&mut info.version, &descriptor.version);
        write_bytes(&mut info.sdkVersion, &Self::sdk_version());
        kResultOk
    }
}

#[allow(clippy::undocumented_unsafe_blocks)]
impl IPluginFactory3Trait for Factory {
    unsafe fn getClassInfoUnicode(&self, index: i32, info: *mut PClassInfoW) -> tresult {
        let (Some(descriptor), Some(info)) = (self.get(index), unsafe { info.as_mut() }) else {
            return kInvalidArgument;
        };
        info.cid = class_id(&descriptor.id);
        info.cardinality = PClassInfo_::ClassCardinality_::kManyInstances as i32;
        info.classFlags = ComponentFlags_::kSimpleModeSupported as u32;
        write_bytes(&mut info.category, CATEGORY);
        write_bytes(&mut info.subCategories, &categories(descriptor));
        write_utf16(&mut info.name, &descriptor.name);
        write_utf16(&mut info.vendor, &descriptor.vendor);
        write_utf16(&mut info.version, &descriptor.version);
        write_utf16(&mut info.sdkVersion, &Self::sdk_version());
        kResultOk
    }

    unsafe fn setHostContext(&self, _context: *mut FUnknown) -> tresult {
        kResultOk
    }
}
