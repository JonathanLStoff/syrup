//! Plays notes with a fixed set of voices, for ordinary MIDI, MIDI 2.0 and MPE.

use syrup_audio_basics::midi::{EventBuffer, NoteController, NoteModulation, Ump};
use syrup_audio_basics::{ChannelsMut, SubBlock};

const NOTE_BEND_RANGE: f64 = 48.0;
const CHANNEL_BEND_RANGE: f64 = 2.0;

/// A note and everything the player does to it while it sounds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Note {
    pub number: u8,
    pub channel: u8,
    /// From 0 to 1.
    pub velocity: f32,
    /// Every pitch bend that applies to the note, in semitones.
    pub bend: f64,
    /// From 0 to 1.
    pub pressure: f32,
    /// The third dimension of MPE, controller 74, from 0 to 1.
    pub timbre: f32,
    /// The gain for this note, 1 when nobody changes it.
    pub gain: f32,
    /// From 0 on the left to 1 on the right.
    pub pan: f32,
    /// From 0 to 1, and 1 when nobody changes it.
    pub expression: f32,
    /// The depth from 0 to 1.
    pub vibrato: f32,
    note_bend: f64,
    note_pressure: f32,
    note_timbre: Option<f32>,
}

impl Note {
    /// The pitch in hertz, bend included, with A4 at 440 Hz.
    pub fn frequency(&self) -> f64 {
        440.0 * ((f64::from(self.number) - 69.0 + self.bend) / 12.0).exp2()
    }

    fn control(&mut self, controller: u32, data: u32) {
        const PITCH: u32 = NoteController::Pitch as u32;
        const VOLUME: u32 = NoteController::Volume as u32;
        const PAN: u32 = NoteController::Pan as u32;
        const EXPRESSION: u32 = NoteController::Expression as u32;
        const BRIGHTNESS: u32 = NoteController::Brightness as u32;
        const VIBRATO: u32 = NoteController::Vibrato as u32;
        match controller {
            PITCH => {
                let pitch = f64::from(data) / f64::from(1 << 25);
                self.note_bend = pitch - f64::from(self.number);
            }
            VOLUME => self.gain = (bipolar(data) as f32 + 1.0).powi(2),
            PAN => self.pan = bipolar(data) as f32 * 0.5 + 0.5,
            EXPRESSION => self.expression = unit(data),
            BRIGHTNESS => self.note_timbre = Some(unit(data)),
            VIBRATO => self.vibrato = unit(data),
            _ => {}
        }
    }
}

/// One sound generator. Every call but [`Voice::prepare`] comes on the audio thread and must not
/// allocate, lock or block.
pub trait Voice: Send {
    fn prepare(&mut self, sample_rate: f64, max_frames: usize);

    /// Starts a note. When the voice was taken from another note it may still sound, so begin
    /// from the current level to avoid a click.
    fn start(&mut self, note: &Note);

    /// The note's bend, pressure or timbre changed.
    fn change(&mut self, note: &Note) {
        let _ = note;
    }

    /// The host moves a parameter for this note only, by `amount` in the parameter's units. Every
    /// offset is 0 again when a note starts.
    fn modulate(&mut self, parameter: usize, amount: f64) {
        let _ = (parameter, amount);
    }

    /// The note ended. Fade out, and then return `false` from [`Voice::is_active`].
    fn release(&mut self);

    /// Falls silent at once.
    fn reset(&mut self);

    /// Adds sound to `audio`.
    fn render(&mut self, audio: &mut dyn ChannelsMut<f32>);
    fn is_active(&self) -> bool;

