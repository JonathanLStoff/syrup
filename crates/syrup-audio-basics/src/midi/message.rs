/// A MIDI 1.0 channel or system message, without SysEx data.
/// Channels run from 0 to 15.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiMessage {
    NoteOff {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    PolyPressure {
        channel: u8,
        note: u8,
        pressure: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    ProgramChange {
        channel: u8,
        program: u8,
    },
    ChannelPressure {
        channel: u8,
        pressure: u8,
    },
    /// The bend from 0 to 16383, where 8192 is the centre.
    PitchBend {
        channel: u8,
        value: u16,
    },
    TimeCode(u8),
    SongPosition(u16),
    SongSelect(u8),
    TuneRequest,
    Clock,
    Start,
    Continue,
    Stop,
    ActiveSensing,
    Reset,
}

fn data_length(status: u8) -> Option<usize> {
    match status {
        0x80..=0xBF | 0xE0..=0xEF | 0xF2 => Some(2),
        0xC0..=0xDF | 0xF1 | 0xF3 => Some(1),
        0xF6 | 0xF8 | 0xFA..=0xFC | 0xFE | 0xFF => Some(0),
        _ => None,
    }
}

impl MidiMessage {
    /// Reads one complete message, or `None` if the bytes are not exactly one.
    /// A note-on with velocity 0 becomes a note-off, as the MIDI specification defines.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (&status, data) = bytes.split_first()?;
        if data.len() != data_length(status)? || data.iter().any(|byte| *byte > 0x7F) {
            return None;
        }
        let first = data.first().copied().unwrap_or(0);
        let second = data.get(1).copied().unwrap_or(0);
        let pair = u16::from(first) | u16::from(second) << 7;
        let channel = status & 0x0F;
        Some(match status {
            0x80..=0x8F => Self::NoteOff {
                channel,
                note: first,
                velocity: second,
            },
            0x90..=0x9F if second == 0 => Self::NoteOff {
                channel,
                note: first,
                velocity: 64,
            },
            0x90..=0x9F => Self::NoteOn {
                channel,
                note: first,
                velocity: second,
            },
            0xA0..=0xAF => Self::PolyPressure {
                channel,
                note: first,
                pressure: second,
            },
            0xB0..=0xBF => Self::ControlChange {
                channel,
                controller: first,
                value: second,
            },
            0xC0..=0xCF => Self::ProgramChange {
                channel,
                program: first,
            },
            0xD0..=0xDF => Self::ChannelPressure {
                channel,
                pressure: first,
            },
            0xE0..=0xEF => Self::PitchBend {
                channel,
                value: pair,
            },
            0xF1 => Self::TimeCode(first),
            0xF2 => Self::SongPosition(pair),
            0xF3 => Self::SongSelect(first),
            0xF6 => Self::TuneRequest,
            0xF8 => Self::Clock,
            0xFA => Self::Start,
            0xFB => Self::Continue,
            0xFC => Self::Stop,
            0xFE => Self::ActiveSensing,
            0xFF => Self::Reset,
            _ => return None,
        })
    }

    /// The message as bytes, with how many of them are used.
    /// Values outside the MIDI range lose their extra bits.
    pub fn to_bytes(self) -> ([u8; 3], usize) {
        let voice = |status: u8, channel: u8, first: u8, second: u8| {
            [status | (channel & 0x0F), first & 0x7F, second & 0x7F]
        };
        let split = |value: u16| ((value & 0x7F) as u8, ((value >> 7) & 0x7F) as u8);
        let bytes = match self {
            Self::NoteOff {
                channel,
                note,
                velocity,
            } => voice(0x80, channel, note, velocity),
            Self::NoteOn {
                channel,
                note,
                velocity,
            } => voice(0x90, channel, note, velocity),
            Self::PolyPressure {
                channel,
                note,
                pressure,
            } => voice(0xA0, channel, note, pressure),
            Self::ControlChange {
                channel,
                controller,
                value,
            } => voice(0xB0, channel, controller, value),
            Self::ProgramChange { channel, program } => voice(0xC0, channel, program, 0),
            Self::ChannelPressure { channel, pressure } => voice(0xD0, channel, pressure, 0),
            Self::PitchBend { channel, value } => {
                let (low, high) = split(value);
                voice(0xE0, channel, low, high)
            }
            Self::TimeCode(value) => [0xF1, value & 0x7F, 0],
            Self::SongPosition(value) => {
                let (low, high) = split(value);
                [0xF2, low, high]
            }
            Self::SongSelect(value) => [0xF3, value & 0x7F, 0],
            Self::TuneRequest => [0xF6, 0, 0],
            Self::Clock => [0xF8, 0, 0],
            Self::Start => [0xFA, 0, 0],
            Self::Continue => [0xFB, 0, 0],
            Self::Stop => [0xFC, 0, 0],
            Self::ActiveSensing => [0xFE, 0, 0],
            Self::Reset => [0xFF, 0, 0],
        };
        (bytes, 1 + data_length(bytes[0]).unwrap_or(0))
    }

    /// The channel of a voice message, or `None` for system messages.
    pub fn channel(self) -> Option<u8> {
        match self {
            Self::NoteOff { channel, .. }
            | Self::NoteOn { channel, .. }
            | Self::PolyPressure { channel, .. }
            | Self::ControlChange { channel, .. }
            | Self::ProgramChange { channel, .. }
            | Self::ChannelPressure { channel, .. }
            | Self::PitchBend { channel, .. } => Some(channel),
            _ => None,
        }
    }
}

