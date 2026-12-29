#![allow(non_upper_case_globals)]

use syrup_audio_basics::midi::Ump;
use syrup_audio_processors_headless::{ParamEdit, ParamStore, RESERVED_HOST_IDS, Transport};
use vst3::ComRef;
use vst3::Steinberg::Vst::ControllerNumbers_::*;
use vst3::Steinberg::Vst::Event_::EventTypes_::*;
use vst3::Steinberg::Vst::NoteExpressionTypeIDs_::*;
use vst3::Steinberg::Vst::ProcessContext_::StatesAndFlags_::*;
use vst3::Steinberg::Vst::*;
use vst3::Steinberg::kResultOk;

use crate::notes::{Expression, NoteAddress, wide, wide_with_middle};
use crate::render::{Incoming, Outgoing};

/// Hosts deliver controllers as parameters, one for each controller on each channel.
pub(super) const CONTROLLERS: u32 = kCountCtrlNumber as u32;
pub(super) const CONTROLLER_PARAMS: u32 = CONTROLLERS * 16;

pub(super) fn controller_param(channel: u32, controller: u32) -> ParamID {
    RESERVED_HOST_IDS + channel * CONTROLLERS + controller
}

pub(super) fn is_controller(id: ParamID) -> bool {
    (RESERVED_HOST_IDS..RESERVED_HOST_IDS + CONTROLLER_PARAMS).contains(&id)
}

fn controller_message(id: ParamID, value: f64) -> Option<Ump> {
    if !is_controller(id) {
        return None;
    }
    let offset = id - RESERVED_HOST_IDS;
    let channel = (offset / CONTROLLERS) as u8;
    let controller = offset % CONTROLLERS;
    Some(if controller == kPitchBend as u32 {
        Ump::pitch_bend(0, channel, wide_with_middle(value))
    } else if controller == kAfterTouch as u32 {
        Ump::channel_pressure(0, channel, wide(value))
    } else {
        Ump::control_change(0, channel, controller as u8, wide(value))
    })
}

/// Collects a block's events into `queue` in time order, without allocating.
pub(super) fn collect(
    data: &ProcessData,
    params: &ParamStore,
    queue: &mut Vec<(u32, u32, Incoming<'static>)>,
) {
    queue.clear();
    let mut add = |time: i32, incoming: Incoming<'static>| {
        if queue.len() < queue.capacity() {
            queue.push((time.max(0) as u32, queue.len() as u32, incoming));
        } else if let Incoming::Param { index, value } = incoming {
            params.set(index, value);
        }
    };
    // SAFETY: the host's interfaces are null or valid for the whole call.
    unsafe {
        if let Some(changes) = ComRef::from_raw(data.inputParameterChanges) {
            for position in 0..changes.getParameterCount() {
                let Some(points) = ComRef::from_raw(changes.getParameterData(position)) else {
                    continue;
                };
                let id = points.getParameterId();
                let index = params.index_of_host_id(id);
                let mut before = None;
                for point in 0..points.getPointCount() {
                    let (mut time, mut value) = (0, 0.0);
                    if points.getPoint(point, &mut time, &mut value) != kResultOk {
                        continue;
                    }
                    if let Some(index) = index {
                        let spec = params.spec(index);
                        if !spec.is_stepped() && time > before.unwrap_or(0) {
                            let ramp = Incoming::Ramp {
                                index,
                                to: value,
                                end: time as u32,
                                is_continued: before.is_none(),
                            };
                            add(before.unwrap_or(0), ramp);
                        }
                        before = Some(time);
                        let value = spec.from_normalized(value);
                        add(time, Incoming::Param { index, value });
                    } else if let Some(packet) = controller_message(id, value) {
                        add(time, Incoming::Midi(packet));
                    }
                }
            }
        }
        if let Some(events) = ComRef::from_raw(data.inputEvents) {
            for index in 0..events.getEventCount() {
                let mut event = std::mem::zeroed::<Event>();
                if events.getEvent(index, &mut event) == kResultOk {
                    if let Some(bytes) = sysex(&event) {
                        for packet in Ump::sysex(0, bytes) {
                            add(event.sampleOffset, Incoming::Midi(packet));
                        }
                    } else if let Some(incoming) = read(&event) {
                        add(event.sampleOffset, incoming);
                    }
                }
            }
        }
    }
    queue.sort_unstable_by_key(|&(time, order, _)| (time, order));
}

