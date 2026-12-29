use std::f64::consts::{PI, TAU};

use syrup::audio_basics::midi::MidiMessage;
use syrup::audio_basics::{AudioBuffer, Channels, ChannelsMut, Interpolation};
use syrup::dsp::math::{decibels_to_gain, fast_tanh, limit, snap_to_zero};
use syrup::dsp::{
    Ballistics, DelayLine, DspError, FilterMode, LadderFilter, Oversampled, OversamplingFilter,
    ProcessContext, ProcessSpec, Processor, SmoothedValue,
};
use syrup::processors::{AudioProcessor, PluginError, ProcessBlock, ProcessSetup, Tail, Transport};

use crate::{Controls, Model, Shape};

const SMOOTHING: f64 = 0.02;
/// How long the old and the new filter play together after a switch.
const CROSSFADE: f64 = 0.01;
/// How far the LFO may be from the song position, in cycles, before it follows at once.
const DRIFT: f64 = 0.002;
/// How long the smoothing of the LFO takes, which rounds the corners of saw and square.
const LFO_SMOOTHING: f64 = 0.001;
/// The filter moves once in this many samples of the higher rate.
const STEP: usize = 4;
const LOWEST: f64 = 10.0;
const HIGHEST: f64 = 20_000.0;
/// The level into the filter without drive, which leaves room before it saturates.
const INPUT: f64 = 0.5;
/// The damping of the state-variable filter at no and at full resonance.
const DAMPING: (f64, f64) = (2.0, -0.02);
/// How much the damping grows with the square of the level.
const GIVE: f64 = 0.1;
/// The note that leaves the cutoff where it is.
const CENTRE_NOTE: f64 = 60.0;

/// A zero-delay state-variable filter whose resonance gives way when it gets loud.
///
/// Its damping can go below zero, and it then settles into a sine wave.
#[derive(Clone, Copy, Default)]
struct Resonator {
    state: [f64; 2],
}

impl Resonator {
    fn tick(&mut self, input: f64, g: f64, damping: f64, mode: FilterMode) -> f64 {
        let [first, second] = self.state;
        let damping = (damping + GIVE * first * first).min(DAMPING.0);
        let high = (input - (damping + g) * first - second) / (1.0 + damping * g + g * g);
        let band = first + g * high;
        let low = second + g * band;
        self.state =
            [band + g * high, low + g * band].map(|state| snap_to_zero(limit(state, -16.0, 16.0)));
        match mode {
            FilterMode::LowPass => low,
            FilterMode::HighPass => high,
            FilterMode::BandPass => band,
            FilterMode::Notch => low + high,
        }
    }
}

/// One complete filter for every channel. Two of them make a switch without a click.
struct Voice {
    model: Model,
    mode: FilterMode,
    ladder: LadderFilter,
    resonators: Vec<Resonator>,
}

impl Voice {
    fn new() -> Self {
        Self {
            model: Model::Ladder,
            mode: FilterMode::LowPass,
            ladder: LadderFilter::new(1000.0, 0.0, INPUT).expect("these settings are valid"),
            resonators: Vec::new(),
        }
    }

    fn reset(&mut self) {
        Processor::<f64>::reset(&mut self.ladder);
        self.resonators.fill(Resonator::default());
    }

