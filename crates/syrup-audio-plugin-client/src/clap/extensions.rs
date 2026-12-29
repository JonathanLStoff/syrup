use std::ffi::{CStr, c_char, c_void};
use std::ptr;
use std::sync::atomic::Ordering;

use clap_sys::events::{clap_input_events, clap_output_events};
use clap_sys::ext::ambisonic::*;
use clap_sys::ext::audio_ports::*;
use clap_sys::ext::audio_ports_config::*;
use clap_sys::ext::gui::CLAP_EXT_GUI;
use clap_sys::ext::latency::{CLAP_EXT_LATENCY, clap_plugin_latency};
use clap_sys::ext::note_ports::*;
use clap_sys::ext::params::*;
use clap_sys::ext::state::{CLAP_EXT_STATE, clap_plugin_state};
use clap_sys::ext::surround::*;
use clap_sys::ext::tail::{CLAP_EXT_TAIL, clap_plugin_tail};
use clap_sys::ext::thread_pool::{CLAP_EXT_THREAD_POOL, clap_plugin_thread_pool};
use clap_sys::ext::voice_info::*;
use clap_sys::id::{CLAP_INVALID_ID, clap_id};
use clap_sys::plugin::clap_plugin;
use clap_sys::stream::{clap_istream, clap_ostream};
use syrup_audio_basics::{ChannelSet, Speaker};
use syrup_audio_processors_headless::{
    BusLayout, Modulation, ParamKind, Plugin, load_state, save_state,
};

use super::instance::{Instance, instance, run_task};
use super::{events, gui, presets};
use crate::render::{Incoming, contain};

const INPUT_ID: u32 = 1;
const OUTPUT_ID: u32 = 2;
const SIDECHAIN_ID: u32 = 3;
const MAX_STATE_BYTES: usize = 1 << 30;

struct Tables<P>(std::marker::PhantomData<P>);

impl<P: Plugin> Tables<P> {
    const PARAMS: clap_plugin_params = clap_plugin_params {
        count: Some(param_count::<P>),
        get_info: Some(param_info::<P>),
        get_value: Some(param_value::<P>),
        value_to_text: Some(param_to_text::<P>),
        text_to_value: Some(param_from_text::<P>),
        flush: Some(param_flush::<P>),
    };
    const STATE: clap_plugin_state = clap_plugin_state {
        save: Some(state_save::<P>),
        load: Some(state_load::<P>),
    };
    const AUDIO_PORTS: clap_plugin_audio_ports = clap_plugin_audio_ports {
        count: Some(audio_port_count::<P>),
        get: Some(audio_port_info::<P>),
    };
    const LAYOUTS: clap_plugin_audio_ports_config = clap_plugin_audio_ports_config {
        count: Some(layout_count::<P>),
        get: Some(layout_info::<P>),
        select: Some(select_layout::<P>),
    };
    const LAYOUT_PORTS: clap_plugin_audio_ports_config_info = clap_plugin_audio_ports_config_info {
        current_config: Some(current_layout::<P>),
        get: Some(layout_port::<P>),
    };
    const NOTE_PORTS: clap_plugin_note_ports = clap_plugin_note_ports {
        count: Some(note_port_count::<P>),
        get: Some(note_port_info::<P>),
    };
    const SURROUND: clap_plugin_surround = clap_plugin_surround {
        is_channel_mask_supported: Some(is_channel_mask_supported::<P>),
        get_channel_map: Some(channel_map::<P>),
    };
    const AMBISONIC: clap_plugin_ambisonic = clap_plugin_ambisonic {
        is_config_supported: Some(is_ambisonic_config_supported),
        get_config: Some(ambisonic_config::<P>),
    };
    const LATENCY: clap_plugin_latency = clap_plugin_latency {
        get: Some(latency::<P>),
    };
    const TAIL: clap_plugin_tail = clap_plugin_tail {
        get: Some(tail::<P>),
    };
    const THREAD_POOL: clap_plugin_thread_pool = clap_plugin_thread_pool {
        exec: Some(run_task::<P>),
    };
    const VOICE_INFO: clap_plugin_voice_info = clap_plugin_voice_info {
        get: Some(voice_info::<P>),
    };
}

