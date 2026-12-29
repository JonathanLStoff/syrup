use std::ffi::{c_char, c_void};

use objc2_core_foundation::CFString;

pub(super) type Status = i32;
pub(super) type AudioUnit = *mut c_void;
pub(super) type Method = unsafe extern "C" fn();

pub(super) const OK: Status = 0;
pub(super) const BAD_PARAMETER: Status = -50;
pub(super) const INVALID_PROPERTY: Status = -10879;
pub(super) const INVALID_PARAMETER: Status = -10878;
pub(super) const INVALID_ELEMENT: Status = -10877;
pub(super) const NO_CONNECTION: Status = -10876;
pub(super) const FAILED_INITIALIZATION: Status = -10875;
pub(super) const TOO_MANY_FRAMES: Status = -10874;
pub(super) const FORMAT_NOT_SUPPORTED: Status = -10868;
pub(super) const UNINITIALIZED: Status = -10867;
pub(super) const INVALID_SCOPE: Status = -10866;
pub(super) const NOT_WRITABLE: Status = -10865;
pub(super) const WRONG_CONTEXT: Status = -10863;
pub(super) const INVALID_VALUE: Status = -10851;
pub(super) const INITIALIZED: Status = -10849;

pub(super) const GLOBAL: u32 = 0;
pub(super) const INPUT: u32 = 1;
pub(super) const OUTPUT: u32 = 2;

pub(super) const PRE_RENDER: u32 = 1 << 2;
pub(super) const POST_RENDER: u32 = 1 << 3;
pub(super) const IS_SILENCE: u32 = 1 << 4;
pub(super) const POST_RENDER_ERROR: u32 = 1 << 8;

/// The most channels of one bus.
pub(super) const MAX_CHANNELS: usize = 64;

pub(super) const fn code(text: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*text)
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ComponentDescription {
    pub(super) kind: u32,
    pub(super) subtype: u32,
    pub(super) manufacturer: u32,
    pub(super) flags: u32,
    pub(super) flags_mask: u32,
}

#[repr(C)]
pub(super) struct Interface {
    pub(super) open: unsafe extern "C" fn(*mut c_void, AudioUnit) -> Status,
    pub(super) close: unsafe extern "C" fn(*mut c_void) -> Status,
    pub(super) lookup: unsafe extern "C" fn(i16) -> Option<Method>,
    pub(super) reserved: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct StreamFormat {
    pub(super) sample_rate: f64,
    pub(super) format: u32,
    pub(super) flags: u32,
    pub(super) bytes_per_packet: u32,
    pub(super) frames_per_packet: u32,
    pub(super) bytes_per_frame: u32,
    pub(super) channels: u32,
    pub(super) bits: u32,
    pub(super) reserved: u32,
}

impl StreamFormat {
    const FLOAT_PACKED_PLANAR: u32 = 1 | 1 << 3 | 1 << 5;