fn channel_and_note(channel: i16, note: i16) -> Option<(u8, u8)> {
    let channel = u8::try_from(channel).ok().filter(|channel| *channel < 16)?;
    let note = u8::try_from(note).ok().filter(|note| *note < 128)?;
    Some((channel, note))
}

/// The bytes of a system exclusive event, which are valid during the host's call.
fn sysex(event: &Event) -> Option<&[u8]> {
    if Event_::EventTypes::from(event.r#type) != kDataEvent {
        return None;
    }
    // SAFETY: the type says which field is set.
    let data = unsafe { event.__field0.data };
    if data.r#type != DataEvent_::DataTypes_::kMidiSysEx as u32 || data.bytes.is_null() {
        return None;
    }
    // SAFETY: the host passes this many bytes.
    Some(unsafe { std::slice::from_raw_parts(data.bytes, data.size as usize) })
}

fn note_id(id: i32) -> Option<i32> {
    (id != -1).then_some(id)
}

/// Note expressions that hosts may offer, with their names, units and default values.
pub(super) const EXPRESSIONS: [(NoteExpressionTypeIDs, &str, &str, f64); 6] = [
    (kVolumeTypeID, "Volume", "dB", 0.25),
    (kPanTypeID, "Pan", "", 0.5),
    (kTuningTypeID, "Tuning", "semitones", 0.5),
    (kVibratoTypeID, "Vibrato", "", 0.0),
    (kExpressionTypeID, "Expression", "", 1.0),
    (kBrightnessTypeID, "Brightness", "", 0.5),
];

const MAX_TUNING: f64 = 120.0;

/// The value that people read, from the one between 0 and 1 that hosts send.
pub(super) fn expression_to_plain(id: NoteExpressionTypeID, value: f64) -> f64 {
    match id as NoteExpressionTypeIDs {
        kVolumeTypeID => 20.0 * (value * 4.0).log10(),
        kPanTypeID => value * 2.0 - 1.0,
        kTuningTypeID => (value - 0.5) * 2.0 * MAX_TUNING,
        _ => value,
    }
}

pub(super) fn expression_from_plain(id: NoteExpressionTypeID, plain: f64) -> f64 {
    let value = match id as NoteExpressionTypeIDs {
        kVolumeTypeID => 10_f64.powf(plain / 20.0) / 4.0,
        kPanTypeID => (plain + 1.0) / 2.0,
        kTuningTypeID => plain / (2.0 * MAX_TUNING) + 0.5,
        _ => plain,
    };
    value.clamp(0.0, 1.0)
}

fn read(event: &Event) -> Option<Incoming<'static>> {
    let velocity =
        |value: f32| (f64::from(value.clamp(0.0, 1.0)) * f64::from(u16::MAX)).round() as u16;
    let kind = Event_::EventTypes::from(event.r#type);
    if kind == kNoteOnEvent {
        // SAFETY: the type says which field is set.
        let note = unsafe { event.__field0.noteOn };
        let (channel, key) = channel_and_note(note.channel, note.pitch)?;
        Some(Incoming::NoteOn {
            id: note_id(note.noteId),
            channel,
            key,
            velocity: velocity(note.velocity),
        })
    } else if kind == kNoteOffEvent {
        // SAFETY: the type says which field is set.
        let note = unsafe { event.__field0.noteOff };
        let (channel, key) = channel_and_note(note.channel, note.pitch)?;
        let packet = Ump::note_off(0, channel, key, velocity(note.velocity));
        Some(Incoming::Midi(packet))
    } else if kind == kPolyPressureEvent {
        // SAFETY: the type says which field is set.
        let note = unsafe { event.__field0.polyPressure };
        let (channel, key) = channel_and_note(note.channel, note.pitch)?;
        let pressure = wide(f64::from(note.pressure));
        Some(Incoming::Midi(Ump::poly_pressure(
            0, channel, key, pressure,
        )))
    } else if kind == kNoteExpressionValueEvent {
        // SAFETY: the type says which field is set.
        let change = unsafe { event.__field0.noteExpressionValue };
        let value = Some(change.value).filter(|value| value.is_finite())?;
        let value = value.clamp(0.0, 1.0);
        Some(Incoming::Expression {
            address: NoteAddress {
                id: Some(note_id(change.noteId)?),
                ..NoteAddress::default()
            },
            expression: match change.typeId as NoteExpressionTypeIDs {
                kVolumeTypeID => Expression::Volume(value * 4.0),
                kPanTypeID => Expression::Pan(value),
                kTuningTypeID => Expression::Tuning(expression_to_plain(change.typeId, value)),
                kVibratoTypeID => Expression::Vibrato(value),
                kExpressionTypeID => Expression::Loudness(value),
                kBrightnessTypeID => Expression::Brightness(value),
                _ => return None,
            },
        })
    } else {
        None
    }
}