pub(super) fn find<P: Plugin>(instance: &Instance<P>, id: &CStr) -> *const c_void {
    let descriptor = &instance.descriptor;
    let has_choice = !descriptor.other_layouts.is_empty();
    if id == CLAP_EXT_PARAMS {
        ptr::from_ref(const { &Tables::<P>::PARAMS }).cast()
    } else if id == CLAP_EXT_STATE {
        ptr::from_ref(const { &Tables::<P>::STATE }).cast()
    } else if id == CLAP_EXT_AUDIO_PORTS {
        ptr::from_ref(const { &Tables::<P>::AUDIO_PORTS }).cast()
    } else if id == CLAP_EXT_AUDIO_PORTS_CONFIG && has_choice {
        ptr::from_ref(const { &Tables::<P>::LAYOUTS }).cast()
    } else if (id == CLAP_EXT_AUDIO_PORTS_CONFIG_INFO
        || id == CLAP_EXT_AUDIO_PORTS_CONFIG_INFO_COMPAT)
        && has_choice
    {
        ptr::from_ref(const { &Tables::<P>::LAYOUT_PORTS }).cast()
    } else if id == CLAP_EXT_NOTE_PORTS && (descriptor.midi_input || descriptor.midi_output) {
        ptr::from_ref(const { &Tables::<P>::NOTE_PORTS }).cast()
    } else if (id == CLAP_EXT_SURROUND || id == CLAP_EXT_SURROUND_COMPAT)
        && has_layout(instance, |channels| surround_map(channels).is_some())
    {
        ptr::from_ref(const { &Tables::<P>::SURROUND }).cast()
    } else if (id == CLAP_EXT_AMBISONIC || id == CLAP_EXT_AMBISONIC_COMPAT)
        && has_layout(instance, is_ambisonic)
    {
        ptr::from_ref(const { &Tables::<P>::AMBISONIC }).cast()
    } else if id == CLAP_EXT_LATENCY {
        ptr::from_ref(const { &Tables::<P>::LATENCY }).cast()
    } else if id == CLAP_EXT_TAIL {
        ptr::from_ref(const { &Tables::<P>::TAIL }).cast()
    } else if id == CLAP_EXT_THREAD_POOL {
        ptr::from_ref(const { &Tables::<P>::THREAD_POOL }).cast()
    } else if id == CLAP_EXT_VOICE_INFO && descriptor.voices > 0 {
        ptr::from_ref(const { &Tables::<P>::VOICE_INFO }).cast()
    } else if id == CLAP_EXT_GUI {
        gui::table::<P>()
    } else if let Some(table) = presets::find(instance, id) {
        table
    } else {
        #[cfg(not(any(windows, target_vendor = "apple")))]
        if id == clap_sys::ext::timer_support::CLAP_EXT_TIMER_SUPPORT {
            return gui::timer_table();
        }
        ptr::null()
    }
}

/// Copies text and a closing zero, cutting it at a character boundary if it is too long.
///
/// # Safety
///
/// `target` must be valid for writing `capacity` bytes.
unsafe fn write_text(target: *mut c_char, capacity: usize, text: &str) {
    if capacity == 0 {
        return;
    }
    let mut length = text.len().min(capacity - 1);
    while !text.is_char_boundary(length) {
        length -= 1;
    }
    // SAFETY: `length` is below `capacity`, which the caller promises is writable.
    unsafe {
        ptr::copy_nonoverlapping(text.as_ptr().cast(), target, length);
        *target.add(length) = 0;
    }
}

unsafe extern "C" fn voice_info<P: Plugin>(
    plugin: *const clap_plugin,
    info: *mut clap_voice_info,
) -> bool {
    // SAFETY: the host passes our live plugin.
    let voices = unsafe { instance::<P>(plugin) }.descriptor.voices;
    if info.is_null() {
        return false;
    }
    // SAFETY: the host passes writable space for one struct.
    unsafe {
        *info = clap_voice_info {
            voice_count: voices,
            voice_capacity: voices,
            flags: 0,
        };
    }
    true
}

unsafe extern "C" fn param_count<P: Plugin>(plugin: *const clap_plugin) -> u32 {
    // SAFETY: the host passes our live plugin.
    unsafe { instance::<P>(plugin) }.params.len() as u32
}

