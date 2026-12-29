use std::cell::{Cell, UnsafeCell};
use std::ffi::{CStr, c_char};
use std::ptr;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use syrup_audio_basics::ChannelSet;
use syrup_audio_processors_headless::{
    AudioProcessor, BusLayout, ParamKind, ParamStore, Plugin, PluginDescriptor,
    ProcessSetup as Setup, Tail, load_state, save_state,
};
use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{Class, ComPtr, ComRef, ComWrapper};

use super::events;
use super::view::{Handler, View, follow_restart};
use crate::editor::Session;
use crate::ports::PortChannels;
use crate::render::{HostSample, Incoming, Ports, Renderer, contain};

const EVENT_CAPACITY: usize = 8192;
const MAX_STATE_BYTES: usize = 1 << 30;

struct Audio<A> {
    renderer: Renderer<A>,
    queue: Vec<(u32, u32, Incoming<'static>)>,
}

/// A plugin instance: the VST3 component and its controller in one object.
pub(super) struct Component<P: Plugin> {
    descriptor: PluginDescriptor,
    layout: Cell<BusLayout>,
    params: ParamStore,
    groups: Vec<String>,
    main: UnsafeCell<P>,
    audio: UnsafeCell<Audio<P::Processor>>,
    setup: Cell<(f64, usize)>,
    is_double: Cell<bool>,
    handler: Handler,
    latency: AtomicU32,
    tail: AtomicU32,
}

impl<P: Plugin> Class for Component<P> {
    type Interfaces = (
        IComponent,
        IAudioProcessor,
        IProcessContextRequirements,
        IEditController,
        IMidiMapping,
        INoteExpressionController,
        INoteExpressionPhysicalUIMapping,
        IUnitInfo,
    );
}

pub(super) fn write_utf16(target: &mut [TChar], text: &str) {
    target.fill(0);
    let capacity = target.len() - 1;
    let mut used = 0;
    let mut units = [0; 2];
    for character in text.chars() {
        let encoded = character.encode_utf16(&mut units);
        if used + encoded.len() > capacity {
            break;
        }
        for unit in encoded.iter() {
            target[used] = *unit as TChar;
            used += 1;
        }
    }
}

/// # Safety
///
/// `text` must point to characters that end in a zero.
unsafe fn read_utf16(text: *const TChar) -> String {
    let mut units = Vec::new();
    // SAFETY: the caller promises a closing zero, where this stops.
    unsafe {
        while units.len() < 1024 && *text.add(units.len()) != 0 {
            units.push(*text.add(units.len()) as u16);
        }
    }
    String::from_utf16_lossy(&units)
}

fn read_all(stream: ComRef<'_, IBStream>) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let mut count = 0;
        // SAFETY: the pointer and length describe `chunk`.
        let result =
            unsafe { stream.read(chunk.as_mut_ptr().cast(), chunk.len() as i32, &mut count) };
        let count = usize::try_from(count).ok()?.min(chunk.len());
        if count == 0 {
            return Some(bytes);
        }
        if result != kResultOk || bytes.len() + count > MAX_STATE_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
}

fn write_all(stream: ComRef<'_, IBStream>, bytes: &[u8]) -> bool {
    let mut rest = bytes;
    while !rest.is_empty() {
        let part = &rest[..rest.len().min(1 << 20)];
        let mut count = 0;
        // SAFETY: the pointer and length describe `part`, which the host only reads.
        let result = unsafe {
            stream.write(
                part.as_ptr().cast_mut().cast(),
                part.len() as i32,
                &mut count,
            )
        };
        match usize::try_from(count) {
            Ok(count) if result == kResultOk && count > 0 && count <= part.len() => {
                rest = &rest[count..];
            }
            _ => return false,
        }
    }
    true
}

fn arrangement(channels: ChannelSet) -> SpeakerArrangement {
    match channels {
        ChannelSet::Mono => SpeakerArr::kMono,
        ChannelSet::Stereo => SpeakerArr::kStereo,
        ChannelSet::Speakers(set) => set.mask(),
        ChannelSet::Ambisonic(0) => vst3::Steinberg::Vst::kSpeakerACN0,
        ChannelSet::Ambisonic(1) => SpeakerArr::kAmbi1stOrderACN,
        ChannelSet::Ambisonic(2) => SpeakerArr::kAmbi2cdOrderACN,
        ChannelSet::Ambisonic(3) => SpeakerArr::kAmbi3rdOrderACN,
        ChannelSet::Ambisonic(4) => SpeakerArr::kAmbi4thOrderACN,
        ChannelSet::Ambisonic(5) => SpeakerArr::kAmbi5thOrderACN,
        ChannelSet::Ambisonic(6) => SpeakerArr::kAmbi6thOrderACN,
        ChannelSet::Ambisonic(7) => SpeakerArr::kAmbi7thOrderACN,
        ChannelSet::Discrete(count) => {
            (0..u32::from(count).min(64)).fold(0, |all, bit| all | 1 << bit)
        }
        _ => SpeakerArr::kEmpty,
    }
}

const fn truth(value: bool) -> tresult {
    if value { kResultOk } else { kResultFalse }
}

impl<P: Plugin> Component<P> {
    pub(super) fn create() -> Option<ComPtr<FUnknown>> {
        let params = match ParamStore::new(P::params()) {
            Ok(params) => params,
            Err(error) => {
                eprintln!("SYRUP cannot create the plugin: {error}");
                return None;
            }
        };
        let mut groups: Vec<String> = Vec::new();
        for index in 0..params.len() {
            let group = &params.spec(index).group;
            if !group.is_empty() && !groups.contains(group) {
                groups.push(group.clone());
            }
        }
        let mut plugin = P::new(&params);
        let processor = plugin.processor(&params);
        let descriptor = P::descriptor();
        let renderer = Renderer::new(processor, &descriptor, &params);
        ComWrapper::new(Self {
            layout: Cell::new(descriptor.layout),
            descriptor,
            params,
            groups,
            main: UnsafeCell::new(plugin),
            audio: UnsafeCell::new(Audio {
                renderer,
                queue: Vec::with_capacity(EVENT_CAPACITY),
            }),
            setup: Cell::new((44100.0, 1024)),
            is_double: Cell::new(false),
            handler: Handler::default(),
            latency: AtomicU32::new(0),
            tail: AtomicU32::new(0),
        })
        .to_com_ptr::<FUnknown>()
    }

