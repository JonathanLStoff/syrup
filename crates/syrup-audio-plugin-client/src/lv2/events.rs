use std::ptr;

use syrup_audio_basics::midi::{MidiMessage, Ump};
use syrup_audio_processors_headless::Transport;

use super::abi::{Atom, EventHead, Sequence, Urids};
use crate::render::{Incoming, Outgoing};

const SYSEX: u8 = 0xF0;

fn padded(size: usize) -> usize {
    size.next_multiple_of(8)
}

/// The events of a sequence from the host.
pub(super) struct Events<'a> {
    bytes: &'a [u8],
}

/// Splits a value with a size in front off the bytes. `T` ends with its [`Atom`].
///
/// # Safety
///
/// `T` must be one of the plain structs of LV2.
unsafe fn split<'a, T: Copy>(
    bytes: &mut &'a [u8],
    atom: impl Fn(&T) -> Atom,
) -> Option<(T, &'a [u8])> {
    let head = bytes.get(..size_of::<T>())?;
    // SAFETY: there are enough bytes, and the caller promises that any will do.
    let head = unsafe { head.as_ptr().cast::<T>().read_unaligned() };
    let end = size_of::<T>().checked_add(atom(&head).size as usize)?;
    let body = bytes.get(size_of::<T>()..end)?;
    *bytes = bytes.get(padded(end)..).unwrap_or_default();
    Some((head, body))
}

impl<'a> Events<'a> {
    /// # Safety
    ///
    /// `sequence` must be null or an atom from the host that stays valid for `'a`.
    pub(super) unsafe fn new(sequence: *const Sequence, urids: &Urids) -> Self {
        // SAFETY: the host passes a valid atom, whose size counts the bytes after its head.
        unsafe {
            let bytes = match sequence.as_ref() {
                Some(head) if head.atom.kind == urids.sequence && head.atom.size > 8 => {
                    let size = head.atom.size as usize - 8;
                    std::slice::from_raw_parts(sequence.add(1).cast::<u8>(), size)
                }
                _ => &[],
            };
            Self { bytes }
        }
    }
}

impl<'a> Iterator for Events<'a> {
    type Item = (i64, u32, &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        // SAFETY: this is a plain struct of LV2.
        let (head, body) = unsafe { split(&mut self.bytes, |head: &EventHead| head.body) }?;
        Some((head.frames, head.body.kind, body))
    }
}

/// Reads one event as its meaning.
pub(super) fn read<'a>(
    kind: u32,
    body: &'a [u8],
    urids: &Urids,
    sample_rate: f64,
) -> Option<Incoming<'a>> {
    if kind == urids.midi {
        return if body.first() == Some(&SYSEX) {
            Some(Incoming::Sysex(body))
        } else {
            let message = MidiMessage::from_bytes(body)?;
            Some(Incoming::Midi(Ump::from_midi1(0, message)))
        };
    }
    let is_object = kind == urids.object || kind == urids.blank;
    if is_object && body.get(4..8)? == urids.position.to_ne_bytes() {
        return Some(Incoming::Transport(transport(
            body.get(8..)?,
            urids,
            sample_rate,
        )));
    }
    None
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Property {
    key: u32,
    context: u32,
    value: Atom,
}

fn number(kind: u32, body: &[u8], urids: &Urids) -> Option<f64> {
    if kind == urids.float {
        Some(f64::from(f32::from_ne_bytes(body.try_into().ok()?)))
    } else if kind == urids.double {
        Some(f64::from_ne_bytes(body.try_into().ok()?))
    } else if kind == urids.int {
        Some(f64::from(i32::from_ne_bytes(body.try_into().ok()?)))
    } else if kind == urids.long {
        Some(i64::from_ne_bytes(body.try_into().ok()?) as f64)
    } else {
        None
    }
}

