use std::ffi::{c_char, c_void};
use std::ptr::{self, NonNull};
use std::sync::atomic::Ordering;

use objc2_core_foundation::{
    CFArray, CFData, CFDictionary, CFNumber, CFRetained, CFString, CFType, Type,
};
use syrup_audio_processors_headless::{
    ParamKind, ParamSpec, ParamStore, Plugin, Tail, load_state, save_state,
};

use super::abi::*;
use super::events::{EventBlock, EventOutput, MIDI_1, MIDI_2};
use super::instance::{Bus, Instance, instance, status};
use super::render::Source;
use super::view;
use super::workgroup::Observer;
use crate::render::contain;

const STATE: u32 = 0;
const CONNECTION: u32 = 1;
const SAMPLE_RATE: u32 = 2;
const PARAMETER_LIST: u32 = 3;
const PARAMETER_INFO: u32 = 4;
const STREAM_FORMAT: u32 = 8;
const ELEMENT_COUNT: u32 = 11;
pub(super) const LATENCY: u32 = 12;
const SUPPORTED_CHANNELS: u32 = 13;
const MAX_FRAMES: u32 = 14;
const PARAMETER_CHOICES: u32 = 16;
const TAIL: u32 = 20;
const BYPASS: u32 = 21;
const LAST_ERROR: u32 = 22;
const RENDER_CALLBACK: u32 = 23;
const HOST_CALLBACKS: u32 = 27;
const ELEMENT_NAME: u32 = 30;
#[cfg(target_os = "macos")]
const COCOA_VIEW: u32 = 31;
const TEXT_FROM_VALUE: u32 = 33;
const GROUP_NAME: u32 = 35;
const PRESET: u32 = 36;
const OFFLINE: u32 = 37;
const VALUE_FROM_TEXT: u32 = 38;
const MIDI_OUTPUT_NAMES: u32 = 47;
const MIDI_OUTPUT: u32 = 48;
const SUPPORTS_MPE: u32 = 58;
const RENDER_CONTEXT_OBSERVER: u32 = 60;
const EVENT_LIST_OUTPUT: u32 = 63;
const UNIT_PROTOCOL: u32 = 64;
const HOST_PROTOCOL: u32 = 65;
const INSTRUMENT_COUNT: u32 = 1000;
/// A private property through which a view finds its plugin in the same process.
pub(super) const INSTANCE: u32 = 0x5359_5250;

const USER_PRESET: i32 = -1;

const HAS_GROUP: u32 = 1 << 20;
const HAS_TEXT: u32 = 1 << 21;
const IS_FINE: u32 = 1 << 23;
const IS_NOT_REAL_TIME: u32 = 1 << 24;
const CAN_RAMP: u32 = 1 << 25;
const HAS_FULL_NAME: u32 = 1 << 27;
const IS_READABLE: u32 = 1 << 30;
const IS_WRITABLE: u32 = 1 << 31;

const CUSTOM_UNIT: u32 = 26;

struct ParamNames {
    name: CFRetained<CFString>,
    unit: CFRetained<CFString>,
    /// The number of the group, or 0.
    group: u32,
}

/// Text that the host reads without taking ownership.
pub(super) struct Names {
    params: Vec<ParamNames>,
    groups: Vec<String>,
}

impl Names {
    pub(super) fn new(params: &ParamStore) -> Self {
        let mut groups: Vec<String> = Vec::new();
        let names = (0..params.len()).map(|index| {
            let spec = params.spec(index);
            let position = groups.iter().position(|group| *group == spec.group);
            let group = if spec.group.is_empty() {
                0
            } else {
                position.unwrap_or_else(|| {
                    groups.push(spec.group.clone());
                    groups.len() - 1
                }) as u32
                    + 1
            };
            ParamNames {
                name: CFString::from_str(&spec.name),
                unit: CFString::from_str(&spec.unit),
                group,
            }
        });
        Self {
            params: names.collect(),
            groups,
        }
    }
}

fn unit(spec: &ParamSpec) -> u32 {
    match (&spec.kind, spec.unit.as_str()) {
        (ParamKind::Bool, _) => 2,
        (ParamKind::Choice(_), _) | (ParamKind::Int { .. }, "") => 1,
        (_, "") => 0,
        (_, "%") => 3,
        (_, "s") => 4,
        (_, "Hz") => 8,
        (_, "dB") => 13,
        (_, "ms") => 24,
        _ => CUSTOM_UNIT,
    }
}

