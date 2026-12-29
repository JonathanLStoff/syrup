use std::ffi::{CStr, CString, OsStr, c_char, c_void};
use std::path::Path;
use std::ptr;

use clap_sys::ext::preset_load::{
    CLAP_EXT_PRESET_LOAD, CLAP_EXT_PRESET_LOAD_COMPAT, clap_host_preset_load,
    clap_plugin_preset_load,
};
use clap_sys::factory::preset_discovery::*;
use clap_sys::plugin::clap_plugin;
use clap_sys::universal_plugin_id::clap_universal_plugin_id;
use clap_sys::version::{CLAP_VERSION, clap_version_is_compatible};
use syrup_audio_processors_headless::{
    PRESET_EXTENSION, ParamStore, Plugin, Preset, PresetError, PresetManager,
};

use super::factory::text;
use super::instance::{Instance, host_extension, instance};
use crate::render::contain;

type Receiver = clap_preset_discovery_metadata_receiver;

/// The presets of a plugin type, without a running plugin.
pub(super) fn presets_of<P: Plugin>() -> Option<PresetManager> {
    contain(None, || {
        let params = ParamStore::new(P::params()).ok()?;
        P::new(&params).presets()
    })
}

/// Tells hosts where the presets of one plugin are.
pub(super) struct Described {
    raw: clap_preset_discovery_provider_descriptor,
    id: CString,
    plugin: CString,
    presets: fn() -> Option<PresetManager>,
    _strings: [CString; 2],
}

// SAFETY: the raw pointers lead into strings owned by the same value, which never change.
unsafe impl Send for Described {}
// SAFETY: as above, nothing is mutated through a shared reference.
unsafe impl Sync for Described {}

impl Described {
    pub(super) fn new(
        plugin: &CStr,
        name: &str,
        vendor: &str,
        presets: fn() -> Option<PresetManager>,
    ) -> Self {
        let id = text(&format!("{}.presets", plugin.to_string_lossy()));
        let strings = [text(&format!("{name} Presets")), text(vendor)];
        Self {
            raw: clap_preset_discovery_provider_descriptor {
                clap_version: CLAP_VERSION,
                id: id.as_ptr(),
                name: strings[0].as_ptr(),
                vendor: strings[1].as_ptr(),
            },
            id,
            plugin: plugin.to_owned(),
            presets,
            _strings: strings,
        }
    }
}

#[repr(C)]
pub(super) struct Factory {
    raw: clap_preset_discovery_factory,
    providers: Vec<Described>,
}

impl Factory {
    pub(super) fn new(providers: Vec<Described>) -> Self {
        Self {
            raw: clap_preset_discovery_factory {
                count: Some(count),
                get_descriptor: Some(descriptor),
                create: Some(create),
            },
            providers,
        }
    }
}

unsafe fn loaded<'a>(factory: *const clap_preset_discovery_factory) -> &'a Factory {
    // SAFETY: the host passes back our factory, whose first field is `raw` and which lives as long
    // as the binary.
    unsafe { &*factory.cast::<Factory>() }
}

unsafe extern "C" fn count(factory: *const clap_preset_discovery_factory) -> u32 {
    // SAFETY: called by the host with our factory.
    unsafe { loaded(factory) }.providers.len() as u32
}

unsafe extern "C" fn descriptor(
    factory: *const clap_preset_discovery_factory,
    index: u32,
) -> *const clap_preset_discovery_provider_descriptor {
    // SAFETY: called by the host with our factory.
    let providers = &unsafe { loaded(factory) }.providers;
    let provider = providers.get(index as usize);
    provider.map_or(ptr::null(), |provider| &raw const provider.raw)
}

struct Provider {
    raw: clap_preset_discovery_provider,
    described: &'static Described,
    indexer: *const clap_preset_discovery_indexer,
    presets: Option<PresetManager>,
}

unsafe extern "C" fn create(
    factory: *const clap_preset_discovery_factory,
    indexer: *const clap_preset_discovery_indexer,
    id: *const c_char,
) -> *const clap_preset_discovery_provider {
    if indexer.is_null() || id.is_null() {
        return ptr::null();
    }
    // SAFETY: the indexer lives as long as the provider, and `id` is a string.
    let (version, id) = unsafe { ((*indexer).clap_version, CStr::from_ptr(id)) };
    if !clap_version_is_compatible(version) {
        return ptr::null();
    }
    // SAFETY: called by the host with our factory.
    let providers = &unsafe { loaded(factory) }.providers;
    let Some(described) = providers.iter().find(|one| one.id.as_c_str() == id) else {
        return ptr::null();
    };
    let provider = Box::into_raw(Box::new(Provider {
        raw: clap_preset_discovery_provider {
            desc: &raw const described.raw,
            provider_data: ptr::null_mut(),
            init: Some(init),
            destroy: Some(destroy),
            get_metadata: Some(get_metadata),
            get_extension: Some(get_extension),
        },
        described,
        indexer,
        presets: None,
    }));
    // SAFETY: the box was just made, and `destroy` frees it through this pointer.
    unsafe {
        (*provider).raw.provider_data = provider.cast();
        &raw const (*provider).raw
    }
}

