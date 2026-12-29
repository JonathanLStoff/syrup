use super::MidiMessage;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum UmpError {
    #[error("a packet of this type has {expected} words but got {actual}")]
    WordCount { expected: usize, actual: usize },
}

/// One Universal MIDI Packet of one to four words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ump {
    words: [u32; 4],
}

/// The registered per-note controllers of MIDI 2.0 that SYRUP uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum NoteController {
    /// The pitch in semitones, with 7 whole bits and 25 bits after the point.
    Pitch = 3,
    /// The square root of the gain. The middle is 0 dB and the top is +12 dB.
    Volume = 7,
    Pan = 10,
    Expression = 11,
    Brightness = 74,
    Vibrato = 77,
}

/// Puts the packets of system exclusive messages together again.
///
/// Finished messages stay in memory until [`SysexCollector::clear`].
#[derive(Debug)]
pub struct SysexCollector {
    bytes: Vec<u8>,
    start: usize,
    is_open: bool,
}

impl SysexCollector {
    /// Holds this many bytes between two calls of [`SysexCollector::clear`].
    pub fn with_capacity(bytes: usize) -> Self {
        Self {
            bytes: Vec::with_capacity(bytes),
            start: 0,
            is_open: false,
        }
    }

    /// Forgets the finished messages. One that is still incomplete stays.
    pub fn clear(&mut self) {
        self.bytes.copy_within(self.start.., 0);
        self.bytes.truncate(self.bytes.len() - self.start);
        self.start = 0;
    }

    /// Adds a packet and returns the message that it finishes, with its `F0` and `F7`. Messages
    /// that do not fit are lost. Other packets are ignored.
    pub fn push(&mut self, packet: &Ump) -> Option<&[u8]> {
        let word = packet.words[0];
        if packet.message_type() != TYPE_SYSEX {
            return None;
        }
        let status = word >> 20 & 0xF;
        if matches!(status, SYSEX_WHOLE | SYSEX_START) {
            self.bytes.truncate(self.start);
            self.is_open = self.add(&[0xF0]);
        }
        let data = packet.words[1].to_be_bytes();
        let all = [
            (word >> 8) as u8,
            word as u8,
            data[0],
            data[1],
            data[2],
            data[3],
        ];
        let count = ((word >> 16 & 0xF) as usize).min(SYSEX_BYTES);
        self.is_open = self.is_open && self.add(&all[..count]);
        if !matches!(status, SYSEX_WHOLE | SYSEX_END) || !self.is_open || !self.add(&[0xF7]) {
            return None;
        }
        self.is_open = false;
        let start = std::mem::replace(&mut self.start, self.bytes.len());
        Some(&self.bytes[start..])
    }

    fn add(&mut self, bytes: &[u8]) -> bool {
        let fits = self.bytes.len() + bytes.len() <= self.bytes.capacity();
        if fits {
            self.bytes.extend_from_slice(bytes);
        } else {
            self.bytes.truncate(self.start);
        }
        fits
    }
}

const SYSEX_BYTES: usize = 6;
const SYSEX_WHOLE: u32 = 0;
const SYSEX_START: u32 = 1;
const SYSEX_MIDDLE: u32 = 2;
const SYSEX_END: u32 = 3;
const TYPE_SYSTEM: u32 = 0x1;
const TYPE_MIDI1: u32 = 0x2;
const TYPE_SYSEX: u32 = 0x3;
const TYPE_MIDI2: u32 = 0x4;

fn words_for(message_type: u32) -> usize {
    match message_type {
        0x0..=0x2 | 0x6 | 0x7 => 1,
        0x3 | 0x4 | 0x8..=0xA => 2,
        0xB | 0xC => 3,
        _ => 4,
    }
}

fn scale_up(value: u32, from: u32, to: u32) -> u32 {
    let shifted = value << (to - from);
    if value <= 1 << (from - 1) {
        return shifted;
    }
    let repeat_bits = from - 1;
    let repeat = value & ((1 << repeat_bits) - 1);
    let mut result = shifted;
    let mut position = i64::from(to - from) - i64::from(repeat_bits);
    while position > -i64::from(repeat_bits) {
        result |= if position >= 0 {
            repeat << position
        } else {
            repeat >> -position
        };
        position -= i64::from(repeat_bits);
    }
    result
}

fn voice2(group: u8, status: u32, channel: u8, index: u32, data: u32) -> Ump {
    Ump {
        words: [
            TYPE_MIDI2 << 28
                | u32::from(group & 0xF) << 24
                | status << 20
                | u32::from(channel & 0xF) << 16
                | index,
            data,
            0,
            0,
        ],
    }
}

