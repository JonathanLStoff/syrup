use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr;
use std::sync::OnceLock;

use clap_sys::factory::plugin_factory::{CLAP_PLUGIN_FACTORY_ID, clap_plugin_factory};
use clap_sys::factory::preset_discovery::{
    CLAP_PRESET_DISCOVERY_FACTORY_ID, CLAP_PRESET_DISCOVERY_FACTORY_ID_COMPAT,
};
use clap_sys::host::clap_host;
use clap_sys::plugin::{clap_plugin, clap_plugin_descriptor};
use clap_sys::version::{CLAP_VERSION, clap_version_is_compatible};
use syrup_audio_basics::ChannelSet;
use syrup_audio_processors_headless::{Plugin, PluginDescriptor, PluginKind, PresetManager};

use super::{instance, presets};

type Create = unsafe fn(*const clap_host, *const clap_plugin_descriptor) -> *const clap_plugin;

/// One plugin type offered by a binary.
#[derive(Clone, Copy, Debug)]
pub struct Registration {
    descriptor: fn() -> PluginDescriptor,
    create: Create,
    presets: fn() -> Option<PresetManager>,
}

impl Registration {
    pub const fn of<P: Plugin>() -> Self {
        Self {
            descriptor: P::descriptor,
            create: instance::create::<P>,
            presets: presets::presets_of::<P>,
        }
    }
}

struct Described {
    raw: clap_plugin_descriptor,
    id: CString,
    create: Create,
    _strings: Vec<CString>,
    _features: Vec<*const c_char>,
}

// SAFETY: the raw pointers lead into strings and lists owned by the same value, whose heap
// memory is never changed after construction.
unsafe impl Send for Described {}
// SAFETY: as above, nothing is mutated through a shared reference.
unsafe impl Sync for Described {}

pub(super) fn text(value: &str) -> CString {
    CString::new(value.replace('\0', "")).unwrap_or_default()
}

impl Described {
    fn new(registration: Registration) -> Self {
        let descriptor = (registration.descriptor)();
        let id = text(&descriptor.id);
        let mut strings = Vec::new();
        let mut keep = |value: &str| {
            let owned = text(value);
            let pointer = owned.as_ptr();
            strings.push(owned);
            pointer
        };
        let mut features = vec![match descriptor.kind {
            PluginKind::Effect => keep("audio-effect"),
            PluginKind::Instrument => keep("instrument"),
            PluginKind::NoteEffect => keep("note-effect"),
            PluginKind::Analyzer => keep("analyzer"),
        }];
        let mut layouts: Vec<&str> = Vec::new();
        for layout in descriptor.layouts() {
            let feature = match layout.output {
                ChannelSet::Mono => "mono",
                ChannelSet::Stereo => "stereo",
                ChannelSet::Speakers(_) => "surround",
                ChannelSet::Ambisonic(_) => "ambisonic",
                _ => continue,
            };
            if !layouts.contains(&feature) {
                layouts.push(feature);
                features.push(keep(feature));
            }
        }
        features.push(ptr::null());
        let raw = clap_plugin_descriptor {
            clap_version: CLAP_VERSION,
            id: id.as_ptr(),
            name: keep(&descriptor.name),
            vendor: keep(&descriptor.vendor),
            url: keep(&descriptor.url),
            manual_url: keep(""),
            support_url: keep(""),
            version: keep(&descriptor.version),
            description: keep(&descriptor.description),
            features: features.as_ptr(),
        };
        Self {
            raw,
            id,
            create: registration.create,
            _strings: strings,
            _features: features,
        }
    }
}

#[repr(C)]
struct Loaded {
    raw: clap_plugin_factory,
    plugins: Vec<Described>,
}

/// The list of plugins a binary offers to CLAP hosts.
pub struct Factory {
    registrations: &'static [Registration],
    loaded: OnceLock<Loaded>,
    presets: OnceLock<presets::Factory>,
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
            loaded: OnceLock::new(),
            presets: OnceLock::new(),
        }
    }

    /// Answers a host's request for a factory.
    ///
    /// # Safety
    ///
    /// `id` must be null or point to a string that ends in a zero byte.
    pub unsafe fn get(&'static self, id: *const c_char) -> *const c_void {
        if id.is_null() {
            return ptr::null();
        }
        // SAFETY: the pointer is not null and the caller promises it is a string.
        let id = unsafe { CStr::from_ptr(id) };
        if id == CLAP_PRESET_DISCOVERY_FACTORY_ID || id == CLAP_PRESET_DISCOVERY_FACTORY_ID_COMPAT {
            return self.presets();
        }
        if id != CLAP_PLUGIN_FACTORY_ID {
            return ptr::null();
        }
        let loaded = self.loaded.get_or_init(|| Loaded {
            raw: clap_plugin_factory {
                get_plugin_count: Some(count),
                get_plugin_descriptor: Some(descriptor),
                create_plugin: Some(create),
            },
            plugins: self
                .registrations
                .iter()
                .copied()
                .map(Described::new)
                .collect(),
        });
        ptr::from_ref(loaded).cast()
    }

    fn presets(&'static self) -> *const c_void {
        let factory = self.presets.get_or_init(|| {
            let with_presets = self
                .registrations
                .iter()
                .filter(|one| (one.presets)().is_some());
            let describe = |one: &Registration| {
                let PluginDescriptor {
                    id, name, vendor, ..
                } = (one.descriptor)();
                presets::Described::new(&text(&id), &name, &vendor, one.presets)
            };
            presets::Factory::new(with_presets.map(describe).collect())
        });
        ptr::from_ref(factory).cast()
    }
}

unsafe fn loaded<'a>(factory: *const clap_plugin_factory) -> &'a Loaded {
    // SAFETY: the host passes back the pointer from `Factory::get`, whose first field is `raw`
    // and which lives as long as the binary.
    unsafe { &*factory.cast::<Loaded>() }
}

unsafe extern "C" fn count(factory: *const clap_plugin_factory) -> u32 {
    // SAFETY: called by the host with our factory.
    unsafe { loaded(factory) }.plugins.len() as u32
}

unsafe extern "C" fn descriptor(
    factory: *const clap_plugin_factory,
    index: u32,
) -> *const clap_plugin_descriptor {
    // SAFETY: called by the host with our factory.
    let plugins = &unsafe { loaded(factory) }.plugins;
    plugins
        .get(index as usize)
        .map_or(ptr::null(), |plugin| &raw const plugin.raw)
}

unsafe extern "C" fn create(
    factory: *const clap_plugin_factory,
    host: *const clap_host,
    id: *const c_char,
) -> *const clap_plugin {
    if host.is_null() || id.is_null() {
        return ptr::null();
    }
    // SAFETY: the host pointer is valid while the plugin exists, and `id` is a string.
    let (version, id) = unsafe { ((*host).clap_version, CStr::from_ptr(id)) };
    if !clap_version_is_compatible(version) {
        return ptr::null();
    }
    // SAFETY: called by the host with our factory.
    let plugins = &unsafe { loaded(factory) }.plugins;
    let Some(plugin) = plugins.iter().find(|plugin| plugin.id.as_c_str() == id) else {
        return ptr::null();
    };
    // SAFETY: the host pointer is valid and the descriptor lives as long as the binary.
    unsafe { (plugin.create)(host, &raw const plugin.raw) }
}