unsafe fn provider<'a>(raw: *const clap_preset_discovery_provider) -> &'a mut Provider {
    // SAFETY: `create` stored the pointer, and CLAP calls a provider on one thread at a time.
    unsafe { &mut *(*raw).provider_data.cast::<Provider>() }
}

unsafe extern "C" fn destroy(raw: *const clap_preset_discovery_provider) {
    // SAFETY: the host destroys each provider once, and `create` made the box.
    drop(unsafe { Box::from_raw((*raw).provider_data.cast::<Provider>()) });
}

unsafe extern "C" fn get_extension(
    _provider: *const clap_preset_discovery_provider,
    _id: *const c_char,
) -> *const c_void {
    ptr::null()
}

unsafe extern "C" fn init(raw: *const clap_preset_discovery_provider) -> bool {
    // SAFETY: called by the host with our provider.
    let provider = unsafe { provider(raw) };
    contain(false, || {
        let Some(mut presets) = (provider.described.presets)() else {
            return false;
        };
        if presets.refresh().is_err() {
            return false;
        }
        // SAFETY: the indexer lives as long as the provider.
        let indexer = unsafe { &*provider.indexer };
        let (Some(add_type), Some(add_location)) =
            (indexer.declare_filetype, indexer.declare_location)
        else {
            return false;
        };
        let extension = text(PRESET_EXTENSION);
        let file_type = clap_preset_discovery_filetype {
            name: c"SYRUP preset".as_ptr(),
            description: ptr::null(),
            file_extension: extension.as_ptr(),
        };
        let folder = |folder: &Path| {
            let folder = folder.is_dir().then(|| folder.to_str())??;
            CString::new(folder).ok()
        };
        let places = [
            (
                c"Factory",
                CLAP_PRESET_DISCOVERY_IS_FACTORY_CONTENT,
                CLAP_PRESET_DISCOVERY_LOCATION_PLUGIN,
                None,
                presets.has_embedded(),
            ),
            (
                c"Installed",
                CLAP_PRESET_DISCOVERY_IS_FACTORY_CONTENT,
                CLAP_PRESET_DISCOVERY_LOCATION_FILE,
                presets.installed_folder().and_then(folder),
                false,
            ),
            (
                c"User",
                CLAP_PRESET_DISCOVERY_IS_USER_CONTENT,
                CLAP_PRESET_DISCOVERY_LOCATION_FILE,
                folder(presets.user_folder()),
                false,
            ),
        ];
        // SAFETY: the host copies what these structs point to during each call.
        let is_done = unsafe { add_type(provider.indexer, &raw const file_type) }
            && places
                .iter()
                .filter(|(.., folder, is_inside)| folder.is_some() || *is_inside)
                .all(|(name, flags, kind, folder, _)| {
                    let location = clap_preset_discovery_location {
                        flags: *flags,
                        name: name.as_ptr(),
                        kind: *kind,
                        location: folder.as_ref().map_or(ptr::null(), |path| path.as_ptr()),
                    };
                    // SAFETY: as for the file type.
                    unsafe { add_location(provider.indexer, &raw const location) }
                });
        provider.presets = Some(presets);
        is_done
    })
}

/// Tells the host about one preset. Returns `false` when it wants no more.
unsafe fn describe(
    receiver: *const Receiver,
    plugin: &CStr,
    preset: &syrup_audio_processors_headless::PresetInfo,
    key: Option<&str>,
) -> bool {
    let key = key.map(text);
    let plugin = clap_universal_plugin_id {
        abi: c"clap".as_ptr(),
        id: plugin.as_ptr(),
    };
    let name = text(&preset.name);
    // SAFETY: the host passes a receiver that lives during the call and copies every string.
    unsafe {
        let calls = &*receiver;
        let Some(begin) = calls.begin_preset else {
            return false;
        };
        let key = key.as_ref().map_or(ptr::null(), |key| key.as_ptr());
        if !begin(receiver, name.as_ptr(), key) {
            return false;
        }
        if let Some(add) = calls.add_plugin_id {
            add(receiver, &raw const plugin);
        }
        if let Some(add) = calls.add_creator.filter(|_| !preset.author.is_empty()) {
            add(receiver, text(&preset.author).as_ptr());
        }
        if let Some(add) = calls.add_feature {
            let features = [&preset.category].into_iter().chain(&preset.tags);
            for feature in features.filter(|feature| !feature.is_empty()) {
                add(receiver, text(&feature.to_lowercase()).as_ptr());
            }
        }
    }
    true
}

