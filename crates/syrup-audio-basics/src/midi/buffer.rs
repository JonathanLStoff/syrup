use super::{MidiMessage, Ump};

/// A packet and the frame in the block where it happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiEvent {
    pub frame: u32,
    pub packet: Ump,
}

impl MidiEvent {
    /// The event as MIDI 1.0, or `None` when MIDI 1.0 cannot express it.
    pub fn midi1(&self) -> Option<MidiMessage> {
        self.packet.to_midi1()
    }
}

/// Events for one block, ordered by frame, in memory reserved up front.
#[derive(Clone, Debug)]
pub struct EventBuffer {
    events: Vec<MidiEvent>,
    limit: usize,
    overflowed: bool,
}

impl EventBuffer {
    pub fn with_capacity(events: usize) -> Self {
        Self {
            events: Vec::with_capacity(events),
            limit: events,
            overflowed: false,
        }
    }

    /// Inserts an event after any others at the same frame.
    /// Returns `false` and marks the buffer as overflowed when it is full.
    pub fn push(&mut self, frame: u32, packet: Ump) -> bool {
        if self.events.len() >= self.limit {
            self.overflowed = true;
            return false;
        }
        let index = self.events.partition_point(|event| event.frame <= frame);
        self.events.insert(index, MidiEvent { frame, packet });
        true
    }

    pub fn push_midi1(&mut self, frame: u32, message: MidiMessage) -> bool {
        self.push(frame, Ump::from_midi1(0, message))
    }

    /// Whether events were dropped since the last [`EventBuffer::clear`].
    pub fn overflowed(&self) -> bool {
        self.overflowed
    }

    pub fn clear(&mut self) {
        self.events.clear();
        self.overflowed = false;
    }

    /// Moves every event at or after `frame` into `later`, counting its frames from there.
    /// `later` is cleared first.
    pub fn split_off_into(&mut self, frame: u32, later: &mut Self) {
        later.clear();
        let index = self.events.partition_point(|event| event.frame < frame);
        for event in &self.events[index..] {
            later.push(event.frame - frame, event.packet);
        }
        self.events.truncate(index);
    }

    pub fn events(&self) -> &[MidiEvent] {
        &self.events
    }
}

/// An offset that the host adds to a parameter for some notes only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteModulation {
    pub frame: u32,
    /// The number of the parameter.
    pub parameter: usize,
    /// `None` stands for every channel.
    pub channel: Option<u8>,
    /// The note number. `None` stands for every note.
    pub note: Option<u8>,
    /// The offset in the units of the parameter. It replaces the one before.
    pub amount: f64,
}

impl NoteModulation {
    pub fn applies_to(&self, channel: u8, note: u8) -> bool {
        self.channel.is_none_or(|wanted| wanted == channel)
            && self.note.is_none_or(|wanted| wanted == note)
    }
}