    fn buses(
        &self,
        media: MediaType,
        direction: BusDirection,
    ) -> Vec<(ChannelSet, &'static str, bool)> {
        let is_input = direction == BusDirections_::kInput as BusDirection;
        if media == MediaTypes_::kEvent as MediaType {
            return match (
                is_input,
                self.descriptor.midi_input,
                self.descriptor.midi_output,
            ) {
                (true, true, _) => vec![(ChannelSet::Discrete(16), "Notes In", true)],
                (false, _, true) => vec![(ChannelSet::Discrete(16), "Notes Out", true)],
                _ => Vec::new(),
            };
        }
        Self::audio_buses(self.layout.get(), is_input)
    }

    fn audio_buses(layout: BusLayout, is_input: bool) -> Vec<(ChannelSet, &'static str, bool)> {
        let all = if is_input {
            [
                (layout.input, "Input", true),
                (layout.sidechain, "Sidechain", false),
            ]
        } else {
            [
                (layout.output, "Output", true),
                (ChannelSet::Disabled, "", false),
            ]
        };
        all.into_iter().filter(|bus| bus.0.channels() > 0).collect()
    }

    fn index_of(&self, id: ParamID) -> Option<usize> {
        self.params.index_of_host_id(id)
    }

    fn unit_of(&self, group: &str) -> UnitID {
        self.groups
            .iter()
            .position(|other| other == group)
            .map_or(kRootUnitId, |index| index as UnitID + 1)
    }