/// Turns a raw MIDI byte stream into messages, following running status and SysEx.
#[derive(Clone, Debug)]
pub struct StreamParser {
    status: u8,
    data: [u8; 2],
    received: usize,
    in_sysex: bool,
    sysex: Vec<u8>,
    overflowed: bool,
}

impl StreamParser {
    /// `max_sysex` bytes are reserved now. Longer SysEx messages are dropped.
    pub fn new(max_sysex: usize) -> Self {
        Self {
            status: 0,
            data: [0; 2],
            received: 0,
            in_sysex: false,
            sysex: Vec::with_capacity(max_sysex),
            overflowed: false,
        }
    }

    /// Feeds bytes in without allocating. SysEx is reported without its F0 and F7 bytes.
    pub fn feed(
        &mut self,
        bytes: &[u8],
        mut message: impl FnMut(MidiMessage),
        mut sysex: impl FnMut(&[u8]),
    ) {
        for &byte in bytes {
            match byte {
                0xF8..=0xFF => {
                    if let Some(found) = MidiMessage::from_bytes(&[byte]) {
                        message(found);
                    }
                }
                0xF0 => {
                    self.in_sysex = true;
                    self.overflowed = false;
                    self.sysex.clear();
                    self.status = 0;
                }
                0xF7 => {
                    if self.in_sysex && !self.overflowed {
                        sysex(&self.sysex);
                    }
                    self.in_sysex = false;
                    self.status = 0;
                }
                0x80.. => {
                    self.in_sysex = false;
                    self.received = 0;
                    self.status = byte;
                    if data_length(byte) == Some(0) {
                        if let Some(found) = MidiMessage::from_bytes(&[byte]) {
                            message(found);
                        }
                        self.status = 0;
                    }
                }
                _ if self.in_sysex => {
                    if self.sysex.len() < self.sysex.capacity() {
                        self.sysex.push(byte);
                    } else {
                        self.overflowed = true;
                    }
                }
                _ => {
                    let Some(length @ 1..) = data_length(self.status) else {
                        continue;
                    };
                    self.data[self.received] = byte;
                    self.received += 1;
                    if self.received == length {
                        let whole = [self.status, self.data[0], self.data[1]];
                        if let Some(found) = MidiMessage::from_bytes(&whole[..=length]) {
                            message(found);
                        }
                        self.received = 0;
                        if self.status >= 0xF0 {
                            self.status = 0;
                        }
                    }
                }
            }
        }
    }
}
