use std::mem::size_of;
use std::ptr;

use clap_sys::events::*;
use clap_sys::fixedpoint::{CLAP_BEATTIME_FACTOR, CLAP_SECTIME_FACTOR};
use syrup_audio_basics::midi::{MidiMessage, Ump};
use syrup_audio_processors_headless::{Modulation, ParamEdit, ParamStore, Transport};

use crate::notes::{Expression, NoteAddress};
use crate::render::{Incoming, Outgoing};

pub(super) fn count(list: *const clap_input_events) -> u32 {
    if list.is_null() {
        return 0;
    }
    // SAFETY: a non-null list from the host is valid for the whole call.
    unsafe { (*list).size.map_or(0, |size| size(list)) }
}

fn address(id: i32, channel: i16, key: i16) -> NoteAddress {
    let below = |value: i16, end: u8| u8::try_from(value).ok().filter(|value| *value < end);
    NoteAddress {
        id: (id >= 0).then_some(id),
        channel: below(channel, 16),
        key: below(key, 128),
    }
}

/// Reads one event as its time and meaning.
pub(super) fn read<'a>(
    list: *const clap_input_events,
    index: u32,
    params: &ParamStore,
) -> Option<(u32, Incoming<'a>)> {
    // SAFETY: `count` returned a number above `index`, so the list is valid.
    let header = unsafe { (*list).get.map_or(ptr::null(), |get| get(list, index)) };
    if header.is_null() {
        return None;
    }
    // SAFETY: the host returns events that stay valid for the whole call.
    let head = unsafe { *header };
    if head.space_id != CLAP_CORE_EVENT_SPACE_ID {
        return None;
    }
    let holds = |bytes: usize| head.size as usize >= bytes;
    let incoming = match head.type_ {
        CLAP_EVENT_PARAM_VALUE if holds(size_of::<clap_event_param_value>()) => {
            // SAFETY: the type and size say this is a parameter event.
            let event = unsafe { *header.cast::<clap_event_param_value>() };
            Incoming::Param {
                index: params.index_of_host_id(event.param_id)?,
                value: event.value,
            }
        }
        CLAP_EVENT_PARAM_MOD if holds(size_of::<clap_event_param_mod>()) => {
            // SAFETY: the type and size say this is a modulation event.
            let event = unsafe { *header.cast::<clap_event_param_mod>() };
            let index = params.index_of_host_id(event.param_id)?;
            let amount = Some(event.amount).filter(|amount| amount.is_finite())?;
            let address = address(event.note_id, event.channel, event.key);
            let is_whole = matches!(
                address,
                NoteAddress {
                    id: None,
                    channel: None,
                    key: None
                }
            );
            match params.spec(index).modulation {
                Modulation::None => return None,
                _ if is_whole => Incoming::Offset { index, amount },
                Modulation::Whole => return None,
                Modulation::EachNote => Incoming::NoteOffset {
                    address,
                    index,
                    amount,
                },
            }
        }
        CLAP_EVENT_NOTE_EXPRESSION if holds(size_of::<clap_event_note_expression>()) => {
            // SAFETY: the type and size say this is an expression event.
            let event = unsafe { *header.cast::<clap_event_note_expression>() };
            let value = Some(event.value).filter(|value| value.is_finite())?;
            Incoming::Expression {
                address: address(event.note_id, event.channel, event.key),
                expression: match event.expression_id {
                    CLAP_NOTE_EXPRESSION_VOLUME => Expression::Volume(value),
                    CLAP_NOTE_EXPRESSION_PAN => Expression::Pan(value),
                    CLAP_NOTE_EXPRESSION_TUNING => Expression::Tuning(value),
                    CLAP_NOTE_EXPRESSION_VIBRATO => Expression::Vibrato(value),
                    CLAP_NOTE_EXPRESSION_EXPRESSION => Expression::Loudness(value),
                    CLAP_NOTE_EXPRESSION_BRIGHTNESS => Expression::Brightness(value),
                    CLAP_NOTE_EXPRESSION_PRESSURE => Expression::Pressure(value),
                    _ => return None,
                },
            }
        }
        CLAP_EVENT_MIDI_SYSEX if holds(size_of::<clap_event_midi_sysex>()) => {
            // SAFETY: the type and size say this is a system exclusive event.
            let event = unsafe { *header.cast::<clap_event_midi_sysex>() };
            if event.buffer.is_null() {
                return None;
            }
            // SAFETY: the host passes `size` bytes that stay valid for the whole call.
            Incoming::Sysex(unsafe {
                std::slice::from_raw_parts(event.buffer, event.size as usize)
            })
        }
        CLAP_EVENT_NOTE_ON | CLAP_EVENT_NOTE_OFF | CLAP_EVENT_NOTE_CHOKE
            if holds(size_of::<clap_event_note>()) =>
        {
            // SAFETY: the type and size say this is a note event.
            let event = unsafe { *header.cast::<clap_event_note>() };
            let NoteAddress { id, channel, key } = address(event.note_id, event.channel, event.key);
            let velocity = (event.velocity.clamp(0.0, 1.0) * f64::from(u16::MAX)).round() as u16;
            match (head.type_, channel, key) {
                (CLAP_EVENT_NOTE_ON, channel, Some(key)) => Incoming::NoteOn {
                    id,
                    channel: channel.unwrap_or(0),
                    key,
                    velocity,
                },
                (CLAP_EVENT_NOTE_ON, _, None) => return None,
                (_, Some(channel), Some(key)) => {
                    Incoming::Midi(Ump::note_off(0, channel, key, velocity))
                }
                (_, channel, _) => Incoming::AllNotesOff { channel },
            }
        }
        CLAP_EVENT_TRANSPORT if holds(size_of::<clap_event_transport>()) => {
            Incoming::Transport(transport(header.cast()))
        }
        CLAP_EVENT_MIDI if holds(size_of::<clap_event_midi>()) => {
            // SAFETY: the type and size say this is a MIDI event.
            let event = unsafe { *header.cast::<clap_event_midi>() };
            let message = (1..=3)
                .rev()
                .find_map(|length| MidiMessage::from_bytes(&event.data[..length]))?;
            Incoming::Midi(Ump::from_midi1(0, message))
        }
        CLAP_EVENT_MIDI2 if holds(size_of::<clap_event_midi2>()) => {
            // SAFETY: the type and size say this is a MIDI 2.0 event.
            let event = unsafe { *header.cast::<clap_event_midi2>() };
            Incoming::Midi(Ump::first_of(&event.data)?)
        }
        _ => return None,
    };
    Some((head.time, incoming))
}

