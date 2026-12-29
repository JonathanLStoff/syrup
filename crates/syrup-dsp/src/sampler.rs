//! Plays recordings from memory, for [`Synth`](crate::synth::Synth).

use std::ops::RangeInclusive;
use std::sync::Arc;

use syrup_audio_basics::{AudioBuffer, Channels, ChannelsMut, lagrange};

use crate::synth::{Note, Voice};
use crate::{Adsr, AdsrSettings, DspError, SmoothedValue};

const SMOOTHING: f64 = 0.005;
/// How long a voice fades out its old note when a new one takes it.
const STEAL_SECONDS: f64 = 0.004;

/// A recording and the keys that play it.
#[derive(Clone, Debug)]
pub struct SamplerSound {
    audio: AudioBuffer<f32>,
    sample_rate: f64,
    root: f64,
    keys: RangeInclusive<u8>,
    envelope: AdsrSettings,
}

impl SamplerSound {
    /// `root` is the MIDI note that plays the recording at its own pitch.
    pub fn new(audio: AudioBuffer<f32>, sample_rate: f64, root: f64) -> Result<Self, DspError> {
        let check = |name, value: f64, is_valid: bool| {
            let error = DspError::Parameter { name, value };
            (is_valid && value.is_finite()).then_some(()).ok_or(error)
        };
        check("sample_rate", sample_rate, sample_rate > 0.0)?;
        check("root", root, true)?;
        let channels = audio.channel_count();
        check("channels", channels as f64, channels > 0)?;
        Ok(Self {
            audio,
            sample_rate,
            root,
            keys: 0..=127,
            envelope: AdsrSettings {
                attack: 0.0,
                decay: 0.0,
                sustain: 1.0,
                release: 0.05,
            },
        })
    }

    /// The MIDI notes that play this sound.
    pub fn keys(mut self, keys: RangeInclusive<u8>) -> Self {
        self.keys = keys;
        self
    }

    /// The fade at the start and after the key comes up, in seconds.
    pub fn fades(mut self, attack: f64, release: f64) -> Self {
        self.envelope.attack = attack.max(0.0);
        self.envelope.release = release.max(0.0);
        self
    }

    pub fn audio(&self) -> &AudioBuffer<f32> {
        &self.audio
    }

    pub fn plays(&self, key: u8) -> bool {
        self.keys.contains(&key)
    }

    /// The samples of the recording in one sample of the output.
    fn speed(&self, note: &Note, sample_rate: f64) -> f64 {
        let semitones = f64::from(note.number) - self.root + note.bend;
        (semitones / 12.0).exp2() * self.sample_rate / sample_rate
    }

    /// Reads between two frames. Everything outside the recording is silence.
    fn read(&self, channel: usize, position: f64) -> f32 {
        let samples = self.audio.channel(channel);
        let whole = position as usize;
        let at = |offset: usize| {
            let index = (whole + offset).checked_sub(1);
            index
                .and_then(|index| samples.get(index))
                .copied()
                .unwrap_or(0.0)
        };
        lagrange([at(0), at(1), at(2), at(3)], position - whole as f64)
    }
}

/// One recording on its way to the end.
#[derive(Clone, Copy, Debug)]
struct Head {
    sound: usize,
    position: f64,
    speed: f64,
}

impl Head {
    /// The sound for one output channel. A mono output gets the average of every channel.
    fn read(&self, sound: &SamplerSound, output: usize, outputs: usize) -> f32 {
        let channels = sound.audio.channel_count();
        if outputs == 1 && channels > 1 {
            let sum: f32 = (0..channels)
                .map(|channel| sound.read(channel, self.position))
                .sum();
            return sum / channels as f32;
        }
        sound.read(output.min(channels - 1), self.position)
    }

    fn has_ended(&self, sound: &SamplerSound) -> bool {
        self.position >= sound.audio.frames() as f64
    }
}

/// A voice that plays the first [`SamplerSound`] with the key of the note.
///
/// It does not filter, so recordings played far above their own pitch can alias.
#[derive(Clone, Debug)]
pub struct SamplerVoice {
    sounds: Arc<[SamplerSound]>,
    sample_rate: f64,
    head: Option<Head>,
    envelope: Adsr,
    /// The pitch in semitones that [`Voice::change`] moves, and the gain on the left and right.
    pitch: SmoothedValue,
    gains: [SmoothedValue; 2],
    /// The note that this voice played before, its two gains and how much of it is left.
    old: Option<(Head, [f64; 2])>,
    fade: SmoothedValue,
}

