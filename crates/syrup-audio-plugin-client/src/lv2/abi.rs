//! The C interface of LV2, as far as plugins need it.

use std::ffi::{CStr, c_char, c_void};

#[repr(C)]
#[derive(Debug)]
pub struct Descriptor {
    pub uri: *const c_char,
    pub instantiate: unsafe extern "C" fn(
        *const Descriptor,
        f64,
        *const c_char,
        *const *const Feature,
    ) -> *mut c_void,
    pub connect_port: unsafe extern "C" fn(*mut c_void, u32, *mut c_void),
    pub activate: unsafe extern "C" fn(*mut c_void),
    pub run: unsafe extern "C" fn(*mut c_void, u32),
    pub deactivate: unsafe extern "C" fn(*mut c_void),
    pub cleanup: unsafe extern "C" fn(*mut c_void),
    pub extension_data: unsafe extern "C" fn(*const c_char) -> *const c_void,
}

#[repr(C)]
#[derive(Debug)]
pub struct Feature {
    pub uri: *const c_char,
    pub data: *mut c_void,
}

/// The data of the feature `uri`.
///
/// # Safety
///
/// `features` must be null or a list that ends with a null pointer, as LV2 defines.
pub unsafe fn feature<T>(features: *const *const Feature, uri: &CStr) -> Option<*const T> {
    let mut next = features;
    // SAFETY: the caller promises a list that ends with a null pointer.
    unsafe {
        while let Some(feature) = next.as_ref().and_then(|feature| feature.as_ref()) {
            if CStr::from_ptr(feature.uri) == uri {
                return Some(feature.data.cast_const().cast());
            }
            next = next.add(1);
        }
    }
    None
}