    /// How loud the voice is now. The quietest voice is taken first when none is free.
    fn level(&self) -> f32 {
        1.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Free,
    Held,
    Sustained,
    Released,
}

/// What a stealing rule can see of a voice.
#[derive(Clone, Copy, Debug)]
pub struct VoiceStatus {
    pub note: Note,
    /// Whether the key or the sustain pedal still holds the note.
    pub is_held: bool,
    /// Counts up with each note, so a lower number is an older note.
    pub order: u64,
    pub level: f32,
}

/// Picks the voice to take for a new note, or `None` to skip the note.
pub type Stealing = fn(&[VoiceStatus]) -> Option<usize>;

/// Takes the oldest released voice, then the quietest held one, but never the lowest held note
/// unless it is the only one.
pub fn steal_quietest(voices: &[VoiceStatus]) -> Option<usize> {
    let all = || voices.iter().enumerate();
    let released = all().filter(|(_, voice)| !voice.is_held);
    if let Some((index, _)) = released.min_by_key(|(_, voice)| voice.order) {
        return Some(index);
    }
    let lowest = all().min_by_key(|(_, voice)| (voice.note.number, voice.order));
    let lowest = lowest.map(|(index, _)| index);
    let others = all().filter(|(index, _)| Some(*index) != lowest);
    let quietest = others.min_by(|(_, left), (_, right)| {
        left.level
            .total_cmp(&right.level)
            .then(left.order.cmp(&right.order))
    });
    quietest.map(|(index, _)| index).or(lowest)
}

struct Slot<V> {
    voice: V,
    note: Note,
    state: State,
    order: u64,
}

#[derive(Clone, Copy)]
struct Channel {
    bend: f64,
    bend_range: f64,
    pressure: f32,
    timbre: f32,
    sustain: bool,
    parameter: (u8, u8),
}

/// The channels of MPE. A zone has one channel for the whole zone and one for each note.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MpeZones {
    /// Note channels above channel 1, from 0 to 15.
    pub lower: u8,
    /// Note channels below channel 16, from 0 to 15.
    pub upper: u8,
}

impl MpeZones {
    fn master(self, channel: u8) -> Option<u8> {
        if self.lower > 0 && channel <= self.lower {
            Some(0)
        } else if self.upper > 0 && channel >= 15 - self.upper {
            Some(15)
        } else {
            None
        }
    }

    /// Changes one zone. The other gives way when both want a channel.
    fn set(&mut self, is_lower: bool, members: u8) {
        let members = members.min(15);
        let room = 14u8.saturating_sub(members);
        if is_lower {
            self.lower = members;
            self.upper = self.upper.min(room);
        } else {
            self.upper = members;
            self.lower = self.lower.min(room);
        }
    }
}

/// Turns MIDI into sound with a fixed set of voices.
pub struct Synth<V> {
    slots: Vec<Slot<V>>,
    channels: [Channel; 16],
    zones: MpeZones,
    stealing: Stealing,
    statuses: Vec<VoiceStatus>,
    order: u64,
    /// The channels and numbers of notes that went silent and are not reported yet.
    ended: Vec<(u8, u8)>,
}

impl<V> std::fmt::Debug for Synth<V> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Synth")
            .field("voices", &self.slots.len())
            .field("zones", &self.zones)
            .finish_non_exhaustive()
    }
}

fn unit(data: u32) -> f32 {
    (f64::from(data) / f64::from(u32::MAX)) as f32
}

/// From -1 to 1, with exactly 0 in the middle.
fn bipolar(data: u32) -> f64 {
    let offset = f64::from(data) - 2_147_483_648.0;
    if offset > 0.0 {
        offset / 2_147_483_647.0
    } else {
        offset / 2_147_483_648.0
    }
}

impl<V: Voice> Synth<V> {
    pub fn new(voices: impl IntoIterator<Item = V>) -> Self {
        let slots: Vec<_> = voices
            .into_iter()
            .map(|voice| Slot {
                voice,
                note: Note::default(),
                state: State::Free,
                order: 0,
            })
            .collect();
        let mut synth = Self {
            statuses: Vec::with_capacity(slots.len()),
            ended: Vec::with_capacity(slots.len() + 1),
            slots,
            channels: [Channel {
                bend: 0.0,
                bend_range: CHANNEL_BEND_RANGE,
                pressure: 0.0,
                timbre: 0.5,
                sustain: false,
                parameter: (127, 127),
            }; 16],
            zones: MpeZones::default(),
            stealing: steal_quietest,
            order: 0,
        };
        synth.set_zones(MpeZones::default());
        synth
    }

    /// Sets up MPE. Controllers can also do this themselves with a configuration message.
    pub fn mpe(mut self, zones: MpeZones) -> Self {
        self.set_zones(zones);
        self
    }

    pub fn stealing(mut self, stealing: Stealing) -> Self {
        self.stealing = stealing;
        self
    }