unsafe extern "C" fn param_info<P: Plugin>(
    plugin: *const clap_plugin,
    index: u32,
    info: *mut clap_param_info,
) -> bool {
    // SAFETY: the host passes our live plugin.
    let params = &unsafe { instance::<P>(plugin) }.params;
    let index = index as usize;
    if index >= params.len() || info.is_null() {
        return false;
    }
    let spec = params.spec(index);
    let mut flags = 0;
    if spec.automatable {
        flags |= CLAP_PARAM_IS_AUTOMATABLE;
    }
    flags |= match spec.modulation {
        Modulation::None => 0,
        Modulation::Whole => CLAP_PARAM_IS_MODULATABLE,
        Modulation::EachNote => {
            CLAP_PARAM_IS_MODULATABLE
                | CLAP_PARAM_IS_MODULATABLE_PER_NOTE_ID
                | CLAP_PARAM_IS_MODULATABLE_PER_KEY
                | CLAP_PARAM_IS_MODULATABLE_PER_CHANNEL
        }
    };
    if spec.is_stepped() {
        flags |= CLAP_PARAM_IS_STEPPED;
    }
    if matches!(spec.kind, ParamKind::Choice(_)) {
        flags |= CLAP_PARAM_IS_ENUM;
    }
    if spec.hidden {
        flags |= CLAP_PARAM_IS_HIDDEN;
    }
    if spec.bypass {
        flags |= CLAP_PARAM_IS_BYPASS;
    }
    let (min_value, max_value) = spec.range();
    // SAFETY: the host passes writable space for one struct, and every field is plain data.
    unsafe {
        ptr::write_bytes(info, 0, 1);
        (*info).id = params.host_id(index);
        (*info).flags = flags;
        (*info).min_value = min_value;
        (*info).max_value = max_value;
        (*info).default_value = spec.default;
        write_text(
            (&raw mut (*info).name).cast(),
            (*info).name.len(),
            &spec.name,
        );
        write_text(
            (&raw mut (*info).module).cast(),
            (*info).module.len(),
            &spec.group,
        );
    }
    true
}

unsafe extern "C" fn param_value<P: Plugin>(
    plugin: *const clap_plugin,
    id: u32,
    value: *mut f64,
) -> bool {
    // SAFETY: the host passes our live plugin.
    let params = &unsafe { instance::<P>(plugin) }.params;
    let Some(index) = params.index_of_host_id(id) else {
        return false;
    };
    // SAFETY: the host passes a writable number.
    unsafe { *value = params.get(index) };
    true
}

unsafe extern "C" fn param_to_text<P: Plugin>(
    plugin: *const clap_plugin,
    id: u32,
    value: f64,
    target: *mut c_char,
    capacity: u32,
) -> bool {
    // SAFETY: the host passes our live plugin.
    let params = &unsafe { instance::<P>(plugin) }.params;
    let Some(index) = params.index_of_host_id(id) else {
        return false;
    };
    // SAFETY: the host passes `capacity` writable bytes.
    unsafe {
        write_text(
            target,
            capacity as usize,
            &params.spec(index).to_text(value),
        )
    };
    true
}

unsafe extern "C" fn param_from_text<P: Plugin>(
    plugin: *const clap_plugin,
    id: u32,
    text: *const c_char,
    value: *mut f64,
) -> bool {
    // SAFETY: the host passes our live plugin.
    let params = &unsafe { instance::<P>(plugin) }.params;
    let Some(index) = params.index_of_host_id(id) else {
        return false;
    };
    // SAFETY: the host passes a valid string.
    let parsed = unsafe { CStr::from_ptr(text) }
        .to_str()
        .ok()
        .and_then(|text| params.spec(index).from_text(text));
    let Some(parsed) = parsed else {
        return false;
    };
    // SAFETY: the host passes a writable number.
    unsafe { *value = parsed };
    true
}

unsafe extern "C" fn param_flush<P: Plugin>(
    plugin: *const clap_plugin,
    input: *const clap_input_events,
    output: *const clap_output_events,
) {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(plugin) };
    let params = &instance.params;
    for index in 0..events::count(input) {
        match events::read(input, index, params) {
            Some((_, Incoming::Param { index, value })) => params.set(index, value),
            Some((_, Incoming::Offset { index, amount })) => params.set_offset(index, amount),
            _ => {}
        }
    }
    events::send_edits(output, params);
    instance.follow_restart();
}