#[repr(C)]
pub struct Map {
    pub handle: *mut c_void,
    pub map: unsafe extern "C" fn(*mut c_void, *const c_char) -> u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Atom {
    pub size: u32,
    pub kind: u32,
}

#[repr(C)]
pub struct Sequence {
    pub atom: Atom,
    pub unit: u32,
    pub pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EventHead {
    pub frames: i64,
    pub body: Atom,
}

pub type Store = unsafe extern "C" fn(*mut c_void, u32, *const c_void, usize, u32, u32) -> u32;
pub type Retrieve =
    unsafe extern "C" fn(*mut c_void, u32, *mut usize, *mut u32, *mut u32) -> *const c_void;

#[repr(C)]
pub struct State {
    pub save:
        unsafe extern "C" fn(*mut c_void, Store, *mut c_void, u32, *const *const Feature) -> u32,
    pub restore:
        unsafe extern "C" fn(*mut c_void, Retrieve, *mut c_void, u32, *const *const Feature) -> u32,
}

pub const SUCCESS: u32 = 0;
pub const ERROR_UNKNOWN: u32 = 1;
pub const ERROR_BAD_TYPE: u32 = 2;
pub const ERROR_NO_PROPERTY: u32 = 5;
/// The bytes hold no pointers and mean the same on every computer.
pub const PORTABLE_BYTES: u32 = 1 | 2;

#[repr(C)]
pub struct Schedule {
    pub handle: *mut c_void,
    pub schedule_work: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> u32,
}

pub type Respond = unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> u32;

#[repr(C)]
pub struct Worker {
    pub work: unsafe extern "C" fn(*mut c_void, Respond, *mut c_void, u32, *const c_void) -> u32,
    pub work_response: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> u32,
    pub end_run: Option<unsafe extern "C" fn(*mut c_void) -> u32>,
}

/// A setting of the host. A list of them ends with a zero key.
#[repr(C)]
pub struct Setting {
    pub context: u32,
    pub subject: u32,
    pub key: u32,
    pub size: u32,
    pub kind: u32,
    pub value: *const c_void,
}

/// The value of the setting `key`, if it has the type `kind`.
///
/// # Safety
///
/// `settings` must be a list that ends with a zero key, and `T` must be what `kind` stands for.
pub unsafe fn setting<T: Copy>(settings: *const Setting, key: u32, kind: u32) -> Option<T> {
    let mut next = settings;
    // SAFETY: the caller promises a list that ends with a zero key.
    unsafe {
        while (*next).key != 0 {
            let setting = &*next;
            if setting.key == key && setting.kind == kind && setting.size as usize == size_of::<T>()
            {
                return Some(setting.value.cast::<T>().read_unaligned());
            }
            next = next.add(1);
        }
    }
    None
}

pub type Write = unsafe extern "C" fn(*mut c_void, u32, u32, u32, *const c_void);

#[repr(C)]
#[derive(Debug)]
pub struct UiDescriptor {
    pub uri: *const c_char,
    pub instantiate: unsafe extern "C" fn(
        *const UiDescriptor,
        *const c_char,
        *const c_char,
        Option<Write>,
        *mut c_void,
        *mut *mut c_void,
        *const *const Feature,
    ) -> *mut c_void,
    pub cleanup: unsafe extern "C" fn(*mut c_void),
    pub port_event: unsafe extern "C" fn(*mut c_void, u32, u32, u32, *const c_void),
    pub extension_data: unsafe extern "C" fn(*const c_char) -> *const c_void,
}

#[repr(C)]
pub struct Resize {
    pub handle: *mut c_void,
    pub resize: unsafe extern "C" fn(*mut c_void, i32, i32) -> i32,
}

#[repr(C)]
pub struct Touch {
    pub handle: *mut c_void,
    pub touch: unsafe extern "C" fn(*mut c_void, u32, bool),
}

#[repr(C)]
pub struct Idle {
    pub idle: unsafe extern "C" fn(*mut c_void) -> i32,
}

pub const URID_MAP: &CStr = c"http://lv2plug.in/ns/ext/urid#map";
pub const OPTIONS: &CStr = c"http://lv2plug.in/ns/ext/options#options";
pub const SCHEDULE: &CStr = c"http://lv2plug.in/ns/ext/worker#schedule";
pub const WORKER: &CStr = c"http://lv2plug.in/ns/ext/worker#interface";
pub const STATE: &CStr = c"http://lv2plug.in/ns/ext/state#interface";
pub const INSTANCE: &CStr = c"http://lv2plug.in/ns/ext/instance-access";
pub const UI_PARENT: &CStr = c"http://lv2plug.in/ns/extensions/ui#parent";
pub const UI_RESIZE: &CStr = c"http://lv2plug.in/ns/extensions/ui#resize";
pub const UI_TOUCH: &CStr = c"http://lv2plug.in/ns/extensions/ui#touch";
pub const UI_IDLE: &CStr = c"http://lv2plug.in/ns/extensions/ui#idleInterface";

macro_rules! urids {
    ($($name:ident: $uri:literal,)+) => {
        /// The numbers that the host gave to the names in use.
        #[derive(Clone, Copy)]
        pub struct Urids {
            $(pub $name: u32,)+
        }

        impl Urids {
            /// # Safety
            ///
            /// `map` must come from the host and be live.
            pub unsafe fn new(map: &Map) -> Self {
                // SAFETY: the caller promises a live map, and the names end with a zero byte.
                unsafe {
                    Self {
                        $($name: (map.map)(map.handle, concat!($uri, "\0").as_ptr().cast()),)+
                    }
                }
            }
        }
    };
}

urids! {
    blank: "http://lv2plug.in/ns/ext/atom#Blank",
    chunk: "http://lv2plug.in/ns/ext/atom#Chunk",
    double: "http://lv2plug.in/ns/ext/atom#Double",
    float: "http://lv2plug.in/ns/ext/atom#Float",
    int: "http://lv2plug.in/ns/ext/atom#Int",
    long: "http://lv2plug.in/ns/ext/atom#Long",
    object: "http://lv2plug.in/ns/ext/atom#Object",
    sequence: "http://lv2plug.in/ns/ext/atom#Sequence",
    midi: "http://lv2plug.in/ns/ext/midi#MidiEvent",
    max_block: "http://lv2plug.in/ns/ext/buf-size#maxBlockLength",
    scale: "http://lv2plug.in/ns/extensions/ui#scaleFactor",
    state_changed: "http://lv2plug.in/ns/ext/state#StateChanged",
    position: "http://lv2plug.in/ns/ext/time#Position",
    bar_beat: "http://lv2plug.in/ns/ext/time#barBeat",
    beat: "http://lv2plug.in/ns/ext/time#beat",
    bar: "http://lv2plug.in/ns/ext/time#bar",
    beat_unit: "http://lv2plug.in/ns/ext/time#beatUnit",
    beats_per_bar: "http://lv2plug.in/ns/ext/time#beatsPerBar",
    tempo: "http://lv2plug.in/ns/ext/time#beatsPerMinute",
    frame: "http://lv2plug.in/ns/ext/time#frame",
    speed: "http://lv2plug.in/ns/ext/time#speed",
    plugin_state: "urn:syrup:state",
}