fn parameter_info(params: &ParamStore, names: &Names, index: usize) -> ParameterInfo {
    let (spec, names) = (params.spec(index), &names.params[index]);
    let (min, max) = spec.range();
    let mut name = [0; 52];
    for (target, byte) in name[..51].iter_mut().zip(spec.name.bytes()) {
        *target = if byte.is_ascii() {
            byte as c_char
        } else {
            b'?' as c_char
        };
    }
    let mut flags = IS_READABLE | IS_WRITABLE | HAS_FULL_NAME | HAS_TEXT;
    if names.group > 0 {
        flags |= HAS_GROUP;
    }
    if !spec.is_stepped() {
        flags |= IS_FINE;
    }
    if !spec.automatable {
        flags |= IS_NOT_REAL_TIME;
    } else if !spec.is_stepped() {
        flags |= CAN_RAMP;
    }
    let unit = unit(spec);
    ParameterInfo {
        name,
        unit_name: if unit == CUSTOM_UNIT {
            ptr::from_ref(&*names.unit)
        } else {
            ptr::null()
        },
        group: names.group,
        full_name: ptr::from_ref(&*names.name),
        unit,
        min: min as f32,
        max: max as f32,
        default: spec.default as f32,
        flags,
    }
}

/// Gives a new reference to the host.
fn given<T: ?Sized + Type>(value: CFRetained<T>) -> *const T {
    CFRetained::into_raw(value).as_ptr()
}

fn text(value: &str) -> *const CFString {
    given(CFString::from_str(value))
}

fn number(value: u32) -> CFRetained<CFNumber> {
    CFNumber::new_i32(i32::from_ne_bytes(value.to_ne_bytes()))
}

/// Writes a property into the memory of the host.
struct Target {
    data: *mut c_void,
    size: *mut u32,
}

impl Target {
    fn put_all<T: Copy>(&self, values: &[T]) -> Result<(), Status> {
        let size = size_of_val(values);
        // SAFETY: the host passes the size of its memory, which `get` checked to be there.
        unsafe {
            if (*self.size as usize) < size {
                return Err(INVALID_VALUE);
            }
            ptr::copy_nonoverlapping(values.as_ptr().cast::<u8>(), self.data.cast(), size);
            *self.size = size as u32;
        }
        Ok(())
    }

    fn put<T: Copy>(&self, value: T) -> Result<(), Status> {
        self.put_all(&[value])
    }

    /// Changes a request that the host wrote into the same memory.
    fn answer<T: Copy>(
        &self,
        answer: impl FnOnce(&mut T) -> Result<(), Status>,
    ) -> Result<(), Status> {
        // SAFETY: as in `put_all`, and `T` is a plain struct that any host value fits.
        let mut value = unsafe {
            if (*self.size as usize) < size_of::<T>() {
                return Err(INVALID_VALUE);
            }
            self.data.cast::<T>().read_unaligned()
        };
        answer(&mut value)?;
        self.put(value)
    }
}

/// # Safety
///
/// `data` must be null or hold `size` bytes, and `T` must be a plain struct of Audio Units.
unsafe fn take<T: Copy>(data: *const c_void, size: u32) -> Result<T, Status> {
    if data.is_null() || (size as usize) < size_of::<T>() {
        return Err(INVALID_VALUE);
    }
    // SAFETY: there are enough bytes, and the caller promises that they fit.
    Ok(unsafe { data.cast::<T>().read_unaligned() })
}

impl<P: Plugin> Instance<P> {
    fn listed_params(&self) -> impl Iterator<Item = usize> {
        (0..self.params.len()).filter(|index| !self.params.spec(*index).hidden)
    }

    fn bypass(&self) -> Option<usize> {
        (0..self.params.len()).find(|index| self.params.spec(*index).bypass)
    }

    fn channel_infos(&self) -> Vec<ChannelInfo> {
        let mut infos: Vec<ChannelInfo> = Vec::new();
        for layout in self.descriptor.layouts() {
            let [inputs, outputs] =
                [layout.input, layout.output].map(|channels| channels.channels() as i16);
            let outputs = if outputs == 0 { 2 } else { outputs };
            if !infos
                .iter()
                .any(|info| (info.inputs, info.outputs) == (inputs, outputs))
            {
                infos.push(ChannelInfo { inputs, outputs });
            }
        }
        infos
    }