pub(super) fn transport(event: *const clap_event_transport) -> Transport {
    if event.is_null() {
        return Transport::default();
    }
    // SAFETY: a non-null transport from the host is valid for the whole call.
    let event = unsafe { &*event };
    let has = |flag: u32| event.flags & flag != 0;
    let beats = |value: i64| value as f64 / CLAP_BEATTIME_FACTOR as f64;
    let in_beats = has(CLAP_TRANSPORT_HAS_BEATS_TIMELINE);
    Transport {
        playing: Some(has(CLAP_TRANSPORT_IS_PLAYING)),
        recording: Some(has(CLAP_TRANSPORT_IS_RECORDING)),
        tempo: has(CLAP_TRANSPORT_HAS_TEMPO).then_some(event.tempo),
        time_signature: has(CLAP_TRANSPORT_HAS_TIME_SIGNATURE)
            .then_some((event.tsig_num, event.tsig_denom)),
        beats: in_beats.then(|| beats(event.song_pos_beats)),
        seconds: has(CLAP_TRANSPORT_HAS_SECONDS_TIMELINE)
            .then_some(event.song_pos_seconds as f64 / CLAP_SECTIME_FACTOR as f64),
        bar_start: in_beats.then(|| beats(event.bar_start)),
        loop_beats: (in_beats && has(CLAP_TRANSPORT_IS_LOOP_ACTIVE))
            .then(|| (beats(event.loop_start_beats), beats(event.loop_end_beats))),
    }
}

fn header<T>(time: u32, kind: clap_event_type) -> clap_event_header {
    clap_event_header {
        size: size_of::<T>() as u32,
        time,
        space_id: CLAP_CORE_EVENT_SPACE_ID,
        type_: kind,
        flags: 0,
    }
}

/// `event` must be a CLAP event struct that starts with its header.
fn send<T>(list: *const clap_output_events, event: &T) {
    if list.is_null() {
        return;
    }
    // SAFETY: the list is valid for the whole call, and the host copies the event before
    // returning.
    unsafe {
        if let Some(push) = (*list).try_push {
            push(list, ptr::from_ref(event).cast());
        }
    }
}

/// Tells the host about changes made in the plugin's interface.
pub(super) fn send_edits(list: *const clap_output_events, params: &ParamStore) {
    while let Some(edit) = params.next_edit() {
        match edit {
            ParamEdit::Begin { index } => send(
                list,
                &clap_event_param_gesture {
                    header: header::<clap_event_param_gesture>(0, CLAP_EVENT_PARAM_GESTURE_BEGIN),
                    param_id: params.host_id(index),
                },
            ),
            ParamEdit::Change { index, value } => send(
                list,
                &clap_event_param_value {
                    header: header::<clap_event_param_value>(0, CLAP_EVENT_PARAM_VALUE),
                    param_id: params.host_id(index),
                    cookie: ptr::null_mut(),
                    note_id: -1,
                    port_index: -1,
                    channel: -1,
                    key: -1,
                    value,
                },
            ),
            ParamEdit::End { index } => send(
                list,
                &clap_event_param_gesture {
                    header: header::<clap_event_param_gesture>(0, CLAP_EVENT_PARAM_GESTURE_END),
                    param_id: params.host_id(index),
                },
            ),
        }
    }
}