    fn start(&self) -> bool {
        let (sample_rate, max_frames) = self.setup.get();
        // SAFETY: the host starts a plugin while it is not processing.
        let renderer = unsafe { &mut (*self.audio.get()).renderer };
        let setup = Setup {
            sample_rate,
            max_frames,
            layout: self.layout.get(),
        };
        if let Err(error) = renderer.prepare(&setup, self.is_double.get()) {
            eprintln!("SYRUP plugin could not start: {error}");
            return false;
        }
        self.tail.store(
            match renderer.processor().tail() {
                Tail::None => kNoTail,
                Tail::Frames(frames) => frames.min(kInfiniteTail - 1),
                Tail::Infinite => kInfiniteTail,
            },
            Ordering::Relaxed,
        );
        let latency = renderer.processor().latency();
        if self.latency.swap(latency, Ordering::Relaxed) != latency {
            let handler = self.handler.borrow().clone();
            if let Some(handler) = handler {
                // SAFETY: the handler is a live host object.
                unsafe { handler.restartComponent(RestartFlags_::kLatencyChanged as i32) };
            }
        }
        true
    }
}

impl<P: Plugin> IPluginBaseTrait for Component<P> {
    unsafe fn initialize(&self, _context: *mut FUnknown) -> tresult {
        kResultOk
    }

    unsafe fn terminate(&self) -> tresult {
        self.handler.take();
        kResultOk
    }
}

impl<P: Plugin> IComponentTrait for Component<P> {
    unsafe fn getControllerClassId(&self, _class: *mut TUID) -> tresult {
        kNotImplemented
    }

    unsafe fn setIoMode(&self, _mode: IoMode) -> tresult {
        kResultOk
    }

    unsafe fn getBusCount(&self, media: MediaType, direction: BusDirection) -> i32 {
        self.buses(media, direction).len() as i32
    }

    unsafe fn getBusInfo(
        &self,
        media: MediaType,
        direction: BusDirection,
        index: i32,
        info: *mut BusInfo,
    ) -> tresult {
        let buses = self.buses(media, direction);
        let bus = usize::try_from(index)
            .ok()
            .and_then(|index| buses.get(index));
        // SAFETY: the host passes null or space for one struct.
        let (Some(&(channels, name, is_main)), Some(info)) = (bus, unsafe { info.as_mut() }) else {
            return kInvalidArgument;
        };
        info.mediaType = media;
        info.direction = direction;
        info.channelCount = channels.channels() as i32;
        write_utf16(&mut info.name, name);
        info.busType = if is_main {
            BusTypes_::kMain
        } else {
            BusTypes_::kAux
        } as BusType;
        info.flags = if is_main {
            BusInfo_::BusFlags_::kDefaultActive as u32
        } else {
            0
        };
        kResultOk
    }

    unsafe fn getRoutingInfo(
        &self,
        _input: *mut RoutingInfo,
        _output: *mut RoutingInfo,
    ) -> tresult {
        kNotImplemented
    }

    unsafe fn activateBus(
        &self,
        media: MediaType,
        direction: BusDirection,
        index: i32,
        _state: TBool,
    ) -> tresult {
        let count = self.buses(media, direction).len();
        let valid = usize::try_from(index).is_ok_and(|index| index < count);
        if valid { kResultOk } else { kInvalidArgument }
    }

    unsafe fn setActive(&self, state: TBool) -> tresult {
        if state == 0 {
            // SAFETY: the host never calls this during `process`.
            unsafe { &mut *self.audio.get() }.renderer.release();
            return kResultOk;
        }
        truth(contain(false, || self.start()))
    }

    unsafe fn setState(&self, state: *mut IBStream) -> tresult {
        // SAFETY: the host passes null or a valid stream.
        let Some(stream) = (unsafe { ComRef::from_raw(state) }) else {
            return kInvalidArgument;
        };
        truth(contain(false, || {
            let Some(bytes) = read_all(stream) else {
                return false;
            };
            let result = load_state(&self.params, &bytes)
                .map_err(Into::into)
                // SAFETY: the host loads state on the main thread only.
                .and_then(|extra| unsafe { &mut *self.main.get() }.load_extra(extra));
            if let Err(error) = &result {
                eprintln!("SYRUP could not load plugin state: {error}");
            }
            follow_restart(&self.params, &self.handler);
            result.is_ok()
        }))
    }

