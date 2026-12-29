use std::ffi::c_void;

use block2::{Block, RcBlock};
use syrup_audio_basics::midi::{MidiMessage, Ump};
use syrup_audio_processors_headless::{ParamStore, Transport};

use super::abi::*;
use crate::render::{Incoming, Outgoing};

const EVENTS: usize = 4096;
const SYSEX_BYTES: usize = 1 << 16;
const PACKET_WORDS: usize = 1 << 14;
/// The words of 32 bits in front of the packets of a `MIDIEventList`.
const LIST_HEAD: usize = 2;
/// The words in front of the data of a `MIDIEventPacket`.
const PACKET_HEAD: usize = 3;
/// `kMIDIProtocol_1_0`
pub(super) const MIDI_1: i32 = 1;
/// `kMIDIProtocol_2_0`
pub(super) const MIDI_2: i32 = 2;

#[derive(Clone, Copy)]
enum Kind {
    Midi(Ump),
    Sysex {
        start: usize,
        end: usize,
    },
    Param {
        index: usize,
        value: f64,
    },
    Ramp {
        index: usize,
        frames: u32,
        from: f64,
        to: f64,
    },
}

#[derive(Clone, Copy)]
struct Scheduled {
    /// May be negative for ramps that started in an earlier block.
    frame: i32,
    order: usize,
    kind: Kind,
}

/// What the host sent for the next block.
pub(super) struct Queue {
    events: Vec<Scheduled>,
    sysex: Vec<u8>,
}

impl Queue {
    pub(super) fn new() -> Self {
        Self {
            events: Vec::with_capacity(EVENTS),
            sysex: Vec::with_capacity(SYSEX_BYTES),
        }
    }

    pub(super) fn clear(&mut self) {
        self.events.clear();
        self.sysex.clear();
    }

    fn add(&mut self, frame: i32, kind: Kind) -> bool {
        let has_room = self.events.len() < EVENTS;
        if has_room {
            let order = self.events.len();
            self.events.push(Scheduled { frame, order, kind });
        }
        has_room
    }

    pub(super) fn midi(&mut self, frame: u32, bytes: [u8; 3]) -> bool {
        let mut lengths = (1..=bytes.len()).rev();
        let message = lengths.find_map(|length| MidiMessage::from_bytes(&bytes[..length]));
        message
            .is_none_or(|message| self.add(frame as i32, Kind::Midi(Ump::from_midi1(0, message))))
    }

    /// Adds a `MIDIEventList`, whose times count from `frame`.
    ///
    /// # Safety
    ///
    /// `list` must point to a valid list.
    pub(super) unsafe fn event_list(&mut self, frame: u32, list: *const u32) -> bool {
        // SAFETY: the list starts with its protocol and its count. Each packet has two words of
        // time, a count, and as many words as that says.
        unsafe {
            let count = list.add(1).read_unaligned();
            let mut packet = list.add(LIST_HEAD);
            for _ in 0..count {
                let time = packet.cast::<u64>().read_unaligned();
                let length = packet.add(2).read_unaligned() as usize;
                let mut start = 0;
                let time = time.saturating_add(u64::from(frame));
                let time = i32::try_from(time).unwrap_or(0);
                while start < length {
                    let mut words = [0; 4];
                    let words = &mut words[..(length - start).min(4)];
                    for (index, word) in words.iter_mut().enumerate() {
                        *word = packet.add(PACKET_HEAD + start + index).read_unaligned();
                    }
                    let Some(event) = Ump::first_of(words) else {
                        return false;
                    };
                    start += event.words().len();
                    if !self.add(time, Kind::Midi(event)) {
                        return false;
                    }
                }
                packet = packet.add(PACKET_HEAD + length);
            }
        }
        true
    }

    pub(super) fn sysex(&mut self, bytes: &[u8]) -> bool {
        let start = self.sysex.len();
        let end = start + bytes.len();
        if end > SYSEX_BYTES || !self.add(0, Kind::Sysex { start, end }) {
            return false;
        }
        self.sysex.extend_from_slice(bytes);
        true
    }

    pub(super) fn param(&mut self, frame: u32, index: usize, value: f64) -> bool {
        self.add(frame as i32, Kind::Param { index, value })
    }

    /// Adds a parameter event of the host.
    pub(super) fn scheduled(&mut self, event: &ParameterEvent, index: usize) -> bool {
        let [first, second, third, fourth] = event.values;
        let number = |bits: u32| f64::from(f32::from_bits(bits));
        match event.kind {
            ParameterEvent::IMMEDIATE => self.param(first, index, number(second)),
            ParameterEvent::RAMPED => self.add(
                first as i32,
                Kind::Ramp {
                    index,
                    frames: second,
                    from: number(third),
                    to: number(fourth),
                },
            ),
            _ => false,
        }
    }