    fn tick(&mut self, channel: usize, input: f64, tuning: &Tuning) -> f64 {
        match self.model {
            Model::Ladder => self.ladder.tick_mode(channel, input, self.mode),
            Model::StateVariable => {
                let input = fast_tanh(input * tuning.drive) / tuning.drive;
                self.resonators[channel].tick(input, tuning.g, tuning.damping, self.mode)
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Tuning {
    g: f64,
    damping: f64,
    drive: f64,
}

/// The part that runs at the higher sample rate, with everything that moves the cutoff.
struct Moving {
    sample_rate: f64,
    voices: [Voice; 2],
    /// The voice that plays. The other one fades out.
    active: usize,
    wanted: (Model, FilterMode),
    fade: SmoothedValue,
    /// The cutoff and the key in octaves, the resonance, the drive, the depth of the LFO and the
    /// amount of the envelope.
    smooth: [SmoothedValue; 6],
    tuning: Tuning,
    countdown: usize,
    shape: Shape,
    phase: f64,
    phase_step: f64,
    lfo: Ballistics,
    level: Ballistics,
    sensitivity: f64,
}

fn wave(shape: Shape, phase: f64) -> f64 {
    match shape {
        Shape::Sine => (TAU * phase).sin(),
        Shape::Triangle => 1.0 - 4.0 * ((phase + 0.25).fract() - 0.5).abs(),
        Shape::Saw => 2.0 * phase - 1.0,
        Shape::Square if phase < 0.5 => 1.0,
        Shape::Square => -1.0,
    }
}

impl Moving {
    fn new() -> Self {
        Self {
            sample_rate: 48_000.0,
            voices: [Voice::new(), Voice::new()],
            active: 0,
            wanted: (Model::Ladder, FilterMode::LowPass),
            fade: SmoothedValue::new(1.0),
            smooth: std::array::from_fn(|_| SmoothedValue::new(0.0)),
            tuning: Tuning::default(),
            countdown: 0,
            shape: Shape::Sine,
            phase: 0.0,
            phase_step: 0.0,
            lfo: Ballistics::default(),
            level: Ballistics::default(),
            sensitivity: 1.0,
        }
    }

    fn is_fading(&self) -> bool {
        self.fade.is_moving()
    }

    fn switch(&mut self) {
        let voice = &self.voices[self.active];
        if self.is_fading() || (voice.model, voice.mode) == self.wanted {
            return;
        }
        self.active = 1 - self.active;
        let voice = &mut self.voices[self.active];
        voice.reset();
        (voice.model, voice.mode) = self.wanted;
        self.fade.jump_to(0.0);
        self.fade.set_target(1.0);
    }

    fn tune(&mut self, values: [f64; 6], lfo: f64, level: f64) {
        let [cutoff, key, resonance, drive, depth, amount] = values;
        let envelope = (level * self.sensitivity).min(1.0);
        let octaves = cutoff + key + lfo * depth + envelope * amount;
        let highest = HIGHEST.min(self.sample_rate * 0.45);
        let frequency = limit(octaves.exp2(), LOWEST, highest);
        self.tuning = Tuning {
            g: (PI * frequency / self.sample_rate).tan(),
            // Most of the range goes to the strong resonances, where the ear notices steps.
            damping: DAMPING.1 + (DAMPING.0 - DAMPING.1) * (1.0 - resonance).powi(2),
            drive,
        };
        for voice in &mut self.voices {
            // Every value is inside the range that the ladder accepts.
            let _ = voice.ladder.set_frequency(frequency);
            let _ = voice.ladder.set_resonance(limit(resonance, 0.0, 1.0));
            let _ = voice.ladder.set_drive(drive);
        }
    }

    fn settle(&mut self) {
        self.smooth.iter_mut().for_each(SmoothedValue::finish);
        for voice in &mut self.voices {
            voice.reset();
            (voice.model, voice.mode) = self.wanted;
        }
        self.fade.jump_to(1.0);
        self.lfo.reset(wave(self.shape, self.phase));
        self.level.reset(0.0);
        self.countdown = 0;
    }
}

impl Processor<f64> for Moving {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        self.sample_rate = spec.sample_rate;
        for voice in &mut self.voices {
            Processor::<f64>::prepare(&mut voice.ladder, spec)?;
            voice.resonators = vec![Resonator::default(); spec.channels];
        }
        for value in &mut self.smooth {
            value.prepare(spec.sample_rate, SMOOTHING);
        }
        self.fade.prepare(spec.sample_rate, CROSSFADE);
        self.lfo.set(spec.sample_rate, LFO_SMOOTHING, LFO_SMOOTHING);
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, f64>) {
        let block = context.block();
        let channels = block.channel_count();
        for frame in 0..block.frames() {
            self.switch();
            let peak = (0..channels)
                .map(|channel| block.channel(channel)[frame].abs())
                .fold(0.0, f64::max);
            let level = self.level.tick(peak);
            let lfo = self.lfo.tick(wave(self.shape, self.phase));
            self.phase = (self.phase + self.phase_step).fract();
            let values = self.smooth.each_mut().map(SmoothedValue::tick);
            if self.countdown == 0 {
                self.countdown = STEP;
                self.tune(values, lfo, level);
            }
            self.countdown -= 1;
            let is_fading = self.is_fading();
            let share = self.fade.tick();
            for channel in 0..channels {
                let sample = &mut block.channel_mut(channel)[frame];
                let input = *sample;
                let new = self.voices[self.active].tick(channel, input, &self.tuning);
                *sample = if is_fading {
                    let old = self.voices[1 - self.active].tick(channel, input, &self.tuning);
                    old + (new - old) * share
                } else {
                    new
                };
            }
        }
    }

    fn reset(&mut self) {
        self.phase = 0.0;
        self.settle();
    }
}

pub struct FilterProcessor {
    controls: Controls,
    sample_rate: f64,
    moving: Oversampled<f64, Moving>,
    wet: AudioBuffer<f64>,
    dry: Vec<DelayLine<f32>>,
    gain: SmoothedValue,
    mix: SmoothedValue,
    note: f64,
}

fn oversampled(factor: usize) -> Result<Oversampled<f64, Moving>, DspError> {
    Oversampled::new(factor, OversamplingFilter::LinearPhase, Moving::new())
}

impl FilterProcessor {
    pub(crate) fn new(controls: Controls) -> Self {
        Self {
            controls,
            sample_rate: 48_000.0,
            moving: oversampled(1).expect("1 is a valid factor"),
            wet: AudioBuffer::default(),
            dry: Vec::new(),
            gain: SmoothedValue::new(1.0),
            mix: SmoothedValue::new(1.0),
            note: CENTRE_NOTE,
        }
    }

    fn update(&mut self) {
        let controls = &self.controls;
        let moving = &mut self.moving.inner;
        let drive = decibels_to_gain(controls.drive.get());
        let key = (self.note - CENTRE_NOTE) / 12.0 * controls.key_track.get() / 100.0;
        let targets = [
            controls.cutoff.get().log2(),
            key,
            controls.resonance.get() / 100.0,
            INPUT * drive,
            controls.lfo_depth.get(),
            controls.envelope.get(),
        ];
        for (value, target) in moving.smooth.iter_mut().zip(targets) {
            value.set_target(target);
        }
        moving.wanted = (controls.model.get(), controls.mode.get().filter());
        moving.shape = controls.lfo_shape.get();
        moving.sensitivity = decibels_to_gain(controls.sensitivity.get());
        moving.level.set(
            moving.sample_rate,
            controls.attack.get() / 1000.0,
            controls.release.get() / 1000.0,
        );
        // Strong drive makes loud sound quieter, and the square root wins back half of it.
        self.gain
            .set_target(decibels_to_gain(controls.output.get()) * drive.sqrt());
        let is_on = f64::from(u8::from(!controls.bypass.get()));
        self.mix.set_target(is_on * controls.mix.get() / 100.0);
    }

    fn follow(&mut self, transport: &Transport) {
        let controls = &self.controls;
        let moving = &mut self.moving.inner;
        if !controls.lfo_sync.get() {
            moving.phase_step = controls.lfo_rate.get() / moving.sample_rate;
            return;
        }
        let beats = controls.lfo_length.get().beats();
        let tempo = transport.tempo.unwrap_or(120.0);
        moving.phase_step = tempo / 60.0 / beats / moving.sample_rate;
        if let Some(place) = transport.beats.filter(|_| transport.playing == Some(true)) {
            let song = (place / beats).rem_euclid(1.0);
            let distance = (song - moving.phase + 0.5).rem_euclid(1.0) - 0.5;
            if distance.abs() > DRIFT {
                moving.phase = song;
            }
        }
    }
}

impl AudioProcessor for FilterProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        self.sample_rate = setup.sample_rate;
        let channels = setup.layout.output.channels();
        let spec = ProcessSpec::new(setup.sample_rate, setup.max_frames, channels)?;
        self.moving = oversampled(self.controls.oversampling.get().factor())?;
        self.moving.prepare(spec)?;
        self.wet = AudioBuffer::new(channels, setup.max_frames);
        let latency = self.moving.latency();
        self.dry = vec![DelayLine::new(latency, Interpolation::ZeroOrderHold); channels];
        self.gain.prepare(setup.sample_rate, SMOOTHING);
        self.mix.prepare(setup.sample_rate, SMOOTHING);
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        self.note = CENTRE_NOTE;
        self.update();
        self.moving.reset();
        self.moving.inner.reset();
        self.dry.iter_mut().for_each(DelayLine::reset);
        self.gain.finish();
        self.mix.finish();
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        for event in block.midi_in.events() {
            if let Some(MidiMessage::NoteOn { note, .. }) = event.midi1() {
                self.note = f64::from(note);
            }
        }
        self.update();
        self.follow(&block.transport);
        let frames = block.audio.frames();
        let channels = block.audio.channel_count().min(self.dry.len());
        if self.wet.set_frames(frames).is_err() {
            return;
        }
        for channel in 0..channels {
            let input = block.audio.channel(channel);
            for (wet, &dry) in self.wet.channel_mut(channel).iter_mut().zip(input) {
                *wet = if dry.is_finite() { f64::from(dry) } else { 0.0 };
            }
        }
        self.moving
            .process(&mut ProcessContext::replacing(&mut self.wet));
        let latency = self.moving.latency() as f64;
        for frame in 0..frames {
            let (gain, mix) = (self.gain.tick(), self.mix.tick());
            for channel in 0..channels {
                let sample = &mut block.audio.channel_mut(channel)[frame];
                self.dry[channel].push(*sample);
                let dry = self.dry[channel].read(latency);
                *sample = if mix == 0.0 {
                    dry
                } else {
                    let wet = self.wet.channel(channel)[frame] * gain;
                    (f64::from(dry) * (1.0 - mix) + wet * mix) as f32
                };
            }
        }
    }

    fn latency(&self) -> u32 {
        self.moving.latency() as u32
    }

    fn tail(&self) -> Tail {
        // At full resonance the filter whistles on its own.
        Tail::Infinite
    }
}