    unsafe fn getState(&self, state: *mut IBStream) -> tresult {
        // SAFETY: the host passes null or a valid stream.
        let Some(stream) = (unsafe { ComRef::from_raw(state) }) else {
            return kInvalidArgument;
        };
        truth(contain(false, || {
            // SAFETY: the host saves state on the main thread only.
            let extra = unsafe { &*self.main.get() }.save_extra();
            write_all(stream, &save_state(&self.params, &extra))
        }))
    }
}

impl<P: Plugin> IAudioProcessorTrait for Component<P> {
    unsafe fn setBusArrangements(
        &self,
        inputs: *mut SpeakerArrangement,
        input_count: i32,
        outputs: *mut SpeakerArrangement,
        output_count: i32,
    ) -> tresult {
        let matches = |wanted: *mut SpeakerArrangement, count: i32, layout, is_input| {
            let buses = Self::audio_buses(layout, is_input);
            usize::try_from(count) == Ok(buses.len())
                && buses.iter().enumerate().all(|(index, bus)| {
                    // SAFETY: the host lists `count` arrangements.
                    !wanted.is_null() && unsafe { *wanted.add(index) } == arrangement(bus.0)
                })
        };
        let found = std::iter::once(self.layout.get())
            .chain(self.descriptor.layouts())
            .find(|layout| {
                matches(inputs, input_count, *layout, true)
                    && matches(outputs, output_count, *layout, false)
            });
        if let Some(layout) = found {
            self.layout.set(layout);
        }
        truth(found.is_some())
    }

    unsafe fn getBusArrangement(
        &self,
        direction: BusDirection,
        index: i32,
        target: *mut SpeakerArrangement,
    ) -> tresult {
        let buses = self.buses(MediaTypes_::kAudio as MediaType, direction);
        let bus = usize::try_from(index)
            .ok()
            .and_then(|index| buses.get(index));
        // SAFETY: the host passes null or space for one value.
        let (Some(bus), Some(target)) = (bus, unsafe { target.as_mut() }) else {
            return kInvalidArgument;
        };
        *target = arrangement(bus.0);
        kResultOk
    }

    unsafe fn canProcessSampleSize(&self, size: i32) -> tresult {
        truth(
            size == SymbolicSampleSizes_::kSample32 as i32
                || size == SymbolicSampleSizes_::kSample64 as i32,
        )
    }

    unsafe fn getLatencySamples(&self) -> u32 {
        self.latency.load(Ordering::Relaxed)
    }

    unsafe fn setupProcessing(&self, setup: *mut ProcessSetup) -> tresult {
        // SAFETY: the host passes null or a valid struct.
        let Some(setup) = (unsafe { setup.as_ref() }) else {
            return kInvalidArgument;
        };
        let Ok(max_frames) = usize::try_from(setup.maxSamplesPerBlock) else {
            return kInvalidArgument;
        };
        let is_double = setup.symbolicSampleSize == SymbolicSampleSizes_::kSample64 as i32;
        let is_known =
            is_double || setup.symbolicSampleSize == SymbolicSampleSizes_::kSample32 as i32;
        if !is_known || setup.sampleRate <= 0.0 {
            return kResultFalse;
        }
        self.is_double.set(is_double);
        self.setup.set((setup.sampleRate, max_frames));
        kResultOk
    }

    unsafe fn setProcessing(&self, state: TBool) -> tresult {
        if state == 0 {
            // SAFETY: the host never calls this during `process`.
            unsafe { &mut *self.audio.get() }.renderer.reset();
        }
        kResultOk
    }

    unsafe fn process(&self, data: *mut ProcessData) -> tresult {
        // SAFETY: the host passes null or a valid block.
        let Some(data) = (unsafe { data.as_ref() }) else {
            return kInvalidArgument;
        };
        // SAFETY: `setupProcessing` agreed on the format, so the union holds it.
        unsafe {
            if self.is_double.get() {
                self.process_as::<f64>(data, |bus| bus.__field0.channelBuffers64)
            } else {
                self.process_as::<f32>(data, |bus| bus.__field0.channelBuffers32)
            }
        }
    }