/// The number that ties an expression to the note that the plugin sent. MIDI has one note for each
/// key of a channel.
fn sent_note(channel: u8, key: u8) -> i32 {
    i32::from(channel) << 7 | i32::from(key)
}

fn expression_event(channel: u8, key: u8, expression: Expression) -> Option<Event> {
    let (kind, value) = match expression {
        Expression::Volume(gain) => (kVolumeTypeID, gain / 4.0),
        Expression::Pan(value) => (kPanTypeID, value),
        Expression::Tuning(plain) => {
            let kind = kTuningTypeID;
            (kind, expression_from_plain(kind as _, plain))
        }
        Expression::Vibrato(value) => (kVibratoTypeID, value),
        Expression::Loudness(value) => (kExpressionTypeID, value),
        Expression::Brightness(value) => (kBrightnessTypeID, value),
        Expression::Pressure(_) => return None,
    };
    // SAFETY: every field of an event is plain data.
    let mut event = unsafe { std::mem::zeroed::<Event>() };
    event.r#type = kNoteExpressionValueEvent as u16;
    event.__field0.noteExpressionValue = NoteExpressionValueEvent {
        typeId: kind as _,
        noteId: sent_note(channel, key),
        value,
    };
    Some(event)
}

pub(super) fn send_all(list: *mut IEventList, outgoing: Outgoing<'_>) {
    // SAFETY: the host's list is null or valid for the whole call.
    let Some(list) = (unsafe { ComRef::from_raw(list) }) else {
        return;
    };
    for source in outgoing.midi.events() {
        let time = (outgoing.start + source.frame) as i32;
        if let Some(bytes) = outgoing.sysex.push(&source.packet) {
            // SAFETY: every field of an event is plain data.
            let mut event = unsafe { std::mem::zeroed::<Event>() };
            event.sampleOffset = time;
            event.r#type = kDataEvent as u16;
            event.__field0.data = DataEvent {
                size: bytes.len() as u32,
                r#type: DataEvent_::DataTypes_::kMidiSysEx as u32,
                bytes: bytes.as_ptr(),
            };
            // SAFETY: the list is valid, and the bytes stay until the next block.
            unsafe { list.addEvent(&mut event) };
        }
        let expression = Expression::read(&source.packet);
        let expressed = expression
            .and_then(|(channel, key, expression)| expression_event(channel, key, expression));
        if let Some(mut event) = expressed {
            event.sampleOffset = time;
            // SAFETY: the list is valid and copies the event before returning.
            unsafe { list.addEvent(&mut event) };
            continue;
        }
        let Some(message) = source.midi1() else {
            continue;
        };
        let (bytes, _) = message.to_bytes();
        let Some(channel) = message.channel() else {
            continue;
        };
        let velocity = match source.packet.words() {
            [_, data] => (f64::from(data >> 16) / f64::from(u16::MAX)) as f32,
            _ => f32::from(bytes[2]) / 127.0,
        };
        let pressure = match source.packet.words() {
            [_, data] => (f64::from(*data) / f64::from(u32::MAX)) as f32,
            _ => f32::from(bytes[2]) / 127.0,
        };
        let note_id = sent_note(channel, bytes[1]);
        // SAFETY: every field of an event is plain data.
        let mut event = unsafe { std::mem::zeroed::<Event>() };
        event.sampleOffset = time;
        let controller = |number: ControllerNumbers, value: u8, value2: u8| LegacyMIDICCOutEvent {
            controlNumber: number as u8,
            channel: channel as _,
            value: value as _,
            value2: value2 as _,
        };
        let kind = match bytes[0] & 0xF0 {
            0x90 => {
                event.__field0.noteOn = NoteOnEvent {
                    channel: i16::from(channel),
                    pitch: i16::from(bytes[1]),
                    tuning: 0.0,
                    velocity,
                    length: 0,
                    noteId: note_id,
                };
                kNoteOnEvent
            }
            0x80 => {
                event.__field0.noteOff = NoteOffEvent {
                    channel: i16::from(channel),
                    pitch: i16::from(bytes[1]),
                    velocity,
                    noteId: note_id,
                    tuning: 0.0,
                };
                kNoteOffEvent
            }
            0xA0 => {
                event.__field0.polyPressure = PolyPressureEvent {
                    channel: i16::from(channel),
                    pitch: i16::from(bytes[1]),
                    pressure,
                    noteId: note_id,
                };
                kPolyPressureEvent
            }
            status => {
                event.__field0.midiCCOut = match status {
                    0xB0 => controller(ControllerNumbers::from(bytes[1]), bytes[2], 0),
                    0xC0 => controller(kCtrlProgramChange, bytes[1], 0),
                    0xD0 => controller(kAfterTouch, bytes[1], 0),
                    _ => controller(kPitchBend, bytes[1], bytes[2]),
                };
                kLegacyMIDICCOutEvent
            }
        };
        event.r#type = kind as u16;
        // SAFETY: the list is valid and copies the event before returning.
        unsafe { list.addEvent(&mut event) };
    }
}