fn transport(mut properties: &[u8], urids: &Urids, sample_rate: f64) -> Transport {
    let [
        mut bar,
        mut bar_beat,
        mut beat,
        mut unit,
        mut per_bar,
        mut tempo,
        mut frame,
        mut speed,
    ] = [None; 8];
    let mut next = || {
        // SAFETY: this is a plain struct of LV2.
        unsafe { split(&mut properties, |property: &Property| property.value) }
    };
    while let Some((property, body)) = next() {
        let value = number(property.value.kind, body, urids).filter(|value| value.is_finite());
        for (key, target) in [
            (urids.bar, &mut bar),
            (urids.bar_beat, &mut bar_beat),
            (urids.beat, &mut beat),
            (urids.beat_unit, &mut unit),
            (urids.beats_per_bar, &mut per_bar),
            (urids.tempo, &mut tempo),
            (urids.frame, &mut frame),
            (urids.speed, &mut speed),
        ] {
            if property.key == key {
                *target = value;
            }
        }
    }
    let quarters = 4.0 / unit.filter(|unit| *unit >= 1.0).unwrap_or(4.0);
    let from_bar = || Some(bar? * per_bar? + bar_beat?);
    let beat = beat.or_else(from_bar).map(|beat| beat * quarters);
    Transport {
        playing: speed.map(|speed| speed != 0.0),
        tempo: tempo.map(|tempo| tempo * quarters),
        time_signature: per_bar
            .zip(unit)
            .map(|(count, unit)| (count as u16, unit as u16)),
        beats: beat,
        seconds: frame.map(|frame| frame / sample_rate),
        bar_start: beat
            .zip(bar_beat)
            .map(|(beat, passed)| beat - passed * quarters),
        ..Transport::default()
    }
}

/// The transport this many frames later, in the bar that plays then.
pub(super) fn advanced(transport: Transport, frames: usize, sample_rate: f64) -> Transport {
    let mut later = transport.advanced(frames, sample_rate);
    if let (Some(beats), Some(start), Some((count, unit))) =
        (later.beats, later.bar_start, later.time_signature)
    {
        let bar = f64::from(count) * 4.0 / f64::from(unit.max(1));
        if bar > 0.0 {
            later.bar_start = Some(start + ((beats - start) / bar).floor() * bar);
        }
    }
    later
}

/// Writes events into a sequence of the host.
pub(super) struct Writer {
    sequence: *mut Sequence,
    capacity: usize,
    size: usize,
    urids: Urids,
}

impl Writer {
    /// # Safety
    ///
    /// `sequence` must be null or an output of the host that nothing else uses while this exists.
    /// The size in its head says how much fits, as LV2 defines.
    pub(super) unsafe fn new(sequence: *mut Sequence, urids: Urids) -> Self {
        let mut writer = Self {
            sequence,
            capacity: 0,
            size: 0,
            urids,
        };
        // SAFETY: the caller promises that a sequence that is not null is writable.
        if let Some(head) = unsafe { sequence.as_mut() } {
            writer.capacity = head.atom.size as usize;
            writer.size = 8;
            if writer.capacity >= writer.size {
                (head.unit, head.pad) = (0, 0);
            }
            head.atom = Atom {
                size: writer.size.min(writer.capacity) as u32,
                kind: urids.sequence,
            };
        }
        writer
    }

    fn add(&mut self, frame: u32, kind: u32, body: &[u8]) {
        let end = self.size + size_of::<EventHead>() + padded(body.len());
        if end > self.capacity {
            return;
        }
        let head = EventHead {
            frames: i64::from(frame),
            body: Atom {
                size: body.len() as u32,
                kind,
            },
        };
        // SAFETY: the event ends within the capacity, which counts from behind the atom. The two
        // areas are apart, because the body belongs to the plugin.
        unsafe {
            let start = self
                .sequence
                .cast::<u8>()
                .add(size_of::<Atom>() + self.size);
            start.cast::<EventHead>().write_unaligned(head);
            let target = start.add(size_of::<EventHead>());
            ptr::copy_nonoverlapping(body.as_ptr(), target, body.len());
            (*self.sequence).atom.size = end as u32;
        }
        self.size = end;
    }

    /// Tells the host that the project has something new to save.
    pub(super) fn state_changed(&mut self) {
        let [low, high] = [0, self.urids.state_changed].map(u32::to_ne_bytes);
        let mut body = [0; 8];
        body[..4].copy_from_slice(&low);
        body[4..].copy_from_slice(&high);
        self.add(0, self.urids.object, &body);
    }

    /// `start` is the first frame of the part of the block that the renderer worked on.
    pub(super) fn add_all(&mut self, start: u32, outgoing: Outgoing<'_>) {
        for event in outgoing.midi.events() {
            let frame = start + outgoing.start + event.frame;
            if let Some(message) = event.midi1() {
                let (bytes, length) = message.to_bytes();
                self.add(frame, self.urids.midi, &bytes[..length]);
            } else if let Some(bytes) = outgoing.sysex.push(&event.packet) {
                self.add(frame, self.urids.midi, bytes);
            }
        }
    }
}