    fn element_name(&self, scope: u32, element: u32) -> Result<&'static str, Status> {
        Ok(match self.bus(scope, element)? {
            Bus::Input => "Input",
            Bus::Sidechain => "Sidechain",
            Bus::Output => "Output",
        })
    }

    /// The size of a property and whether the host can set it.
    fn describe(&self, property: u32, scope: u32, element: u32) -> Result<(usize, bool), Status> {
        const POINTER: usize = size_of::<*const c_void>();
        let global = |size: usize, is_writable: bool| match (scope, element) {
            (GLOBAL, 0) => Ok((size, is_writable)),
            (GLOBAL, _) => Err(INVALID_ELEMENT),
            _ => Err(INVALID_SCOPE),
        };
        let of_param = |size: usize| match scope {
            GLOBAL => Ok((size, false)),
            _ => Err(INVALID_SCOPE),
        };
        let of_bus = |size: usize| self.bus(scope, element).map(|_| (size, true));
        let of_input = |size: usize| match scope {
            INPUT => of_bus(size),
            _ => Err(INVALID_SCOPE),
        };
        match property {
            STATE => global(POINTER, true),
            CONNECTION => of_input(size_of::<Connection>()),
            RENDER_CALLBACK => of_input(size_of::<RenderCallbackInfo>()),
            SAMPLE_RATE => of_bus(size_of::<f64>()),
            STREAM_FORMAT => of_bus(size_of::<StreamFormat>()),
            PARAMETER_LIST => match scope {
                GLOBAL => Ok((self.listed_params().count() * size_of::<u32>(), false)),
                _ => Ok((0, false)),
            },
            PARAMETER_INFO => of_param(size_of::<ParameterInfo>()),
            PARAMETER_CHOICES => {
                let index = self
                    .params
                    .index_of_host_id(element)
                    .ok_or(INVALID_PROPERTY)?;
                match self.params.spec(index).kind {
                    ParamKind::Choice(_) => of_param(POINTER),
                    _ => Err(INVALID_PROPERTY),
                }
            }
            TEXT_FROM_VALUE => of_param(size_of::<TextFromValue>()),
            VALUE_FROM_TEXT => of_param(size_of::<ValueFromText>()),
            GROUP_NAME => of_param(size_of::<NameInfo>()),
            ELEMENT_COUNT => match scope {
                GLOBAL | INPUT | OUTPUT => Ok((size_of::<u32>(), false)),
                _ => Err(INVALID_SCOPE),
            },
            ELEMENT_NAME => self.element_name(scope, element).map(|_| (POINTER, false)),
            LATENCY | TAIL => global(size_of::<f64>(), false),
            SUPPORTED_CHANNELS => {
                global(self.channel_infos().len() * size_of::<ChannelInfo>(), false)
            }
            MAX_FRAMES | OFFLINE => global(size_of::<u32>(), true),
            RENDER_CONTEXT_OBSERVER => global(size_of::<Observer>(), false),
            LAST_ERROR => global(size_of::<Status>(), false),
            BYPASS if self.bypass().is_some() => global(size_of::<u32>(), true),
            HOST_CALLBACKS => global(size_of::<HostCallbacks>(), true),
            PRESET => global(size_of::<PresetInfo>(), true),
            #[cfg(target_os = "macos")]
            COCOA_VIEW if view::exists(self) => global(size_of::<ViewInfo>(), false),
            MIDI_OUTPUT_NAMES if self.descriptor.midi_output => global(POINTER, false),
            MIDI_OUTPUT if self.descriptor.midi_output => global(size_of::<MidiOutput>(), true),
            EVENT_LIST_OUTPUT if self.descriptor.midi_output => {
                global(size_of::<*mut EventBlock>(), true)
            }
            UNIT_PROTOCOL if self.descriptor.midi_input => global(size_of::<i32>(), false),
            HOST_PROTOCOL if self.descriptor.midi_output => global(size_of::<i32>(), true),
            SUPPORTS_MPE if self.descriptor.voices > 0 => global(size_of::<u32>(), false),
            INSTRUMENT_COUNT
                if self.descriptor.kind
                    == syrup_audio_processors_headless::PluginKind::Instrument =>
            {
                global(size_of::<u32>(), false)
            }
            INSTANCE => global(size_of::<view::Found>(), false),
            _ => Err(INVALID_PROPERTY),
        }
    }

    fn state(&self) -> CFRetained<CFDictionary> {
        let extra = contain(Vec::new(), || self.with_main(|plugin| plugin.save_extra()));
        let data = CFData::from_bytes(&save_state(&self.params, &extra));
        let [version, kind, subtype, manufacturer] = [
            0,
            self.description.kind,
            self.description.subtype,
            self.description.manufacturer,
        ]
        .map(number);
        let keys =
            ["version", "type", "subtype", "manufacturer", "name", "data"].map(CFString::from_str);
        let preset = self.preset.borrow();
        let values: [&CFType; 6] = [&version, &kind, &subtype, &manufacturer, &preset, &data];
        let state = CFDictionary::<CFString, CFType>::from_slices(
            &keys.each_ref().map(|key| &**key),
            &values,
        );
        // SAFETY: this only forgets what the dictionary holds.
        unsafe { CFRetained::cast_unchecked(state) }
    }

    fn set_state(&self, state: &CFDictionary) -> Result<(), Status> {
        // SAFETY: property lists have text as keys, and all values are objects.
        let state = unsafe { &*ptr::from_ref(state).cast::<CFDictionary<CFString, CFType>>() };
        let find = |key: &str| state.get(&CFString::from_str(key));
        let is_ours = [
            ("type", self.description.kind),
            ("subtype", self.description.subtype),
            ("manufacturer", self.description.manufacturer),
        ]
        .into_iter()
        .all(|(key, wanted)| {
            let found = find(key).and_then(|value| value.downcast::<CFNumber>().ok());
            found
                .and_then(|found| found.as_i64())
                .map(|found| found as u32)
                == Some(wanted)
        });
        let data = find("data").and_then(|value| value.downcast::<CFData>().ok());
        let Some(data) = data.filter(|_| is_ours) else {
            return Err(INVALID_VALUE);
        };
        let data = data.to_vec();
        let extra = load_state(&self.params, &data).map_err(|error| {
            eprintln!("SYRUP cannot read the plugin state: {error}");
            INVALID_VALUE
        })?;
        if let Err(error) = self.with_main(|plugin| plugin.load_extra(extra)) {
            eprintln!("SYRUP plugin could not load its state: {error}");
            return Err(INVALID_VALUE);
        }
        if let Some(name) = find("name").and_then(|name| name.downcast::<CFString>().ok()) {
            self.preset.replace(name);
        }
        self.follow_restart();
        self.changed(PRESET, GLOBAL, 0);
        Ok(())
    }

    fn get(&self, property: u32, scope: u32, element: u32, target: &Target) -> Result<(), Status> {
        let param = |id: u32| self.params.index_of_host_id(id).ok_or(INVALID_PARAMETER);
        match property {
            STATE => target.put(given(self.state())),
            SAMPLE_RATE => target.put(self.format(self.bus(scope, element)?).sample_rate),
            STREAM_FORMAT => target.put(self.format(self.bus(scope, element)?)),
            PARAMETER_LIST if scope == GLOBAL => {
                let ids = self.listed_params().map(|index| self.params.host_id(index));
                target.put_all(&ids.collect::<Vec<_>>())
            }
            PARAMETER_LIST => target.put_all::<u32>(&[]),
            PARAMETER_INFO => {
                target.put(parameter_info(&self.params, &self.names, param(element)?))
            }
            PARAMETER_CHOICES => {
                let ParamKind::Choice(choices) = &self.params.spec(param(element)?).kind else {
                    return Err(INVALID_PROPERTY);
                };
                let choices: Vec<_> = choices
                    .iter()
                    .map(|choice| CFString::from_str(choice))
                    .collect();
                target.put(given(CFArray::from_retained_objects(&choices)))
            }
            TEXT_FROM_VALUE => target.answer(|request: &mut TextFromValue| {
                let index = param(request.id)?;
                // SAFETY: the host passes null or a value.
                let value = unsafe { request.value.as_ref() };
                let value = value.map_or_else(|| self.params.get(index), |value| f64::from(*value));
                request.text = text(&self.params.spec(index).to_text(value));
                Ok(())
            }),
            VALUE_FROM_TEXT => target.answer(|request: &mut ValueFromText| {
                let index = param(request.id)?;
                // SAFETY: the host passes null or a string.
                let typed = unsafe { request.text.as_ref() }.ok_or(INVALID_VALUE)?;
                let value = self.params.spec(index).from_text(&typed.to_string());
                request.value = value.ok_or(INVALID_VALUE)? as f32;
                Ok(())
            }),
            GROUP_NAME => target.answer(|request: &mut NameInfo| {
                let group = (request.id as usize).checked_sub(1);
                let group = group.and_then(|group| self.names.groups.get(group));
                request.name = text(group.ok_or(INVALID_PROPERTY)?);
                Ok(())
            }),
            ELEMENT_COUNT => target.put(match scope {
                INPUT => self.input_count(),
                _ => 1,
            }),
            ELEMENT_NAME => target.put(text(self.element_name(scope, element)?)),
            LATENCY => {
                let frames = f64::from(self.latency.load(Ordering::Relaxed));
                target.put(frames / self.format(Bus::Output).sample_rate)
            }
            TAIL => target.put(match self.tail.get() {
                Tail::None => 0.0,
                Tail::Frames(frames) => f64::from(frames) / self.format(Bus::Output).sample_rate,
                Tail::Infinite => f64::INFINITY,
            }),
            SUPPORTED_CHANNELS => target.put_all(&self.channel_infos()),
            MAX_FRAMES => target.put(self.max_frames.get()),
            OFFLINE => target.put(self.is_offline.get()),
            LAST_ERROR => target.put(self.last_error.swap(OK, Ordering::Relaxed)),
            BYPASS => {
                let index = self.bypass().ok_or(INVALID_PROPERTY)?;
                target.put(u32::from(self.params.get(index) >= 0.5))
            }
            PRESET => {
                let name = self.preset.borrow().clone();
                target.put(PresetInfo {
                    number: USER_PRESET,
                    name: given(name),
                })
            }
            #[cfg(target_os = "macos")]
            COCOA_VIEW => target.put(super::cocoa::info::<P>().ok_or(INVALID_PROPERTY)?),
            MIDI_OUTPUT_NAMES => {
                let names = [CFString::from_str("MIDI Output")];
                target.put(given(CFArray::from_retained_objects(&names)))
            }
            RENDER_CONTEXT_OBSERVER => target.put(self.context.observer()),
            UNIT_PROTOCOL => target.put(MIDI_2),
            HOST_PROTOCOL => target.put(self.audio()?.host_protocol),
            SUPPORTS_MPE => target.put(1_u32),
            INSTRUMENT_COUNT => target.put(0_u32),
            INSTANCE => target.put(view::Found::new(self)),
            _ => Err(INVALID_PROPERTY),
        }
    }

    fn set_source(&self, element: u32, source: Source) -> Result<(), Status> {
        let bus = self.bus(INPUT, element)?;
        self.audio()?.inputs[usize::from(bus == Bus::Sidechain)].source = source;
        Ok(())
    }

    /// # Safety
    ///
    /// `data` must be null or hold `size` bytes of what Audio Units define for this property.
    unsafe fn set(
        &self,
        (property, scope, element): (u32, u32, u32),
        data: *const c_void,
        size: u32,
    ) -> Result<(), Status> {
        // SAFETY: each type below is the one that Audio Units define for its property, and the
        // objects are live or null.
        unsafe {
            match property {
                STATE => {
                    let state = take::<*const CFType>(data, size)?;
                    let state = state.as_ref().and_then(|state| state.downcast_ref());
                    self.set_state(state.ok_or(INVALID_VALUE)?)?;
                }
                CONNECTION => {
                    let connection = take::<Connection>(data, size)?;
                    let is_connected = !connection.unit.is_null();
                    self.set_source(
                        element,
                        if is_connected {
                            Source::Unit(connection)
                        } else {
                            Source::Nothing
                        },
                    )?;
                }
                RENDER_CALLBACK => {
                    let callback = take::<RenderCallbackInfo>(data, size)?;
                    let is_connected = callback.callback.is_some();
                    self.set_source(
                        element,
                        if is_connected {
                            Source::Callback(callback)
                        } else {
                            Source::Nothing
                        },
                    )?;
                }
                SAMPLE_RATE => {
                    let sample_rate = take::<f64>(data, size)?;
                    let bus = self.bus(scope, element)?;
                    let format = self.format(bus);
                    self.set_format(
                        bus,
                        StreamFormat {
                            sample_rate,
                            ..format
                        },
                    )?;
                }
                STREAM_FORMAT => {
                    let format = take::<StreamFormat>(data, size)?;
                    self.set_format(self.bus(scope, element)?, format)?;
                }
                MAX_FRAMES => self.set_max_frames(take(data, size)?)?,
                OFFLINE => self.is_offline.set(take(data, size)?),
                BYPASS => {
                    let is_bypassed = take::<u32>(data, size)? != 0;
                    let index = self.bypass().ok_or(INVALID_PROPERTY)?;
                    self.params.set(index, f64::from(u8::from(is_bypassed)));
                }
                HOST_CALLBACKS => {
                    let mut callbacks = HostCallbacks {
                        user: ptr::null_mut(),
                        beat_and_tempo: None,
                        musical_time: None,
                        transport: None,
                        transport_and_recording: None,
                    };
                    if data.is_null() {
                        return Err(INVALID_VALUE);
                    }
                    let length = (size as usize).min(size_of::<HostCallbacks>());
                    ptr::copy_nonoverlapping(
                        data.cast::<u8>(),
                        (&raw mut callbacks).cast(),
                        length,
                    );
                    self.audio()?.callbacks = Some(callbacks);
                }
                PRESET => {
                    let preset = take::<PresetInfo>(data, size)?;
                    let name = NonNull::new(preset.name.cast_mut()).ok_or(INVALID_VALUE)?;
                    if preset.number >= 0 {
                        return Err(INVALID_VALUE);
                    }
                    self.preset.replace(CFRetained::retain(name));
                }
                MIDI_OUTPUT => {
                    let output = take::<MidiOutput>(data, size)?;
                    self.audio()?.midi_output = output.callback.is_some().then_some(output);
                }
                EVENT_LIST_OUTPUT => {
                    let block = take::<*mut EventBlock>(data, size)?;
                    self.audio()?.event_output = EventOutput::new(block);
                }
                HOST_PROTOCOL => {
                    let protocol = take::<i32>(data, size)?;
                    if !matches!(protocol, MIDI_1 | MIDI_2) {
                        return Err(INVALID_VALUE);
                    }
                    self.audio()?.host_protocol = protocol;
                }
                _ => return Err(NOT_WRITABLE),
            }
        }
        self.changed(property, scope, element);
        if property == SAMPLE_RATE {
            self.changed(STREAM_FORMAT, scope, element);
        } else if property == STREAM_FORMAT {
            self.changed(SAMPLE_RATE, scope, element);
        }
        Ok(())
    }
}