impl Ump {
    pub fn new(words: &[u32]) -> Result<Self, UmpError> {
        let expected = words.first().map_or(1, |word| words_for(word >> 28));
        if words.len() != expected {
            return Err(UmpError::WordCount {
                expected,
                actual: words.len(),
            });
        }
        let mut packet = [0; 4];
        packet[..expected].copy_from_slice(words);
        Ok(Self { words: packet })
    }

    pub fn words(&self) -> &[u32] {
        &self.words[..words_for(self.message_type())]
    }

    pub fn message_type(&self) -> u32 {
        self.words[0] >> 28
    }

    /// Whether this is a part of a system exclusive message with bytes of 7 bits.
    pub fn is_sysex(&self) -> bool {
        self.message_type() == TYPE_SYSEX
    }

    pub fn group(&self) -> u8 {
        (self.words[0] >> 24 & 0xF) as u8
    }

    /// Wraps a MIDI 1.0 message without changing its resolution.
    pub fn from_midi1(group: u8, message: MidiMessage) -> Self {
        let (bytes, _) = message.to_bytes();
        let kind = if message.channel().is_some() {
            TYPE_MIDI1
        } else {
            TYPE_SYSTEM
        };
        let word = kind << 28
            | u32::from(group & 0xF) << 24
            | u32::from(bytes[0]) << 16
            | u32::from(bytes[1]) << 8
            | u32::from(bytes[2]);
        Self {
            words: [word, 0, 0, 0],
        }
    }

    /// A MIDI 2.0 note-on. A velocity of 0 is a real, silent note-on.
    pub fn note_on(group: u8, channel: u8, note: u8, velocity: u16) -> Self {
        voice2(
            group,
            0x9,
            channel,
            u32::from(note & 0x7F) << 8,
            u32::from(velocity) << 16,
        )
    }

    pub fn note_off(group: u8, channel: u8, note: u8, velocity: u16) -> Self {
        voice2(
            group,
            0x8,
            channel,
            u32::from(note & 0x7F) << 8,
            u32::from(velocity) << 16,
        )
    }

    pub fn control_change(group: u8, channel: u8, controller: u8, value: u32) -> Self {
        voice2(
            group,
            0xB,
            channel,
            u32::from(controller & 0x7F) << 8,
            value,
        )
    }

    /// A bend where `0x8000_0000` is the centre.
    pub fn pitch_bend(group: u8, channel: u8, value: u32) -> Self {
        voice2(group, 0xE, channel, 0, value)
    }

    pub fn per_note_pitch_bend(group: u8, channel: u8, note: u8, value: u32) -> Self {
        voice2(group, 0x6, channel, u32::from(note & 0x7F) << 8, value)
    }

    pub fn channel_pressure(group: u8, channel: u8, value: u32) -> Self {
        voice2(group, 0xD, channel, 0, value)
    }

    pub fn poly_pressure(group: u8, channel: u8, note: u8, value: u32) -> Self {
        voice2(group, 0xA, channel, u32::from(note & 0x7F) << 8, value)
    }

    /// A registered controller for one note. See [`NoteController`] for the numbers.
    pub fn per_note_controller(
        group: u8,
        channel: u8,
        note: u8,
        controller: NoteController,
        value: u32,
    ) -> Self {
        let index = u32::from(note & 0x7F) << 8 | controller as u32;
        voice2(group, 0x0, channel, index, value)
    }