unsafe extern "C" fn state_save<P: Plugin>(
    plugin: *const clap_plugin,
    stream: *const clap_ostream,
) -> bool {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(plugin) };
    contain(false, || {
        // SAFETY: CLAP saves state on the main thread only.
        let bytes = save_state(&instance.params, &unsafe { instance.main() }.save_extra());
        // SAFETY: the host passes a valid stream.
        let Some(write) = (unsafe { (*stream).write }) else {
            return false;
        };
        let mut rest = bytes.as_slice();
        while !rest.is_empty() {
            // SAFETY: the pointer and length describe `rest`.
            let written = unsafe { write(stream, rest.as_ptr().cast(), rest.len() as u64) };
            match usize::try_from(written) {
                Ok(written) if written > 0 && written <= rest.len() => rest = &rest[written..],
                _ => return false,
            }
        }
        true
    })
}

unsafe extern "C" fn state_load<P: Plugin>(
    plugin: *const clap_plugin,
    stream: *const clap_istream,
) -> bool {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(plugin) };
    contain(false, || {
        // SAFETY: the host passes a valid stream.
        let Some(read) = (unsafe { (*stream).read }) else {
            return false;
        };
        let mut bytes = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            // SAFETY: the pointer and length describe `chunk`.
            let count = unsafe { read(stream, chunk.as_mut_ptr().cast(), chunk.len() as u64) };
            match usize::try_from(count) {
                Ok(0) => break,
                Ok(count) if count <= chunk.len() && bytes.len() + count <= MAX_STATE_BYTES => {
                    bytes.extend_from_slice(&chunk[..count]);
                }
                _ => return false,
            }
        }
        let result = load_state(&instance.params, &bytes)
            .map_err(Into::into)
            // SAFETY: CLAP loads state on the main thread only.
            .and_then(|extra| unsafe { instance.main() }.load_extra(extra));
        if let Err(error) = &result {
            eprintln!("SYRUP could not load plugin state: {error}");
        }
        if result.is_ok() {
            instance.announce_values();
        }
        instance.follow_restart();
        result.is_ok()
    })
}