    unsafe fn getTailSamples(&self) -> u32 {
        self.tail.load(Ordering::Relaxed)
    }
}

impl<P: Plugin> Component<P> {
    /// # Safety
    ///
    /// The host must be in its call to `process`, and `channels` must return the field that it
    /// filled.
    unsafe fn process_as<S: HostSample>(
        &self,
        data: &ProcessData,
        channels: unsafe fn(&AudioBusBuffers) -> *mut *mut S,
    ) -> tresult {
        // SAFETY: the host processes on one thread at a time.
        let audio = unsafe { &mut *self.audio.get() };
        let frames = usize::try_from(data.numSamples).unwrap_or(0);
        let bus = |list: *mut AudioBusBuffers, count: i32, index: usize| {
            if list.is_null() || usize::try_from(count).unwrap_or(0) <= index {
                return None;
            }
            // SAFETY: the host lists `count` buses, each valid for `frames` samples in this call.
            unsafe {
                let bus = &*list.add(index);
                let count = usize::try_from(bus.numChannels).unwrap_or(0);
                PortChannels::new(channels(bus), count, frames)
            }
        };
        let layout = self.layout.get();
        let has_input = layout.input.channels() > 0;
        let input = if has_input {
            bus(data.inputs, data.numInputs, 0)
        } else {
            None
        };
        let sidechain = if layout.sidechain.channels() > 0 {
            bus(data.inputs, data.numInputs, usize::from(has_input))
        } else {
            None
        };
        let sidechain = sidechain.filter(|port| port.count() > 0);
        let output = bus(data.outputs, data.numOutputs, 0);
        let mut output = match output {
            Some(output) => output,
            None if frames == 0 || layout.output.channels() == 0 => PortChannels::empty(frames),
            None => return kInvalidArgument,
        };
        if frames > 0 {
            output.load(input.as_ref());
        }
        events::send_edits(data.outputParameterChanges, &self.params);
        events::collect(data, &self.params, &mut audio.queue);
        audio.renderer.render(
            &self.descriptor.name,
            &self.params,
            frames,
            Ports { output, sidechain },
            events::transport(data.processContext),
            None,
            audio
                .queue
                .iter()
                .map(|&(time, _, incoming)| (time, incoming)),
            |outgoing| events::send_all(data.outputEvents, outgoing),
        );
        if let Some(count) = usize::try_from(data.numOutputs)
            .ok()
            .filter(|_| !data.outputs.is_null())
        {
            for index in 0..count {
                // SAFETY: the host lists `count` output buses that this call may change.
                unsafe { (*data.outputs.add(index)).silenceFlags = 0 };
            }
        }
        kResultOk
    }
}

impl<P: Plugin> IProcessContextRequirementsTrait for Component<P> {
    unsafe fn getProcessContextRequirements(&self) -> u32 {
        events::CONTEXT_NEEDS
    }
}

impl<P: Plugin> IEditControllerTrait for Component<P> {
    unsafe fn setComponentState(&self, _state: *mut IBStream) -> tresult {
        kResultOk
    }

    unsafe fn setState(&self, _state: *mut IBStream) -> tresult {
        kResultOk
    }

    unsafe fn getState(&self, _state: *mut IBStream) -> tresult {
        kResultOk
    }

    unsafe fn getParameterCount(&self) -> i32 {
        let controllers = if self.descriptor.midi_input {
            events::CONTROLLER_PARAMS
        } else {
            0
        };
        self.params.len() as i32 + controllers as i32
    }

    unsafe fn getParameterInfo(&self, index: i32, info: *mut ParameterInfo) -> tresult {
        // SAFETY: the host passes null or space for one struct.
        let (Ok(index), Some(info)) = (usize::try_from(index), unsafe { info.as_mut() }) else {
            return kInvalidArgument;
        };
        // SAFETY: every field is plain data.
        *info = unsafe { std::mem::zeroed() };
        if index >= self.params.len() {
            let controller = (index - self.params.len()) as u32;
            if !self.descriptor.midi_input || controller >= events::CONTROLLER_PARAMS {
                return kInvalidArgument;
            }
            let (channel, number) = (
                controller / events::CONTROLLERS,
                controller % events::CONTROLLERS,
            );
            let name = format!("MIDI Ch {} CC {number}", channel + 1);
            info.id = events::controller_param(channel, number);
            write_utf16(&mut info.title, &name);
            write_utf16(&mut info.shortTitle, &name);
            info.unitId = kRootUnitId;
            info.flags = ParameterInfo_::ParameterFlags_::kIsHidden as i32;
            return kResultOk;
        }
        let spec = self.params.spec(index);
        info.id = self.params.host_id(index);
        write_utf16(&mut info.title, &spec.name);
        write_utf16(&mut info.shortTitle, &spec.name);
        write_utf16(&mut info.units, &spec.unit);
        let (min, max) = spec.range();
        info.stepCount = if spec.is_stepped() {
            (max - min) as i32
        } else {
            0
        };
        info.defaultNormalizedValue = spec.to_normalized(spec.default);
        info.unitId = self.unit_of(&spec.group);
        let mut flags = 0;
        if spec.automatable {
            flags |= ParameterInfo_::ParameterFlags_::kCanAutomate as i32;
        }
        if matches!(spec.kind, ParamKind::Choice(_)) {
            flags |= ParameterInfo_::ParameterFlags_::kIsList as i32;
        }
        if spec.hidden {
            flags |= ParameterInfo_::ParameterFlags_::kIsHidden as i32;
        }
        if spec.bypass {
            flags |= ParameterInfo_::ParameterFlags_::kIsBypass as i32;
        }
        info.flags = flags;
        kResultOk
    }