/// Tells the host about changes made in the plugin's interface.
pub(super) fn send_edits(changes: *mut IParameterChanges, params: &ParamStore) {
    // SAFETY: the host's interface is null or valid for the whole call.
    let Some(changes) = (unsafe { ComRef::from_raw(changes) }) else {
        return;
    };
    while let Some(edit) = params.next_edit() {
        if let ParamEdit::Change { index, value } = edit {
            let id = params.host_id(index);
            let (mut queue_index, mut point) = (0, 0);
            // SAFETY: the pointers are valid for each call.
            unsafe {
                if let Some(queue) =
                    ComRef::from_raw(changes.addParameterData(&id, &mut queue_index))
                {
                    queue.addPoint(0, params.spec(index).to_normalized(value), &mut point);
                }
            }
        }
    }
}

pub(super) const CONTEXT_NEEDS: u32 = {
    use vst3::Steinberg::Vst::IProcessContextRequirements_::Flags_::*;
    (kNeedTransportState
        | kNeedTempo
        | kNeedTimeSignature
        | kNeedProjectTimeMusic
        | kNeedBarPositionMusic
        | kNeedCycleMusic) as u32
};

pub(super) fn transport(context: *const ProcessContext) -> Transport {
    // SAFETY: the host's context is null or valid for the whole call.
    let Some(context) = (unsafe { context.as_ref() }) else {
        return Transport::default();
    };
    let has = |flag: ProcessContext_::StatesAndFlags| context.state & flag as u32 != 0;
    Transport {
        playing: Some(has(kPlaying)),
        recording: Some(has(kRecording)),
        tempo: has(kTempoValid).then_some(context.tempo),
        time_signature: has(kTimeSigValid)
            .then(|| {
                let top = u16::try_from(context.timeSigNumerator).ok()?;
                let bottom = u16::try_from(context.timeSigDenominator).ok()?;
                Some((top, bottom))
            })
            .flatten(),
        beats: has(kProjectTimeMusicValid).then_some(context.projectTimeMusic),
        seconds: (context.sampleRate > 0.0)
            .then_some(context.projectTimeSamples as f64 / context.sampleRate),
        bar_start: has(kBarPositionValid).then_some(context.barPositionMusic),
        loop_beats: (has(kCycleActive) && has(kCycleValid))
            .then_some((context.cycleStartMusic, context.cycleEndMusic)),
    }
}