type Port = (ChannelSet, u32, &'static str, bool);

fn audio_ports(layout: BusLayout, is_input: bool) -> impl Iterator<Item = Port> {
    let ports = if is_input {
        [
            (layout.input, INPUT_ID, "Input", true),
            (layout.sidechain, SIDECHAIN_ID, "Sidechain", false),
        ]
    } else {
        [
            (layout.output, OUTPUT_ID, "Output", true),
            (ChannelSet::Disabled, 0, "", false),
        ]
    };
    ports.into_iter().filter(|port| port.0.channels() > 0)
}

fn has_layout<P: Plugin>(instance: &Instance<P>, matches: impl Fn(ChannelSet) -> bool) -> bool {
    instance
        .descriptor
        .layouts()
        .flat_map(|layout| [layout.input, layout.output, layout.sidechain])
        .any(matches)
}

fn is_ambisonic(channels: ChannelSet) -> bool {
    matches!(channels, ChannelSet::Ambisonic(_))
}

/// CLAP's number for each channel, unless CLAP lacks one of the speakers.
fn surround_map(channels: ChannelSet) -> Option<Vec<u8>> {
    let ChannelSet::Speakers(set) = channels else {
        return None;
    };
    let number = |speaker| match speaker {
        Speaker::TopSideLeft => Some(CLAP_SURROUND_TSL as u8),
        Speaker::TopSideRight => Some(CLAP_SURROUND_TSR as u8),
        speaker if speaker <= Speaker::TopRearRight => Some(speaker as u8),
        _ => None,
    };
    set.iter().map(number).collect()
}

fn port_channels<P: Plugin>(
    instance: &Instance<P>,
    is_input: bool,
    index: u32,
) -> Option<ChannelSet> {
    let mut ports = audio_ports(instance.layout(), is_input);
    ports.nth(index as usize).map(|port| port.0)
}

unsafe extern "C" fn is_channel_mask_supported<P: Plugin>(
    plugin: *const clap_plugin,
    mask: u64,
) -> bool {
    // SAFETY: the host passes our live plugin.
    has_layout(unsafe { instance::<P>(plugin) }, |channels| {
        surround_map(channels)
            .is_some_and(|map| map.iter().fold(0, |all, number| all | 1 << number) == mask)
    })
}

unsafe extern "C" fn channel_map<P: Plugin>(
    plugin: *const clap_plugin,
    is_input: bool,
    index: u32,
    target: *mut u8,
    capacity: u32,
) -> u32 {
    // SAFETY: the host passes our live plugin.
    let channels = port_channels(unsafe { instance::<P>(plugin) }, is_input, index);
    let Some(map) = channels.and_then(surround_map) else {
        return 0;
    };
    if target.is_null() || map.len() > capacity as usize {
        return 0;
    }
    // SAFETY: the host passes space for `capacity` numbers.
    unsafe { ptr::copy_nonoverlapping(map.as_ptr(), target, map.len()) };
    map.len() as u32
}

unsafe extern "C" fn is_ambisonic_config_supported(
    _plugin: *const clap_plugin,
    config: *const clap_ambisonic_config,
) -> bool {
    // SAFETY: the host passes null or a valid struct.
    unsafe { config.as_ref() }.is_some_and(|config| {
        config.ordering == CLAP_AMBISONIC_ORDERING_ACN
            && config.normalization == CLAP_AMBISONIC_NORMALIZATION_SN3D
    })
}

unsafe extern "C" fn ambisonic_config<P: Plugin>(
    plugin: *const clap_plugin,
    is_input: bool,
    index: u32,
    target: *mut clap_ambisonic_config,
) -> bool {
    // SAFETY: the host passes our live plugin.
    let channels = port_channels(unsafe { instance::<P>(plugin) }, is_input, index);
    if target.is_null() || !channels.is_some_and(is_ambisonic) {
        return false;
    }
    // SAFETY: the host passes space for one struct.
    unsafe {
        target.write(clap_ambisonic_config {
            ordering: CLAP_AMBISONIC_ORDERING_ACN,
            normalization: CLAP_AMBISONIC_NORMALIZATION_SN3D,
        });
    }
    true
}

unsafe extern "C" fn audio_port_count<P: Plugin>(
    plugin: *const clap_plugin,
    is_input: bool,
) -> u32 {
    // SAFETY: the host passes our live plugin.
    let layout = unsafe { instance::<P>(plugin) }.layout();
    audio_ports(layout, is_input).count() as u32
}

unsafe extern "C" fn audio_port_info<P: Plugin>(
    plugin: *const clap_plugin,
    index: u32,
    is_input: bool,
    info: *mut clap_audio_port_info,
) -> bool {
    // SAFETY: the host passes our live plugin and writable space for one struct.
    unsafe {
        let instance = instance::<P>(plugin);
        let is_known = describe_port(instance.layout(), index, is_input, info);
        if is_known && instance.has_double {
            (*info).flags |=
                CLAP_AUDIO_PORT_SUPPORTS_64BITS | CLAP_AUDIO_PORT_REQUIRES_COMMON_SAMPLE_SIZE;
        }
        is_known
    }
}

fn port_type(channels: ChannelSet) -> *const c_char {
    match channels {
        ChannelSet::Mono => CLAP_PORT_MONO.as_ptr(),
        ChannelSet::Stereo => CLAP_PORT_STEREO.as_ptr(),
        ChannelSet::Ambisonic(_) => CLAP_PORT_AMBISONIC.as_ptr(),
        _ if surround_map(channels).is_some() => CLAP_PORT_SURROUND.as_ptr(),
        _ => ptr::null(),
    }
}

/// # Safety
///
/// `info` must have space for one struct.
unsafe fn describe_port(
    layout: BusLayout,
    index: u32,
    is_input: bool,
    info: *mut clap_audio_port_info,
) -> bool {
    let Some((channels, id, name, is_main)) = audio_ports(layout, is_input).nth(index as usize)
    else {
        return false;
    };
    let pair = match id {
        INPUT_ID if layout.input == layout.output => OUTPUT_ID,
        OUTPUT_ID if layout.input == layout.output => INPUT_ID,
        _ => CLAP_INVALID_ID,
    };
    // SAFETY: the caller promises the space, and every field is plain data.
    unsafe {
        ptr::write_bytes(info, 0, 1);
        (*info).id = id;
        (*info).flags = if is_main { CLAP_AUDIO_PORT_IS_MAIN } else { 0 };
        (*info).channel_count = channels.channels() as u32;
        (*info).port_type = port_type(channels);
        (*info).in_place_pair = pair;
        write_text((&raw mut (*info).name).cast(), (*info).name.len(), name);
    }
    true
}

unsafe extern "C" fn layout_count<P: Plugin>(plugin: *const clap_plugin) -> u32 {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(plugin) };
    instance.descriptor.layouts().count() as u32
}