    unsafe fn getParamStringByValue(
        &self,
        id: ParamID,
        value: ParamValue,
        target: *mut String128,
    ) -> tresult {
        // SAFETY: the host passes null or space for one string.
        let Some(target) = (unsafe { target.as_mut() }) else {
            return kInvalidArgument;
        };
        let text = match self.index_of(id) {
            Some(index) => {
                let spec = self.params.spec(index);
                spec.to_text(spec.from_normalized(value))
            }
            None if events::is_controller(id) => format!("{:.0}", value * 127.0),
            None => return kInvalidArgument,
        };
        write_utf16(target, &text);
        kResultOk
    }

    unsafe fn getParamValueByString(
        &self,
        id: ParamID,
        text: *mut TChar,
        value: *mut ParamValue,
    ) -> tresult {
        if text.is_null() || value.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: the host passes a string that ends in a zero.
        let text = unsafe { read_utf16(text) };
        let parsed = match self.index_of(id) {
            Some(index) => {
                let spec = self.params.spec(index);
                spec.from_text(&text).map(|value| spec.to_normalized(value))
            }
            None if events::is_controller(id) => text
                .trim()
                .parse::<f64>()
                .ok()
                .map(|value| (value / 127.0).clamp(0.0, 1.0)),
            None => return kInvalidArgument,
        };
        let Some(parsed) = parsed else {
            return kResultFalse;
        };
        // SAFETY: the pointer is not null and has space for one value.
        unsafe { *value = parsed };
        kResultOk
    }

    unsafe fn normalizedParamToPlain(&self, id: ParamID, value: ParamValue) -> ParamValue {
        self.index_of(id).map_or(value, |index| {
            self.params.spec(index).from_normalized(value)
        })
    }

    unsafe fn plainParamToNormalized(&self, id: ParamID, value: ParamValue) -> ParamValue {
        self.index_of(id)
            .map_or(value, |index| self.params.spec(index).to_normalized(value))
    }

    unsafe fn getParamNormalized(&self, id: ParamID) -> ParamValue {
        self.index_of(id).map_or(0.0, |index| {
            self.params
                .spec(index)
                .to_normalized(self.params.get(index))
        })
    }

    unsafe fn setParamNormalized(&self, id: ParamID, value: ParamValue) -> tresult {
        match self.index_of(id) {
            Some(index) => {
                self.params
                    .set(index, self.params.spec(index).from_normalized(value));
                follow_restart(&self.params, &self.handler);
                kResultOk
            }
            None => truth(events::is_controller(id)),
        }
    }

    unsafe fn setComponentHandler(&self, handler: *mut IComponentHandler) -> tresult {
        // SAFETY: the host passes null or a live handler.
        let handler = unsafe { ComRef::from_raw(handler) }.map(|handler| handler.to_com_ptr());
        let old = self.handler.replace(handler);
        drop(old);
        kResultOk
    }