    /// Cuts a system exclusive message into packets. `bytes` are those between `F0` and `F7`, and
    /// both may be there too.
    pub fn sysex(group: u8, bytes: &[u8]) -> impl Iterator<Item = Self> + '_ {
        let bytes = bytes.strip_prefix(&[0xF0]).unwrap_or(bytes);
        let bytes = bytes.strip_suffix(&[0xF7]).unwrap_or(bytes);
        let count = bytes.len().div_ceil(SYSEX_BYTES).max(1);
        (0..count).map(move |index| {
            let rest = &bytes[(index * SYSEX_BYTES).min(bytes.len())..];
            let part = &rest[..rest.len().min(SYSEX_BYTES)];
            Self::sysex_part(group, index == 0, index + 1 == count, part)
        })
    }

    /// One packet of a system exclusive message, with up to six of its bytes.
    pub fn sysex_part(group: u8, is_first: bool, is_last: bool, bytes: &[u8]) -> Self {
        let status = match (is_first, is_last) {
            (true, true) => SYSEX_WHOLE,
            (true, false) => SYSEX_START,
            (false, false) => SYSEX_MIDDLE,
            (false, true) => SYSEX_END,
        };
        let mut data = [0_u32; SYSEX_BYTES];
        for (to, from) in data.iter_mut().zip(bytes) {
            *to = u32::from(from & 0x7F);
        }
        Self {
            words: [
                TYPE_SYSEX << 28
                    | u32::from(group & 0xF) << 24
                    | status << 20
                    | (bytes.len().min(SYSEX_BYTES) as u32) << 16
                    | data[0] << 8
                    | data[1],
                data[2] << 24 | data[3] << 16 | data[4] << 8 | data[5],
                0,
                0,
            ],
        }
    }

    /// The first packet of a list of words, or `None` if they end too early.
    pub fn first_of(words: &[u32]) -> Option<Self> {
        let count = words_for(words.first()? >> 28);
        Self::new(words.get(..count)?).ok()
    }

    /// Whether this is a channel message with the resolution of MIDI 2.0.
    pub fn is_midi2(&self) -> bool {
        self.message_type() == TYPE_MIDI2
    }

    /// Raises a MIDI 1.0 voice packet to MIDI 2.0 resolution. Other packets are unchanged.
    pub fn upscaled(self) -> Self {
        if self.message_type() != TYPE_MIDI1 {
            return self;
        }
        let Some(message) = self.to_midi1() else {
            return self;
        };
        let group = self.group();
        let wide = |value: u8| scale_up(u32::from(value), 7, 32);
        let velocity16 = |value: u8| scale_up(u32::from(value), 7, 16) as u16;
        match message {
            MidiMessage::NoteOn {
                channel,
                note,
                velocity,
            } => Self::note_on(group, channel, note, velocity16(velocity)),
            MidiMessage::NoteOff {
                channel,
                note,
                velocity,
            } => Self::note_off(group, channel, note, velocity16(velocity)),
            MidiMessage::PolyPressure {
                channel,
                note,
                pressure,
            } => voice2(group, 0xA, channel, u32::from(note) << 8, wide(pressure)),
            MidiMessage::ControlChange {
                channel,
                controller,
                value,
            } => Self::control_change(group, channel, controller, wide(value)),
            MidiMessage::ProgramChange { channel, program } => {
                voice2(group, 0xC, channel, 0, u32::from(program) << 24)
            }
            MidiMessage::ChannelPressure { channel, pressure } => {
                voice2(group, 0xD, channel, 0, wide(pressure))
            }
            MidiMessage::PitchBend { channel, value } => {
                Self::pitch_bend(group, channel, scale_up(u32::from(value), 14, 32))
            }
            _ => self,
        }
    }

    /// The nearest MIDI 1.0 message, or `None` when MIDI 1.0 cannot express this packet.
    pub fn to_midi1(&self) -> Option<MidiMessage> {
        let word = self.words[0];
        let data = self.words[1];
        let status = (word >> 16 & 0xFF) as u8;
        let first = (word >> 8 & 0x7F) as u8;
        match self.message_type() {
            TYPE_SYSTEM | TYPE_MIDI1 => {
                let bytes = [status, first, (word & 0x7F) as u8];
                (1..=3).find_map(|length| MidiMessage::from_bytes(&bytes[..length]))
            }
            TYPE_MIDI2 => {
                let channel = status & 0x0F;
                let top7 = (data >> 25) as u8;
                Some(match status >> 4 {
                    0x8 => MidiMessage::NoteOff {
                        channel,
                        note: first,
                        velocity: top7,
                    },
                    0x9 => MidiMessage::NoteOn {
                        channel,
                        note: first,
                        velocity: top7.max(1),
                    },
                    0xA => MidiMessage::PolyPressure {
                        channel,
                        note: first,
                        pressure: top7,
                    },
                    0xB => MidiMessage::ControlChange {
                        channel,
                        controller: first,
                        value: top7,
                    },
                    0xC => MidiMessage::ProgramChange {
                        channel,
                        program: (data >> 24 & 0x7F) as u8,
                    },
                    0xD => MidiMessage::ChannelPressure {
                        channel,
                        pressure: top7,
                    },
                    0xE => MidiMessage::PitchBend {
                        channel,
                        value: (data >> 18) as u16,
                    },
                    _ => return None,
                })
            }
            _ => None,
        }
    }
}