fn expression_of(expression: Expression) -> (clap_note_expression, f64) {
    match expression {
        Expression::Volume(value) => (CLAP_NOTE_EXPRESSION_VOLUME, value),
        Expression::Pan(value) => (CLAP_NOTE_EXPRESSION_PAN, value),
        Expression::Tuning(value) => (CLAP_NOTE_EXPRESSION_TUNING, value),
        Expression::Vibrato(value) => (CLAP_NOTE_EXPRESSION_VIBRATO, value),
        Expression::Loudness(value) => (CLAP_NOTE_EXPRESSION_EXPRESSION, value),
        Expression::Brightness(value) => (CLAP_NOTE_EXPRESSION_BRIGHTNESS, value),
        Expression::Pressure(value) => (CLAP_NOTE_EXPRESSION_PRESSURE, value),
    }
}

/// `takes_midi2` says that the host reads MIDI 2.0, so that nothing needs to lose resolution.
pub(super) fn send_all(list: *const clap_output_events, outgoing: Outgoing<'_>, takes_midi2: bool) {
    let mut ended = outgoing.ended.iter().peekable();
    let mut send_ended = |before: u32| {
        while let Some((frame, note)) = ended.next_if(|(frame, _)| *frame < before) {
            send(
                list,
                &clap_event_note {
                    header: header::<clap_event_note>(outgoing.start + frame, CLAP_EVENT_NOTE_END),
                    note_id: note.id.unwrap_or(-1),
                    port_index: 0,
                    channel: i16::from(note.channel),
                    key: i16::from(note.key),
                    velocity: 0.0,
                },
            );
        }
    };
    for event in outgoing.midi.events() {
        send_ended(event.frame);
        let time = outgoing.start + event.frame;
        let note = |kind: clap_event_type, channel: u8, key: u8| clap_event_note {
            header: header::<clap_event_note>(time, kind),
            note_id: -1,
            port_index: 0,
            channel: i16::from(channel),
            key: i16::from(key),
            velocity: match event.packet.words() {
                [_, data] => f64::from(data >> 16) / f64::from(u16::MAX),
                [word] => f64::from(word & 0x7F) / 127.0,
                _ => 0.0,
            },
        };
        if let Some((channel, key, expression)) = Expression::read(&event.packet) {
            let (expression_id, value) = expression_of(expression);
            send(
                list,
                &clap_event_note_expression {
                    header: header::<clap_event_note_expression>(time, CLAP_EVENT_NOTE_EXPRESSION),
                    expression_id,
                    note_id: -1,
                    port_index: 0,
                    channel: i16::from(channel),
                    key: i16::from(key),
                    value,
                },
            );
            continue;
        }
        let keeps_resolution = event.packet.is_midi2() && takes_midi2;
        match event.midi1() {
            Some(MidiMessage::NoteOn {
                channel, note: key, ..
            }) => {
                send(list, &note(CLAP_EVENT_NOTE_ON, channel, key));
            }
            Some(MidiMessage::NoteOff {
                channel, note: key, ..
            }) => {
                send(list, &note(CLAP_EVENT_NOTE_OFF, channel, key));
            }
            Some(message) if !keeps_resolution => send(
                list,
                &clap_event_midi {
                    header: header::<clap_event_midi>(time, CLAP_EVENT_MIDI),
                    port_index: 0,
                    data: message.to_bytes().0,
                },
            ),
            None if event.packet.is_sysex() => {
                if let Some(bytes) = outgoing.sysex.push(&event.packet) {
                    send(
                        list,
                        &clap_event_midi_sysex {
                            header: header::<clap_event_midi_sysex>(time, CLAP_EVENT_MIDI_SYSEX),
                            port_index: 0,
                            buffer: bytes.as_ptr(),
                            size: bytes.len() as u32,
                        },
                    );
                }
            }
            _ => {
                let mut data = [0; 4];
                let words = event.packet.words();
                data[..words.len()].copy_from_slice(words);
                send(
                    list,
                    &clap_event_midi2 {
                        header: header::<clap_event_midi2>(time, CLAP_EVENT_MIDI2),
                        port_index: 0,
                        data,
                    },
                );
            }
        }
    }
    send_ended(u32::MAX);
}