    unsafe fn createView(&self, name: *const c_char) -> *mut IPlugView {
        // SAFETY: the host passes null or a valid string, and the other is a constant.
        let is_editor =
            !name.is_null() && unsafe { CStr::from_ptr(name) == CStr::from_ptr(ViewType::kEditor) };
        if !is_editor {
            return ptr::null_mut();
        }
        contain(ptr::null_mut(), || {
            // SAFETY: the host calls this on the main thread.
            match Session::new(unsafe { &mut *self.main.get() }) {
                Some(session) => {
                    View::create(session, self.params.clone(), Rc::clone(&self.handler))
                }
                None => ptr::null_mut(),
            }
        })
    }
}

impl<P: Plugin> IMidiMappingTrait for Component<P> {
    unsafe fn getMidiControllerAssignment(
        &self,
        bus: i32,
        channel: i16,
        controller: CtrlNumber,
        id: *mut ParamID,
    ) -> tresult {
        let (Ok(channel), Ok(controller)) = (u32::try_from(channel), u32::try_from(controller))
        else {
            return kInvalidArgument;
        };
        let known = channel < 16 && controller < events::CONTROLLERS;
        if !self.descriptor.midi_input || bus != 0 || !known || id.is_null() {
            return kResultFalse;
        }
        // SAFETY: the pointer is not null and has space for one id.
        unsafe { *id = events::controller_param(channel, controller) };
        kResultOk
    }
}

impl<P: Plugin> Component<P> {
    fn expression(&self, id: NoteExpressionTypeID) -> bool {
        let is_known = |entry: &(NoteExpressionTypeIDs, _, _, _)| entry.0 as u32 == id;
        self.descriptor.voices > 0 && events::EXPRESSIONS.iter().any(is_known)
    }
}

impl<P: Plugin> INoteExpressionControllerTrait for Component<P> {
    unsafe fn getNoteExpressionCount(&self, bus: i32, _channel: i16) -> i32 {
        if self.descriptor.voices > 0 && bus == 0 {
            events::EXPRESSIONS.len() as i32
        } else {
            0
        }
    }

    unsafe fn getNoteExpressionInfo(
        &self,
        bus: i32,
        _channel: i16,
        index: i32,
        info: *mut NoteExpressionTypeInfo,
    ) -> tresult {
        let entry = usize::try_from(index)
            .ok()
            .and_then(|index| events::EXPRESSIONS.get(index))
            .filter(|_| self.descriptor.voices > 0 && bus == 0);
        // SAFETY: the host passes null or space for one struct.
        let (Some(&(id, name, unit, default)), Some(info)) = (entry, unsafe { info.as_mut() })
        else {
            return kInvalidArgument;
        };
        // SAFETY: every field is plain data.
        *info = unsafe { std::mem::zeroed() };
        info.typeId = id as u32;
        write_utf16(&mut info.title, name);
        write_utf16(&mut info.shortTitle, name);
        write_utf16(&mut info.units, unit);
        info.unitId = -1;
        info.valueDesc = NoteExpressionValueDescription {
            defaultValue: default,
            minimum: 0.0,
            maximum: 1.0,
            stepCount: 0,
        };
        let has_middle = [
            NoteExpressionTypeIDs_::kPanTypeID,
            NoteExpressionTypeIDs_::kTuningTypeID,
        ];
        if has_middle.contains(&id) {
            info.flags = NoteExpressionTypeInfo_::NoteExpressionTypeFlags_::kIsBipolar as i32;
        }
        kResultOk
    }

    unsafe fn getNoteExpressionStringByValue(
        &self,
        _bus: i32,
        _channel: i16,
        id: NoteExpressionTypeID,
        value: NoteExpressionValue,
        target: *mut String128,
    ) -> tresult {
        // SAFETY: the host passes null or space for one string.
        let Some(target) = (unsafe { target.as_mut() }).filter(|_| self.expression(id)) else {
            return kInvalidArgument;
        };
        write_utf16(
            target,
            &format!("{:.2}", events::expression_to_plain(id, value)),
        );
        kResultOk
    }