pub(super) unsafe extern "C" fn info<P: Plugin>(
    this: *mut c_void,
    property: u32,
    scope: u32,
    element: u32,
    size: *mut u32,
    writable: *mut u8,
) -> Status {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    contain(INVALID_PROPERTY, || {
        let (bytes, is_writable) = match instance.describe(property, scope, element) {
            Ok(description) => description,
            Err(status) => return status,
        };
        // SAFETY: the host passes null or places for the two results.
        unsafe {
            if let Some(size) = size.as_mut() {
                *size = bytes as u32;
            }
            if let Some(writable) = writable.as_mut() {
                *writable = u8::from(is_writable);
            }
        }
        OK
    })
}

pub(super) unsafe extern "C" fn get<P: Plugin>(
    this: *mut c_void,
    property: u32,
    scope: u32,
    element: u32,
    data: *mut c_void,
    size: *mut u32,
) -> Status {
    if size.is_null() {
        return BAD_PARAMETER;
    }
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    contain(INVALID_PROPERTY, || {
        let bytes = match instance.describe(property, scope, element) {
            Ok((bytes, _)) => bytes,
            Err(status) => return status,
        };
        if data.is_null() {
            // SAFETY: the size is not null.
            unsafe { *size = bytes as u32 };
            return OK;
        }
        status(instance.get(property, scope, element, &Target { data, size }))
    })
}

pub(super) unsafe extern "C" fn set<P: Plugin>(
    this: *mut c_void,
    property: u32,
    scope: u32,
    element: u32,
    data: *const c_void,
    size: u32,
) -> Status {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    contain(INVALID_VALUE, || {
        if let Err(status) = instance.describe(property, scope, element) {
            return status;
        }
        // SAFETY: the host passes the data that Audio Units define for the property.
        status(unsafe { instance.set((property, scope, element), data, size) })
    })
}