    /// Returns the events of a block in time order.
    pub(super) fn sorted<'a>(
        &'a mut self,
        params: &'a ParamStore,
        frames: u32,
    ) -> impl Iterator<Item = (u32, Incoming<'a>)> {
        self.events
            .sort_unstable_by_key(|event| (event.frame.max(0), event.order));
        let sysex = &self.sysex;
        self.events.iter().flat_map(move |event| {
            let frame = event.frame.max(0) as u32;
            let first = match event.kind {
                Kind::Midi(packet) => Incoming::Midi(packet),
                Kind::Sysex { start, end } => Incoming::Sysex(&sysex[start..end]),
                Kind::Param { index, value } => Incoming::Param { index, value },
                Kind::Ramp {
                    index,
                    frames: length,
                    from,
                    to,
                } => {
                    let end = i64::from(event.frame) + i64::from(length);
                    let end = end.clamp(i64::from(frame), i64::from(frames)) as u32;
                    let at = |time: u32| {
                        let passed = f64::from(time) - f64::from(event.frame);
                        from + (to - from) * (passed / f64::from(length.max(1))).clamp(0.0, 1.0)
                    };
                    let ramp = Incoming::Ramp {
                        index,
                        to: params.spec(index).to_normalized(at(end)),
                        end,
                        is_continued: false,
                    };
                    let start = Incoming::Param {
                        index,
                        value: at(frame),
                    };
                    return [Some((frame, start)), (end > frame).then_some((frame, ramp))]
                        .into_iter()
                        .flatten();
                }
            };
            [Some((frame, first)), None].into_iter().flatten()
        })
    }
}

/// Collects what the plugin sends as a list of CoreMIDI.
pub(super) struct Packets {
    list: Box<[u64]>,
    last: *mut c_void,
    is_empty: bool,
}

impl Packets {
    pub(super) fn new() -> Self {
        Self {
            list: vec![0; PACKET_WORDS].into(),
            last: std::ptr::null_mut(),
            is_empty: true,
        }
    }

    pub(super) fn clear(&mut self) {
        // SAFETY: the list has room for its head.
        self.last = unsafe { start_packets(self.list.as_mut_ptr().cast()) };
        self.is_empty = true;
    }

    fn add(&mut self, frame: u32, bytes: &[u8]) {
        if self.last.is_null() {
            return;
        }
        // SAFETY: `last` is the last packet of this list, which is as large as given.
        let added = unsafe {
            add_packet(
                self.list.as_mut_ptr().cast(),
                size_of_val(&*self.list),
                self.last,
                u64::from(frame),
                bytes.len(),
                bytes.as_ptr(),
            )
        };
        if !added.is_null() {
            self.last = added;
            self.is_empty = false;
        }
    }

    pub(super) fn add_all(&mut self, outgoing: Outgoing<'_>) {
        for event in outgoing.midi.events() {
            let frame = outgoing.start + event.frame;
            if let Some(message) = event.midi1() {
                let (bytes, length) = message.to_bytes();
                self.add(frame, &bytes[..length]);
            } else if let Some(bytes) = outgoing.sysex.push(&event.packet) {
                self.add(frame, bytes);
            }
        }
    }

    pub(super) fn send(&self, output: MidiOutput, time: *const c_void) {
        if let Some(callback) = output.callback.filter(|_| !self.is_empty) {
            // SAFETY: the host gave this function and its argument for such lists.
            unsafe { callback(output.user, time, 0, self.list.as_ptr().cast()) };
        }
    }
}

/// `AUMIDIEventListBlock`
pub(super) type EventBlock = Block<dyn Fn(i64, u8, *const c_void) -> Status>;

/// Where a host takes MIDI as universal packets.
pub(super) struct EventOutput(RcBlock<dyn Fn(i64, u8, *const c_void) -> Status>);

// SAFETY: the host gives the block for use on its audio thread, and only the holder of the lock
// around the audio part touches it.
unsafe impl Send for EventOutput {}

impl EventOutput {
    /// # Safety
    ///
    /// `block` must be null or a valid block.
    pub(super) unsafe fn new(block: *mut EventBlock) -> Option<Self> {
        // SAFETY: the caller promises a valid block.
        unsafe { RcBlock::copy(block) }.map(Self)
    }
}