    unsafe fn getNoteExpressionValueByString(
        &self,
        _bus: i32,
        _channel: i16,
        id: NoteExpressionTypeID,
        text: *const TChar,
        value: *mut NoteExpressionValue,
    ) -> tresult {
        if text.is_null() || value.is_null() || !self.expression(id) {
            return kInvalidArgument;
        }
        // SAFETY: the host passes a string that ends in a zero.
        let text = unsafe { read_utf16(text) };
        let plain = text.trim().parse::<f64>().ok();
        let Some(plain) = plain.filter(|plain| !plain.is_nan()) else {
            return kResultFalse;
        };
        // SAFETY: the pointer is not null and has space for one value.
        unsafe { *value = events::expression_from_plain(id, plain) };
        kResultOk
    }
}

impl<P: Plugin> INoteExpressionPhysicalUIMappingTrait for Component<P> {
    unsafe fn getPhysicalUIMapping(
        &self,
        bus: i32,
        _channel: i16,
        list: *mut PhysicalUIMapList,
    ) -> tresult {
        // SAFETY: the host passes null or a valid list.
        let list = unsafe { list.as_ref() };
        let Some(list) = list.filter(|list| !list.map.is_null() || list.count == 0) else {
            return kInvalidArgument;
        };
        if self.descriptor.voices == 0 || bus != 0 {
            return kResultFalse;
        }
        for index in 0..list.count as usize {
            // SAFETY: the host passes `count` entries that this call may change.
            let entry = unsafe { &mut *list.map.add(index) };
            entry.noteExpressionTypeID = match entry.physicalUITypeID as PhysicalUITypeIDs {
                PhysicalUITypeIDs_::kPUIXMovement => NoteExpressionTypeIDs_::kTuningTypeID,
                PhysicalUITypeIDs_::kPUIYMovement => NoteExpressionTypeIDs_::kBrightnessTypeID,
                _ => NoteExpressionTypeIDs_::kInvalidTypeID,
            } as u32;
        }
        kResultOk
    }
}

impl<P: Plugin> IUnitInfoTrait for Component<P> {
    unsafe fn getUnitCount(&self) -> i32 {
        self.groups.len() as i32 + 1
    }

    unsafe fn getUnitInfo(&self, index: i32, info: *mut UnitInfo) -> tresult {
        // SAFETY: the host passes null or space for one struct.
        let (Ok(index), Some(info)) = (usize::try_from(index), unsafe { info.as_mut() }) else {
            return kInvalidArgument;
        };
        let (name, parent) = match index.checked_sub(1) {
            None => ("Root", kNoParentUnitId),
            Some(group) => match self.groups.get(group) {
                Some(name) => (name.as_str(), kRootUnitId),
                None => return kInvalidArgument,
            },
        };
        info.id = index as UnitID;
        info.parentUnitId = parent;
        write_utf16(&mut info.name, name);
        info.programListId = kNoProgramListId;
        kResultOk
    }

    unsafe fn getProgramListCount(&self) -> i32 {
        0
    }

    unsafe fn getProgramListInfo(&self, _index: i32, _info: *mut ProgramListInfo) -> tresult {
        kResultFalse
    }

    unsafe fn getProgramName(
        &self,
        _list: ProgramListID,
        _index: i32,
        _name: *mut String128,
    ) -> tresult {
        kResultFalse
    }

    unsafe fn getProgramInfo(
        &self,
        _list: ProgramListID,
        _index: i32,
        _attribute: vst3::Steinberg::Vst::CString,
        _value: *mut String128,
    ) -> tresult {
        kResultFalse
    }

    unsafe fn hasProgramPitchNames(&self, _list: ProgramListID, _index: i32) -> tresult {
        kResultFalse
    }

    unsafe fn getProgramPitchName(
        &self,
        _list: ProgramListID,
        _index: i32,
        _pitch: i16,
        _name: *mut String128,
    ) -> tresult {
        kResultFalse
    }

    unsafe fn getSelectedUnit(&self) -> UnitID {
        kRootUnitId
    }

    unsafe fn selectUnit(&self, _unit: UnitID) -> tresult {
        kResultOk
    }

    unsafe fn getUnitByBus(
        &self,
        _media: MediaType,
        _direction: BusDirection,
        _bus: i32,
        _channel: i32,
        _unit: *mut UnitID,
    ) -> tresult {
        kResultFalse
    }

    unsafe fn setUnitProgramData(&self, _list: i32, _index: i32, _data: *mut IBStream) -> tresult {
        kResultFalse
    }
}