unsafe extern "C" fn layout_info<P: Plugin>(
    plugin: *const clap_plugin,
    index: u32,
    config: *mut clap_audio_ports_config,
) -> bool {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(plugin) };
    let Some(layout) = instance.descriptor.layouts().nth(index as usize) else {
        return false;
    };
    let mut name = match (layout.input, layout.output) {
        (ChannelSet::Disabled, only) | (only, ChannelSet::Disabled) => only.to_string(),
        (input, output) if input == output => input.to_string(),
        (input, output) => format!("{input} to {output}"),
    };
    if layout.sidechain != ChannelSet::Disabled {
        name.push_str(" with sidechain");
    }
    // SAFETY: the host passes writable space for one struct, and every field is plain data.
    unsafe {
        ptr::write_bytes(config, 0, 1);
        (*config).id = index;
        (*config).input_port_count = audio_ports(layout, true).count() as u32;
        (*config).output_port_count = audio_ports(layout, false).count() as u32;
        (*config).has_main_input = layout.input.channels() > 0;
        (*config).main_input_channel_count = layout.input.channels() as u32;
        (*config).main_input_port_type = port_type(layout.input);
        (*config).has_main_output = layout.output.channels() > 0;
        (*config).main_output_channel_count = layout.output.channels() as u32;
        (*config).main_output_port_type = port_type(layout.output);
        write_text(
            (&raw mut (*config).name).cast(),
            (*config).name.len(),
            &name,
        );
    }
    true
}

unsafe extern "C" fn select_layout<P: Plugin>(plugin: *const clap_plugin, id: clap_id) -> bool {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(plugin) };
    if instance.is_active.get() || id >= instance.descriptor.layouts().count() as u32 {
        return false;
    }
    instance.layout.set(id as usize);
    true
}

unsafe extern "C" fn current_layout<P: Plugin>(plugin: *const clap_plugin) -> clap_id {
    // SAFETY: the host passes our live plugin.
    unsafe { instance::<P>(plugin) }.layout.get() as clap_id
}

unsafe extern "C" fn layout_port<P: Plugin>(
    plugin: *const clap_plugin,
    id: clap_id,
    index: u32,
    is_input: bool,
    info: *mut clap_audio_port_info,
) -> bool {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(plugin) };
    let layout = instance.descriptor.layouts().nth(id as usize);
    // SAFETY: the host passes writable space for one struct.
    layout.is_some_and(|layout| unsafe { describe_port(layout, index, is_input, info) })
}

unsafe extern "C" fn note_port_count<P: Plugin>(plugin: *const clap_plugin, is_input: bool) -> u32 {
    // SAFETY: the host passes our live plugin.
    let descriptor = &unsafe { instance::<P>(plugin) }.descriptor;
    u32::from(if is_input {
        descriptor.midi_input
    } else {
        descriptor.midi_output
    })
}

unsafe extern "C" fn note_port_info<P: Plugin>(
    plugin: *const clap_plugin,
    index: u32,
    is_input: bool,
    info: *mut clap_note_port_info,
) -> bool {
    // SAFETY: the host passes our live plugin.
    if index >= unsafe { note_port_count::<P>(plugin, is_input) } {
        return false;
    }
    // SAFETY: the host passes writable space for one struct, and every field is plain data.
    unsafe {
        ptr::write_bytes(info, 0, 1);
        (*info).id = if is_input { INPUT_ID } else { OUTPUT_ID };
        (*info).supported_dialects =
            CLAP_NOTE_DIALECT_CLAP | CLAP_NOTE_DIALECT_MIDI | CLAP_NOTE_DIALECT_MIDI2;
        (*info).preferred_dialect = CLAP_NOTE_DIALECT_CLAP;
        let name = if is_input { "Notes In" } else { "Notes Out" };
        write_text((&raw mut (*info).name).cast(), (*info).name.len(), name);
    }
    true
}

unsafe extern "C" fn latency<P: Plugin>(plugin: *const clap_plugin) -> u32 {
    // SAFETY: the host passes our live plugin.
    unsafe { instance::<P>(plugin) }
        .latency
        .load(Ordering::Relaxed)
}

unsafe extern "C" fn tail<P: Plugin>(plugin: *const clap_plugin) -> u32 {
    // SAFETY: the host passes our live plugin.
    unsafe { instance::<P>(plugin) }
        .tail
        .load(Ordering::Relaxed)
}