unsafe extern "C" fn get_metadata(
    raw: *const clap_preset_discovery_provider,
    kind: clap_preset_discovery_location_kind,
    location: *const c_char,
    receiver: *const Receiver,
) -> bool {
    // SAFETY: called by the host with our provider.
    let provider = unsafe { provider(raw) };
    let Some(presets) = provider.presets.as_ref().filter(|_| !receiver.is_null()) else {
        return false;
    };
    let plugin = provider.described.plugin.as_c_str();
    contain(false, || {
        if kind == CLAP_PRESET_DISCOVERY_LOCATION_PLUGIN {
            for entry in presets.entries().iter().filter(|entry| entry.is_embedded()) {
                // SAFETY: the host passes a valid receiver.
                if !unsafe { describe(receiver, plugin, &entry.info, Some(&entry.id)) } {
                    break;
                }
            }
            return true;
        }
        // SAFETY: the host passes null or a string.
        let result = unsafe { path(location) }
            .ok_or(PresetError::NotPreset)
            .and_then(|path| presets.open(path));
        match result {
            Ok(preset) => {
                // SAFETY: the host passes a valid receiver.
                unsafe { describe(receiver, plugin, &preset.info, None) };
                true
            }
            Err(error) => {
                // SAFETY: the host passes a valid receiver and copies the message.
                unsafe {
                    if let Some(on_error) = (*receiver).on_error {
                        on_error(receiver, code(&error), text(&error.to_string()).as_ptr());
                    }
                }
                false
            }
        }
    })
}

fn code(error: &PresetError) -> i32 {
    match error {
        PresetError::File(error) => error.raw_os_error().unwrap_or(0),
        _ => 0,
    }
}

/// # Safety
///
/// `location` must be null or point to a string that outlives the result.
unsafe fn path<'a>(location: *const c_char) -> Option<&'a Path> {
    if location.is_null() {
        return None;
    }
    // SAFETY: the caller promises a string.
    let text = unsafe { CStr::from_ptr(location) }.to_str().ok()?;
    Some(Path::new(OsStr::new(text)))
}

struct Tables<P>(std::marker::PhantomData<P>);

impl<P: Plugin> Tables<P> {
    const LOAD: clap_plugin_preset_load = clap_plugin_preset_load {
        from_location: Some(from_location::<P>),
    };
}

/// The extension that loads presets, if `id` asks for it and the plugin has any.
pub(super) fn find<P: Plugin>(instance: &Instance<P>, id: &CStr) -> Option<*const c_void> {
    let is_wanted = id == CLAP_EXT_PRESET_LOAD || id == CLAP_EXT_PRESET_LOAD_COMPAT;
    // SAFETY: hosts ask for extensions on the main thread.
    let has_presets = || unsafe { instance.main() }.presets().is_some();
    (is_wanted && contain(false, has_presets))
        .then(|| ptr::from_ref(const { &Tables::<P>::LOAD }).cast())
}

fn load<P: Plugin>(
    instance: &Instance<P>,
    kind: clap_preset_discovery_location_kind,
    location: Option<&Path>,
    key: Option<&str>,
) -> Result<(), PresetError> {
    // SAFETY: CLAP loads presets on the main thread only.
    let presets = unsafe { instance.main() }.presets();
    let mut presets = presets.ok_or(PresetError::NotPreset)?;
    let preset: Preset = if kind == CLAP_PRESET_DISCOVERY_LOCATION_PLUGIN {
        presets.refresh()?;
        presets.preset(key.ok_or(PresetError::NotPreset)?)?
    } else {
        presets.open(location.ok_or(PresetError::NotPreset)?)?
    };
    presets.apply(&preset, &instance.params);
    Ok(())
}

unsafe extern "C" fn from_location<P: Plugin>(
    plugin: *const clap_plugin,
    kind: clap_preset_discovery_location_kind,
    location: *const c_char,
    key: *const c_char,
) -> bool {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(plugin) };
    contain(false, || {
        // SAFETY: the host passes null or strings, and it outlives the plugin.
        let (place, text_key, host) = unsafe {
            let key = (!key.is_null()).then(|| CStr::from_ptr(key));
            let key = key.and_then(|key| key.to_str().ok());
            let host = host_extension::<clap_host_preset_load>(instance.host, CLAP_EXT_PRESET_LOAD)
                .or_else(|| host_extension(instance.host, CLAP_EXT_PRESET_LOAD_COMPAT));
            (path(location), key, host)
        };
        let result = load(instance, kind, place, text_key);
        if result.is_ok() {
            instance.announce_values();
        }
        instance.follow_restart();
        // SAFETY: these are functions of the live host, and it copies the message.
        unsafe {
            match (&result, host) {
                (Ok(()), Some(host)) => {
                    if let Some(loaded) = host.loaded {
                        loaded(instance.host, kind, location, key);
                    }
                }
                (Err(error), Some(host)) => {
                    if let Some(on_error) = host.on_error {
                        let message = text(&error.to_string());
                        let host = instance.host;
                        on_error(host, kind, location, key, code(error), message.as_ptr());
                    }
                }
                (Err(error), None) => eprintln!("SYRUP could not load a preset: {error}"),
                (Ok(()), None) => {}
            }
        }
        result.is_ok()
    })
}