/// Collects what the plugin sends as a `MIDIEventList`.
pub(super) struct EventList {
    words: Box<[u64]>,
    /// The number of words of 32 bits in use.
    length: usize,
}

impl EventList {
    pub(super) fn new() -> Self {
        Self {
            words: vec![0; PACKET_WORDS].into(),
            length: LIST_HEAD,
        }
    }

    fn put(&mut self, index: usize, word: u32) {
        let words = self.words.as_mut_ptr().cast::<u32>();
        assert!(index < self.words.len() * 2);
        // SAFETY: the index is inside the memory, as just checked.
        unsafe { words.add(index).write(word) };
    }

    pub(super) fn clear(&mut self, protocol: i32) {
        self.put(0, protocol as u32);
        self.put(1, 0);
        self.length = LIST_HEAD;
    }

    /// Adds the events, with the resolution that `protocol` allows.
    pub(super) fn add_all(&mut self, outgoing: &Outgoing<'_>, protocol: i32) {
        for event in outgoing.midi.events() {
            let packet = if protocol == MIDI_2 {
                Some(event.packet.upscaled())
            } else if event.packet.is_midi2() {
                let message = event.midi1();
                message.map(|message| Ump::from_midi1(event.packet.group(), message))
            } else {
                Some(event.packet)
            };
            let Some(packet) = packet else {
                continue;
            };
            let words = packet.words();
            let end = self.length + PACKET_HEAD + words.len();
            if end > self.words.len() * 2 {
                return;
            }
            let time = u64::from(outgoing.start + event.frame).to_ne_bytes();
            let [a, b, c, d, e, f, g, h] = time;
            let head = [
                u32::from_ne_bytes([a, b, c, d]),
                u32::from_ne_bytes([e, f, g, h]),
                words.len() as u32,
            ];
            for (index, word) in head.iter().chain(words).enumerate() {
                self.put(self.length + index, *word);
            }
            self.length = end;
            let count = self.words.as_ptr().cast::<u32>();
            // SAFETY: the list has room for its head.
            let count = unsafe { count.add(1).read() };
            self.put(1, count + 1);
        }
    }

    pub(super) fn send(&self, output: &EventOutput, time: *const c_void) {
        if self.length > LIST_HEAD {
            // SAFETY: the time starts with the number of the first frame.
            let sample = unsafe { time.cast::<f64>().as_ref() };
            let sample = sample.map_or(0, |sample| *sample as i64);
            output.0.call((sample, 0, self.words.as_ptr().cast()));
        }
    }
}

pub(super) fn transport(host: &HostCallbacks, sample_rate: f64) -> Transport {
    let mut transport = Transport::default();
    let user = host.user;
    let (mut beat, mut tempo) = (0.0, 0.0);
    if let Some(ask) = host.beat_and_tempo {
        // SAFETY: the host gave this function for its own argument, and all targets are writable.
        if unsafe { ask(user, &mut beat, &mut tempo) } == OK {
            transport.beats = Some(beat);
            transport.tempo = Some(tempo).filter(|tempo| *tempo > 0.0);
        }
    }
    let (mut next, mut count, mut unit, mut bar) = (0, 0.0, 0, 0.0);
    if let Some(ask) = host.musical_time {
        // SAFETY: as above.
        if unsafe { ask(user, &mut next, &mut count, &mut unit, &mut bar) } == OK {
            transport.bar_start = Some(bar);
            transport.time_signature =
                (count >= 1.0 && unit > 0).then_some((count as u16, unit as u16));
        }
    }
    let (mut playing, mut recording, mut changed, mut looping) = (0, 0, 0, 0);
    let (mut sample, mut loop_start, mut loop_end) = (0.0, 0.0, 0.0);
    let status = if let Some(ask) = host.transport_and_recording {
        // SAFETY: as above.
        let status = unsafe {
            ask(
                user,
                &mut playing,
                &mut recording,
                &mut changed,
                &mut sample,
                &mut looping,
                &mut loop_start,
                &mut loop_end,
            )
        };
        transport.recording = (status == OK).then_some(recording != 0);
        status
    } else if let Some(ask) = host.transport {
        // SAFETY: as above.
        unsafe {
            ask(
                user,
                &mut playing,
                &mut changed,
                &mut sample,
                &mut looping,
                &mut loop_start,
                &mut loop_end,
            )
        }
    } else {
        return transport;
    };
    if status == OK {
        transport.playing = Some(playing != 0);
        transport.seconds = Some(sample / sample_rate);
        transport.loop_beats =
            (looping != 0 && loop_end > loop_start).then_some((loop_start, loop_end));
    }
    transport
}