fn gains(note: &Note) -> [f64; 2] {
    let gain = f64::from(note.velocity * note.gain * note.expression);
    let pan = f64::from(note.pan);
    [(1.0 - pan) * 2.0, pan * 2.0].map(|side| gain * side.min(1.0))
}

impl SamplerVoice {
    pub fn new(sounds: Arc<[SamplerSound]>) -> Self {
        Self {
            sounds,
            sample_rate: 48_000.0,
            head: None,
            envelope: Adsr::new(48_000.0, AdsrSettings::default()),
            pitch: SmoothedValue::new(0.0),
            gains: [0, 1].map(|_| SmoothedValue::new(0.0)),
            old: None,
            fade: SmoothedValue::new(0.0),
        }
    }

    /// Plays other sounds from now on, and falls silent. It returns the sounds it had, so that
    /// another thread can free their memory.
    pub fn set_sounds(&mut self, sounds: Arc<[SamplerSound]>) -> Arc<[SamplerSound]> {
        self.reset();
        std::mem::replace(&mut self.sounds, sounds)
    }
}

impl Voice for SamplerVoice {
    fn prepare(&mut self, sample_rate: f64, _max_frames: usize) {
        self.sample_rate = sample_rate;
        self.envelope = Adsr::new(sample_rate, AdsrSettings::default());
        for value in self.gains.iter_mut().chain([&mut self.pitch]) {
            value.prepare(sample_rate, SMOOTHING);
        }
        self.fade.prepare(sample_rate, STEAL_SECONDS);
        self.reset();
    }

    fn start(&mut self, note: &Note) {
        if let Some(mut head) = self.head.take() {
            head.speed *= self.pitch.value().exp2();
            let level = self.envelope.level();
            self.old = Some((head, self.gains.each_ref().map(|gain| gain.value() * level)));
            self.fade.jump_to(1.0);
            self.fade.set_target(0.0);
        }
        self.envelope.reset();
        let found = self
            .sounds
            .iter()
            .position(|sound| sound.plays(note.number));
        let Some(index) = found else {
            return;
        };
        let sound = &self.sounds[index];
        self.head = Some(Head {
            sound: index,
            position: 0.0,
            speed: sound.speed(note, self.sample_rate),
        });
        self.pitch.jump_to(0.0);
        for (gain, target) in self.gains.iter_mut().zip(gains(note)) {
            gain.jump_to(target);
        }
        self.envelope.set(sound.envelope);
        self.envelope.note_on();
    }

    fn change(&mut self, note: &Note) {
        if let Some(head) = &self.head {
            let speed = self.sounds[head.sound].speed(note, self.sample_rate);
            self.pitch.set_target((speed / head.speed).log2());
        }
        for (gain, target) in self.gains.iter_mut().zip(gains(note)) {
            gain.set_target(target);
        }
    }

    fn release(&mut self) {
        self.envelope.note_off();
    }

    fn reset(&mut self) {
        self.head = None;
        self.old = None;
        self.envelope.reset();
    }

    fn render(&mut self, audio: &mut dyn ChannelsMut<f32>) {
        let outputs = audio.channel_count();
        for frame in 0..audio.frames() {
            if let Some((head, gains)) = &mut self.old {
                let sound = &self.sounds[head.sound];
                let fade = self.fade.tick();
                for output in 0..outputs {
                    let gain = (gains[output.min(1)] * fade) as f32;
                    audio.channel_mut(output)[frame] += head.read(sound, output, outputs) * gain;
                }
                head.position += head.speed;
                if fade <= 0.0 || head.has_ended(sound) {
                    self.old = None;
                }
            }
            let Some(head) = &mut self.head else {
                continue;
            };
            let sound = &self.sounds[head.sound];
            let level = self.envelope.tick();
            let gains = self.gains.each_mut().map(SmoothedValue::tick);
            for output in 0..outputs {
                let gain = (gains[output.min(1)] * level) as f32;
                audio.channel_mut(output)[frame] += head.read(sound, output, outputs) * gain;
            }
            head.position += head.speed * self.pitch.tick().exp2();
            if head.has_ended(sound) || !self.envelope.is_active() {
                self.head = None;
            }
        }
    }

    fn is_active(&self) -> bool {
        self.head.is_some() || self.old.is_some()
    }

    fn level(&self) -> f32 {
        let gain = self.gains[0].value().max(self.gains[1].value());
        (gain * self.envelope.level()) as f32
    }
}
