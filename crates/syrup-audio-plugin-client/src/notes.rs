use syrup_audio_basics::midi::{NoteController, Ump};

const CAPACITY: usize = 512;

/// How a host names the notes that an event is for.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct NoteAddress {
    pub(crate) id: Option<i32>,
    pub(crate) channel: Option<u8>,
    pub(crate) key: Option<u8>,
}

/// What a host changes for one note.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Expression {
    /// A gain, where 1 changes nothing.
    Volume(f64),
    /// From 0 on the left to 1 on the right.
    Pan(f64),
    /// In semitones from the key.
    Tuning(f64),
    Vibrato(f64),
    Loudness(f64),
    Brightness(f64),
    #[cfg(feature = "format-clap")]
    Pressure(f64),
}

fn wide(value: f64) -> u32 {
    (value.clamp(0.0, 1.0) * f64::from(u32::MAX)).round() as u32
}

fn wide_with_middle(value: f64) -> u32 {
    let offset = (value.clamp(0.0, 1.0) - 0.5) * 2.0;
    let half = if offset > 0.0 {
        2_147_483_647.0
    } else {
        2_147_483_648.0
    };
    (offset * half + 2_147_483_648.0).round() as u32
}

impl Expression {
    fn packet(self, channel: u8, key: u8) -> Ump {
        let (controller, value) = match self {
            Self::Volume(gain) => (
                NoteController::Volume,
                wide_with_middle(gain.max(0.0).sqrt() / 2.0),
            ),
            Self::Pan(value) => (NoteController::Pan, wide_with_middle(value)),
            Self::Tuning(semitones) => {
                let pitch = (f64::from(key) + semitones).max(0.0) * f64::from(1 << 25);
                (NoteController::Pitch, pitch.round() as u32)
            }
            Self::Vibrato(value) => (NoteController::Vibrato, wide(value)),
            Self::Loudness(value) => (NoteController::Expression, wide(value)),
            Self::Brightness(value) => (NoteController::Brightness, wide(value)),
            #[cfg(feature = "format-clap")]
            Self::Pressure(value) => return Ump::poly_pressure(0, channel, key, wide(value)),
        };
        Ump::per_note_controller(0, channel, key, controller, value)
    }
}

/// A note that the host started, with the host's own number for it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HostNote {
    pub(crate) id: Option<i32>,
    pub(crate) channel: u8,
    pub(crate) key: u8,
    is_held: bool,
}

/// The notes that may still sound, oldest first.
pub(crate) struct HostNotes(Vec<HostNote>);

impl HostNotes {
    pub(crate) fn new() -> Self {
        Self(Vec::with_capacity(CAPACITY))
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    pub(crate) fn start(&mut self, id: Option<i32>, channel: u8, key: u8) {
        if self.0.len() == CAPACITY {
            self.0.remove(0);
        }
        self.0.push(HostNote {
            id,
            channel,
            key,
            is_held: true,
        });
    }

    pub(crate) fn release(&mut self, channel: u8, key: u8) {
        for note in &mut self.0 {
            if (note.channel, note.key) == (channel, key) {
                note.is_held = false;
            }
        }
    }

    /// Fills in the channel and key of a note that the host names by its number only. Returns
    /// `None` for a number that is not known.
    pub(crate) fn locate(&self, address: NoteAddress) -> Option<NoteAddress> {
        let (Some(id), None) = (address.id, address.key) else {
            return Some(address);
        };
        let note = self.0.iter().rev().find(|note| note.id == Some(id))?;
        Some(NoteAddress {
            id: address.id,
            channel: Some(note.channel),
            key: Some(note.key),
        })
    }

    /// Calls `send` with a packet for each note at the address.
    pub(crate) fn express(
        &self,
        address: NoteAddress,
        expression: Expression,
        mut send: impl FnMut(Ump),
    ) {
        let Some(address) = self.locate(address) else {
            return;
        };
        if let (Some(channel), Some(key)) = (address.channel, address.key) {
            send(expression.packet(channel, key));
            return;
        }
        let is_wanted = |note: &&HostNote| {
            note.is_held
                && address
                    .channel
                    .is_none_or(|channel| channel == note.channel)
                && address.key.is_none_or(|key| key == note.key)
        };
        for note in self.0.iter().filter(is_wanted) {
            send(expression.packet(note.channel, note.key));
        }
    }

    /// Removes the oldest note on a key once its sound has ended. Returns `None` if the host would
    /// take the message for a newer note that still sounds.
    pub(crate) fn end(&mut self, channel: u8, key: u8) -> Option<HostNote> {
        let is_same = |note: &HostNote| (note.channel, note.key) == (channel, key);
        let ended = self.0.remove(self.0.iter().position(is_same)?);
        (ended.id.is_some() || !self.0.iter().any(is_same)).then_some(ended)
    }
}