    pub(super) fn new(sample_rate: f64, channels: u32) -> Self {
        Self {
            sample_rate,
            format: code(b"lpcm"),
            flags: Self::FLOAT_PACKED_PLANAR,
            bytes_per_packet: 4,
            frames_per_packet: 1,
            bytes_per_frame: 4,
            channels,
            bits: 32,
            reserved: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Buffer {
    pub(super) channels: u32,
    pub(super) bytes: u32,
    pub(super) data: *mut c_void,
}

/// The host allocates as many buffers as `count` says.
#[repr(C)]
pub(super) struct BufferList {
    pub(super) count: u32,
    pub(super) buffers: [Buffer; MAX_CHANNELS],
}

pub(super) type RenderCallback = unsafe extern "C" fn(
    user: *mut c_void,
    flags: *mut u32,
    time: *const c_void,
    bus: u32,
    frames: u32,
    data: *mut BufferList,
) -> Status;

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct RenderCallbackInfo {
    pub(super) callback: Option<RenderCallback>,
    pub(super) user: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Connection {
    pub(super) unit: AudioUnit,
    pub(super) output: u32,
    pub(super) input: u32,
}

pub(super) type Listener = unsafe extern "C" fn(
    user: *mut c_void,
    unit: AudioUnit,
    property: u32,
    scope: u32,
    element: u32,
);

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct HostCallbacks {
    pub(super) user: *mut c_void,
    pub(super) beat_and_tempo:
        Option<unsafe extern "C" fn(*mut c_void, *mut f64, *mut f64) -> Status>,
    pub(super) musical_time:
        Option<unsafe extern "C" fn(*mut c_void, *mut u32, *mut f32, *mut u32, *mut f64) -> Status>,
    pub(super) transport: Option<
        unsafe extern "C" fn(
            *mut c_void,
            *mut u8,
            *mut u8,
            *mut f64,
            *mut u8,
            *mut f64,
            *mut f64,
        ) -> Status,
    >,
    pub(super) transport_and_recording: Option<
        unsafe extern "C" fn(
            *mut c_void,
            *mut u8,
            *mut u8,
            *mut u8,
            *mut f64,
            *mut u8,
            *mut f64,
            *mut f64,
        ) -> Status,
    >,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct MidiOutput {
    pub(super) callback: Option<
        unsafe extern "C" fn(
            user: *mut c_void,
            time: *const c_void,
            output: u32,
            packets: *const c_void,
        ) -> Status,
    >,
    pub(super) user: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct ChannelInfo {
    pub(super) inputs: i16,
    pub(super) outputs: i16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct PresetInfo {
    pub(super) number: i32,
    pub(super) name: *const CFString,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct ParameterInfo {
    pub(super) name: [c_char; 52],
    pub(super) unit_name: *const CFString,
    pub(super) group: u32,
    pub(super) full_name: *const CFString,
    pub(super) unit: u32,
    pub(super) min: f32,
    pub(super) max: f32,
    pub(super) default: f32,
    pub(super) flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct TextFromValue {
    pub(super) id: u32,
    pub(super) value: *const f32,
    pub(super) text: *const CFString,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct ValueFromText {
    pub(super) id: u32,
    pub(super) text: *const CFString,
    pub(super) value: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct NameInfo {
    pub(super) id: u32,
    pub(super) length: i32,
    pub(super) name: *const CFString,
}

#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct ViewInfo {
    pub(super) bundle: *const c_void,
    pub(super) class: *const CFString,
}

/// `values` is a union: an offset and a value, or an offset, a length and two values.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct ParameterEvent {
    pub(super) scope: u32,
    pub(super) element: u32,
    pub(super) id: u32,
    pub(super) kind: u32,
    pub(super) values: [u32; 4],
}

impl ParameterEvent {
    pub(super) const IMMEDIATE: u32 = 1;
    pub(super) const RAMPED: u32 = 2;
}

#[repr(C)]
pub(super) struct UnitEvent {
    pub(super) kind: u32,
    pub(super) unit: AudioUnit,
    pub(super) id: u32,
    pub(super) scope: u32,
    pub(super) element: u32,
}

impl UnitEvent {
    pub(super) const VALUE: u32 = 0;
    pub(super) const BEGIN: u32 = 1;
    pub(super) const END: u32 = 2;
}

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    #[link_name = "AudioUnitRender"]
    pub(super) fn render_unit(
        unit: AudioUnit,
        flags: *mut u32,
        time: *const c_void,
        bus: u32,
        frames: u32,
        data: *mut BufferList,
    ) -> Status;
    #[link_name = "AudioUnitGetProperty"]
    pub(super) fn get_unit_property(
        unit: AudioUnit,
        property: u32,
        scope: u32,
        element: u32,
        data: *mut c_void,
        size: *mut u32,
    ) -> Status;
    #[link_name = "AUEventListenerNotify"]
    pub(super) fn notify_listeners(
        listener: *mut c_void,
        object: *mut c_void,
        event: *const UnitEvent,
    ) -> Status;
}

#[link(name = "CoreMIDI", kind = "framework")]
unsafe extern "C" {
    #[link_name = "MIDIPacketListInit"]
    pub(super) fn start_packets(list: *mut c_void) -> *mut c_void;
    #[link_name = "MIDIPacketListAdd"]
    pub(super) fn add_packet(
        list: *mut c_void,
        size: usize,
        packet: *mut c_void,
        time: u64,
        length: usize,
        data: *const u8,
    ) -> *mut c_void;
}