    pub fn voices(&self) -> impl Iterator<Item = &V> {
        self.slots.iter().map(|slot| &slot.voice)
    }

    pub fn voices_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.slots.iter_mut().map(|slot| &mut slot.voice)
    }

    /// The notes that sound now, including those that fade out.
    pub fn notes(&self) -> impl Iterator<Item = &Note> {
        let active = self.slots.iter().filter(|slot| slot.state != State::Free);
        active.map(|slot| &slot.note)
    }

    fn set_zones(&mut self, zones: MpeZones) {
        self.zones = MpeZones::default();
        self.zones.set(false, zones.upper);
        self.zones.set(true, zones.lower);
        for index in 0..16u8 {
            let is_member = self
                .zones
                .master(index)
                .is_some_and(|master| master != index);
            self.channels[usize::from(index)].bend_range = if is_member {
                NOTE_BEND_RANGE
            } else {
                CHANNEL_BEND_RANGE
            };
        }
    }

    pub fn prepare(&mut self, sample_rate: f64, max_frames: usize) {
        for slot in &mut self.slots {
            slot.voice.prepare(sample_rate, max_frames);
        }
        self.reset();
    }

    pub fn reset(&mut self) {
        for slot in &mut self.slots {
            slot.voice.reset();
            slot.state = State::Free;
        }
        for channel in &mut self.channels {
            channel.reset();
        }
    }

    /// Plays the events and adds the sound to `audio`, exact to the sample.
    pub fn process(&mut self, audio: &mut dyn ChannelsMut<f32>, events: &EventBuffer) {
        self.play(audio, events, &[], &mut EventBuffer::with_capacity(0));
    }

    /// Like [`Synth::process`], and passes `modulations` to [`Voice::modulate`] at their frames.
    /// `ended` receives a note-off for each note whose sound has ended.
    pub fn play(
        &mut self,
        audio: &mut dyn ChannelsMut<f32>,
        events: &EventBuffer,
        modulations: &[NoteModulation],
        ended: &mut EventBuffer,
    ) {
        let frames = audio.frames();
        let mut position = 0;
        let mut modulations = modulations.iter().peekable();
        let mut events = events.events().iter().peekable();
        loop {
            let before = events.peek().map(|event| event.frame);
            let modulation = modulations
                .next_if(|modulation| before.is_none_or(|frame| modulation.frame < frame));
            let time = modulation.map(|modulation| modulation.frame).or(before);
            let Some(time) = time else {
                break;
            };
            let frame = (time as usize).min(frames);
            self.render(audio, position, frame);
            position = position.max(frame);
            self.report(ended, position.saturating_sub(1));
            if let Some(modulation) = modulation {
                self.modulate(modulation);
            } else if let Some(event) = events.next() {
                self.handle(event.packet);
                self.report(ended, frame);
            }
        }
        self.render(audio, position, frames);
        self.report(ended, frames.saturating_sub(1));
    }

    fn report(&mut self, ended: &mut EventBuffer, frame: usize) {
        for (channel, number) in self.ended.drain(..) {
            ended.push(frame as u32, Ump::note_off(0, channel, number, 0));
        }
    }

    /// Applies one offset now.
    pub fn modulate(&mut self, modulation: &NoteModulation) {
        for slot in &mut self.slots {
            if slot.state != State::Free
                && modulation.applies_to(slot.note.channel, slot.note.number)
            {
                slot.voice.modulate(modulation.parameter, modulation.amount);
            }
        }
    }

    fn render(&mut self, audio: &mut dyn ChannelsMut<f32>, from: usize, to: usize) {
        if from >= to {
            return;
        }
        let Ok(mut block) = SubBlock::new(audio, from..to) else {
            return;
        };
        for slot in self
            .slots
            .iter_mut()
            .filter(|slot| slot.state != State::Free)
        {
            slot.voice.render(&mut block);
            if !slot.voice.is_active() {
                slot.state = State::Free;
                end(&mut self.ended, slot.note.channel, slot.note.number);
            }
        }
    }

    /// Applies one message now.
    pub fn handle(&mut self, packet: Ump) {
        const MIDI1: u32 = 2;
        const MIDI2: u32 = 4;
        let was_midi1 = packet.message_type() == MIDI1;
        let packet = packet.upscaled();
        if packet.message_type() != MIDI2 {
            return;
        }
        let words = packet.words();
        let (word, data) = (words[0], words.get(1).copied().unwrap_or(0));
        let channel = (word >> 16 & 0xF) as u8;
        let number = (word >> 8 & 0x7F) as u8;
        let state = &mut self.channels[usize::from(channel)];
        match word >> 20 & 0xF {
            0x9 if data >> 16 > 0 || !was_midi1 => {
                self.note_on(channel, number, (data >> 16) as f32 / 65_535.0);
            }
            0x8 | 0x9 => self.note_off(channel, number),
            0xA => self.change_note(channel, number, |note| note.note_pressure = unit(data)),
            0x6 => self.change_note(channel, number, |note| {
                note.note_bend = bipolar(data) * NOTE_BEND_RANGE;
            }),
            0x0 => {
                let controller = word & 0xFF;
                self.change_note(channel, number, |note| {
                    note.control(controller, data);
                });
            }
            0xB => self.controller(channel, number, data),
            0x2 => self.registered(channel, (number, (word & 0x7F) as u8), data),
            0xD => {
                state.pressure = unit(data);
                self.refresh(channel);
            }
            0xE => {
                state.bend = bipolar(data);
                self.refresh(channel);
            }
            _ => {}
        }
    }

    fn controller(&mut self, channel: u8, number: u8, data: u32) {
        let state = &mut self.channels[usize::from(channel)];
        let value = (data >> 25) as u8;
        match number {
            6 => {
                let parameter = state.parameter;
                self.registered(channel, parameter, data);
            }
            64 => {
                state.sustain = value >= 64;
                if value < 64 {
                    self.lift_pedal(channel);
                }
            }
            74 => {
                state.timbre = unit(data);
                self.refresh(channel);
            }
            98 | 99 => state.parameter = (127, 127),
            100 => state.parameter.1 = value,
            101 => state.parameter.0 = value,
            120 => {
                for slot in &mut self.slots {
                    if slot.state != State::Free && reaches(self.zones, channel, slot.note.channel)
                    {
                        slot.voice.reset();
                        slot.state = State::Free;
                        end(&mut self.ended, slot.note.channel, slot.note.number);
                    }
                }
            }
            121 => {
                state.reset();
                self.lift_pedal(channel);
                self.refresh(channel);
            }
            123..=127 => {
                for slot in &mut self.slots {
                    if reaches(self.zones, channel, slot.note.channel) {
                        slot.release();
                    }
                }
            }
            _ => {}
        }
    }

    fn registered(&mut self, channel: u8, parameter: (u8, u8), data: u32) {
        let value = data >> 25;
        match parameter {
            (0, 0) => {
                let range = f64::from(value) + f64::from(data & 0x1FF_FFFF) / f64::from(1 << 25);
                let zones = self.zones;
                let is_member = |other: u8| {
                    let master = zones.master(channel);
                    let is_note_channel = master.is_some_and(|master| master != channel);
                    is_note_channel && zones.master(other) == master && Some(other) != master
                };
                for other in 0..16 {
                    if other == channel || is_member(other) {
                        self.channels[usize::from(other)].bend_range = range;
                    }
                }
                self.refresh(channel);
            }
            (0, 6) if channel == 0 || channel == 15 => {
                for slot in &mut self.slots {
                    slot.release();
                }
                let mut zones = self.zones;
                zones.set(channel == 0, value as u8);
                self.set_zones(zones);
            }
            _ => {}
        }
    }

    fn update(&self, note: &mut Note) {
        let own = &self.channels[usize::from(note.channel)];
        let master = self
            .zones
            .master(note.channel)
            .filter(|master| *master != note.channel);
        let (mut bend, mut pressure) = (own.bend * own.bend_range, own.pressure);
        if let Some(master) = master.map(|master| &self.channels[usize::from(master)]) {
            bend += master.bend * master.bend_range;
            pressure = pressure.max(master.pressure);
        }
        note.bend = bend + note.note_bend;
        note.pressure = pressure.max(note.note_pressure);
        note.timbre = note.note_timbre.unwrap_or(own.timbre);
    }

    /// Passes a channel's state on to every note it affects.
    fn refresh(&mut self, channel: u8) {
        for index in 0..self.slots.len() {
            let slot = &self.slots[index];
            if slot.state != State::Free && reaches(self.zones, channel, slot.note.channel) {
                self.update_slot(index);
            }
        }
    }

    fn update_slot(&mut self, index: usize) {
        let mut note = self.slots[index].note;
        self.update(&mut note);
        let slot = &mut self.slots[index];
        if note != slot.note {
            slot.note = note;
            slot.voice.change(&note);
        }
    }

    fn change_note(&mut self, channel: u8, number: u8, change: impl Fn(&mut Note)) {
        for index in 0..self.slots.len() {
            let slot = &mut self.slots[index];
            let is_same = (slot.note.channel, slot.note.number) == (channel, number);
            if is_same && matches!(slot.state, State::Held | State::Sustained) {
                let before = slot.note;
                change(&mut slot.note);
                let mut note = slot.note;
                self.update(&mut note);
                let slot = &mut self.slots[index];
                slot.note = note;
                if note != before {
                    slot.voice.change(&note);
                }
            }
        }
    }

    pub fn note_on(&mut self, channel: u8, number: u8, velocity: f32) {
        for slot in &mut self.slots {
            if (slot.note.channel, slot.note.number) == (channel, number) {
                slot.release();
            }
        }
        let free = self.slots.iter().position(|slot| slot.state == State::Free);
        let index = free.or_else(|| {
            self.statuses.clear();
            self.statuses
                .extend(self.slots.iter().map(|slot| VoiceStatus {
                    note: slot.note,
                    is_held: slot.state != State::Released,
                    order: slot.order,
                    level: slot.voice.level(),
                }));
            (self.stealing)(&self.statuses).filter(|index| *index < self.slots.len())
        });
        let Some(index) = index else {
            end(&mut self.ended, channel, number);
            return;
        };
        let mut note = Note {
            number,
            channel,
            velocity,
            gain: 1.0,
            pan: 0.5,
            expression: 1.0,
            ..Note::default()
        };
        self.update(&mut note);
        self.order += 1;
        let slot = &mut self.slots[index];
        if slot.state != State::Free {
            end(&mut self.ended, slot.note.channel, slot.note.number);
        }
        slot.note = note;
        slot.state = State::Held;
        slot.order = self.order;
        slot.voice.start(&note);
    }

    fn is_sustained(&self, channel: u8) -> bool {
        let master = self.zones.master(channel).unwrap_or(channel);
        self.channels[usize::from(master)].sustain || self.channels[usize::from(channel)].sustain
    }

    pub fn note_off(&mut self, channel: u8, number: u8) {
        let is_sustained = self.is_sustained(channel);
        for slot in &mut self.slots {
            let is_same = (slot.note.channel, slot.note.number) == (channel, number);
            if is_same && slot.state == State::Held {
                if is_sustained {
                    slot.state = State::Sustained;
                } else {
                    slot.release();
                }
            }
        }
    }

    fn lift_pedal(&mut self, channel: u8) {
        for index in 0..self.slots.len() {
            let slot = &self.slots[index];
            if slot.state == State::Sustained
                && reaches(self.zones, channel, slot.note.channel)
                && !self.is_sustained(slot.note.channel)
            {
                self.slots[index].release();
            }
        }
    }
}

/// Remembers a note whose sound has ended, if there is room.
fn end(ended: &mut Vec<(u8, u8)>, channel: u8, number: u8) {
    if ended.len() < ended.capacity() {
        ended.push((channel, number));
    }
}

/// Whether a message on one channel applies to notes on another.
fn reaches(zones: MpeZones, channel: u8, note_channel: u8) -> bool {
    channel == note_channel || zones.master(note_channel) == Some(channel)
}

impl Channel {
    fn reset(&mut self) {
        self.bend = 0.0;
        self.pressure = 0.0;
        self.timbre = 0.5;
        self.sustain = false;
        self.parameter = (127, 127);
    }
}

impl<V: Voice> Slot<V> {
    fn release(&mut self) {
        if matches!(self.state, State::Held | State::Sustained) {
            self.state = State::Released;
            self.voice.release();
        }
    }
}
