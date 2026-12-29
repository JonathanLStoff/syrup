use syrup::dsp::analysis::PeakWriter;
use syrup::dsp::math::decibels_to_gain;
use syrup::dsp::{DryWetMixer, Gate, GateSettings, Limiter, ProcessSpec, Processor, SmoothedValue};
use syrup::processors::{AudioProcessor, PluginError, ProcessBlock, ProcessSetup};

use crate::Controls;

const LOOKAHEAD: f64 = 0.002;
const SMOOTHING: f64 = 0.02;

#[derive(Clone)]
pub(crate) struct Meters {
    pub input: PeakWriter,
    pub output: PeakWriter,
    /// One divided by the gain of the limiter and of the gate, so a peak is the most reduction.
    pub reduction: PeakWriter,
}

pub struct LimiterProcessor {
    controls: Controls,
    meters: Meters,
    gate: Gate,
    gate_mix: SmoothedValue,
    drive: SmoothedValue,
    limiter: Limiter,
    bypass: DryWetMixer<f32>,
    before: Vec<f32>,
    strongest: f64,
}

impl LimiterProcessor {
    pub(crate) fn new(controls: Controls, meters: Meters) -> Self {
        Self {
            controls,
            meters,
            gate: Gate::new(GateSettings::default()),
            gate_mix: SmoothedValue::new(0.0),
            drive: SmoothedValue::new(1.0),
            limiter: Limiter::new(0.0, 0.0, 0.0).expect("these are valid times"),
            bypass: DryWetMixer::new(0, 0, 0),
            before: Vec::new(),
            strongest: 0.0,
        }
    }

    fn update(&mut self) {
        let controls = &self.controls;
        let seconds = |milliseconds: f64| milliseconds / 1000.0;
        self.gate.set(GateSettings {
            threshold: controls.threshold.get(),
            hysteresis: controls.hysteresis.get(),
            range: -controls.range.get(),
            attack: seconds(controls.attack.get()),
            hold: seconds(controls.hold.get()),
            release: seconds(controls.gate_release.get()),
        });
        self.gate_mix
            .set_target(f64::from(u8::from(controls.gate.get())));
        self.drive
            .set_target(decibels_to_gain(controls.drive.get()));
        self.limiter.set_ceiling(controls.ceiling.get());
        self.limiter.set_release(seconds(controls.release.get()));
        self.bypass
            .set_mix(f64::from(u8::from(!controls.bypass.get())));
    }
}

impl AudioProcessor for LimiterProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        let channels = setup.layout.output.channels();
        let spec = ProcessSpec::new(setup.sample_rate, setup.max_frames, channels)?;
        self.limiter = if self.controls.live.get() {
            Limiter::new(0.0, 0.0, 0.0)?
        } else {
            Limiter::new(0.0, LOOKAHEAD, 0.0)?.true_peak()
        };
        Processor::<f32>::prepare(&mut self.limiter, spec)?;
        Processor::<f32>::prepare(&mut self.gate, spec)?;
        let latency = self.latency() as usize;
        self.bypass = DryWetMixer::new(channels, setup.max_frames, latency);
        self.bypass.set_latency(latency);
        self.before = vec![0.0; setup.max_frames];
        self.gate_mix.prepare(setup.sample_rate, SMOOTHING);
        self.drive.prepare(setup.sample_rate, SMOOTHING);
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        Processor::<f32>::reset(&mut self.limiter);
        Processor::<f32>::reset(&mut self.gate);
        self.bypass.reset();
        self.update();
        self.gate_mix.finish();
        self.drive.finish();
        self.strongest = 0.0;
    }

    fn latency(&self) -> u32 {
        Processor::<f32>::latency(&self.limiter) as u32
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.update();
        let channels = block.audio.channel_count();
        for channel in 0..channels {
            let samples = block.audio.channel(channel);
            self.meters.input.push(channel, samples);
        }
        self.bypass.push_dry(&*block.audio);
        let (mut lowest, mut closed) = (1.0f64, 1.0f64);
        for frame in 0..block.audio.frames() {
            let (mix, drive) = (self.gate_mix.tick(), self.drive.tick());
            let level = (0..channels).fold(0.0f64, |level, channel| {
                level.max(f64::from(block.audio.channel(channel)[frame].abs()))
            });
            let gate = 1.0 - mix + mix * self.gate.tick(level);
            closed = closed.min(gate);
            for channel in 0..channels {
                block.audio.channel_mut(channel)[frame] *= (gate * drive) as f32;
            }
            self.limiter.tick(&mut *block.audio, frame);
            lowest = lowest.min(self.limiter.gain());
        }
        self.bypass.mix_wet(&mut *block.audio);
        for channel in 0..channels {
            let samples = block.audio.channel(channel);
            self.meters.output.push(channel, samples);
        }
        if self.controls.bypass.get() {
            (lowest, closed) = (1.0, 1.0);
        }
        for (channel, gain) in [lowest, closed].into_iter().enumerate() {
            let gain = gain.max(1e-6).recip() as f32;
            self.meters.reduction.push(channel, &[gain]);
        }
        self.strongest = -20.0 * lowest.log10();
    }

    fn gain_reduction(&self) -> f64 {
        self.strongest
    }
}
