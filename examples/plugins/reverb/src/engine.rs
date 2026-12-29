use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, SQRT_2};
use std::sync::Arc;

use syrup::audio_basics::{AudioBuffer, Channels, ChannelsMut, Interpolation};
use syrup::dsp::{
    Convolution, DelayLine, FilterMode, ProcessContext, ProcessSpec, Processor, SmoothedValue,
    StateVariableFilter,
};
use syrup::processors::{AudioProcessor, PluginError, ProcessBlock, ProcessSetup, Tail};

use crate::impulses::Impulses;
use crate::network::{Network, Settings};
use crate::{Controls, Mode};

const LONGEST_PREDELAY: f64 = 0.25;
const SMOOTHING: f64 = 0.05;
/// Moving a delay bends the pitch, so the pre-delay and the size glide more slowly.
const DELAY_SMOOTHING: f64 = 0.25;

/// The parts that need a sample rate.
struct Prepared {
    network: Network,
    /// Whether the network has been cleared since it was last heard.
    is_clear: bool,
    convolution: Convolution,
    predelay: Vec<DelayLine<f32>>,
    low_cut: StateVariableFilter,
    high_cut: StateVariableFilter,
    /// The input after the pre-delay.
    late: AudioBuffer<f32>,
    /// The sound of the convolution.
    room: AudioBuffer<f32>,
}

/// Every control that glides, in the order of [`ReverbProcessor::targets`].
const GLIDING: usize = 9;

pub struct ReverbProcessor {
    controls: Controls,
    impulses: Arc<Impulses>,
    sample_rate: f64,
    parts: Option<Prepared>,
    smooth: [SmoothedValue; GLIDING],
}

impl ReverbProcessor {
    pub(crate) fn new(controls: Controls, impulses: Arc<Impulses>) -> Self {
        Self {
            controls,
            impulses,
            sample_rate: 48_000.0,
            parts: None,
            smooth: std::array::from_fn(|_| SmoothedValue::new(0.0)),
        }
    }

    fn targets(&self) -> [f64; GLIDING] {
        let controls = &self.controls;
        let (room, network) = match controls.mode.get() {
            Mode::Algorithm => (0.0, 1.0),
            Mode::Convolution => (1.0, 0.0),
            Mode::Blend => (controls.blend.get() / 100.0 * FRAC_PI_2).sin_cos(),
        };
        let has_impulse = f64::from(u8::from(self.impulses.is_ready()));
        let mix = if controls.bypass.get() {
            0.0
        } else {
            controls.mix.get() / 100.0
        };
        [
            controls.predelay.get() / 1000.0 * self.sample_rate,
            controls.size.get() / 100.0,
            controls.decay.get().log2(),
            controls.damping.get().log2(),
            controls.movement.get() / 100.0,
            network,
            room * has_impulse,
            controls.width.get() / 100.0,
            mix,
        ]
    }

    fn set_targets(&mut self) {
        let targets = self.targets();
        for (value, target) in self.smooth.iter_mut().zip(targets) {
            value.set_target(target);
        }
        let limit = self.sample_rate * 0.45;
        if let Some(parts) = &mut self.parts {
            // Both frequencies are always above zero and below half the sample rate.
            let _ = parts
                .low_cut
                .set_frequency(self.controls.low_cut.get().min(limit));
            let _ = parts
                .high_cut
                .set_frequency(self.controls.high_cut.get().min(limit));
        }
    }
}

impl AudioProcessor for ReverbProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        self.sample_rate = setup.sample_rate;
        let channels = setup.layout.output.channels();
        let spec = ProcessSpec::new(setup.sample_rate, setup.max_frames, channels)?;
        let longest = (LONGEST_PREDELAY * setup.sample_rate).ceil() as usize;
        let mut convolution = Convolution::new();
        self.impulses
            .connect(self.controls.room.get(), convolution.loader())?;
        convolution.prepare(spec)?;
        let mut low_cut = StateVariableFilter::new(FilterMode::HighPass, 80.0, FRAC_1_SQRT_2)?;
        let mut high_cut = StateVariableFilter::new(FilterMode::LowPass, 1000.0, FRAC_1_SQRT_2)?;
        for filter in [&mut low_cut, &mut high_cut] {
            Processor::<f64>::prepare(filter, spec)?;
        }
        self.parts = Some(Prepared {
            network: Network::new(setup.sample_rate),
            is_clear: true,
            convolution,
            predelay: (0..channels)
                .map(|_| DelayLine::new(longest, Interpolation::Lagrange))
                .collect(),
            low_cut,
            high_cut,
            late: AudioBuffer::new(channels, setup.max_frames),
            room: AudioBuffer::new(channels, setup.max_frames),
        });
        for (index, value) in self.smooth.iter_mut().enumerate() {
            let seconds = if index < 2 {
                DELAY_SMOOTHING
            } else {
                SMOOTHING
            };
            value.prepare(setup.sample_rate, seconds);
        }
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        self.set_targets();
        self.smooth.iter_mut().for_each(SmoothedValue::finish);
        let Some(parts) = &mut self.parts else { return };
        parts.network.reset();
        parts.is_clear = true;
        parts.convolution.reset();
        parts.predelay.iter_mut().for_each(DelayLine::reset);
        for filter in [&mut parts.low_cut, &mut parts.high_cut] {
            Processor::<f64>::reset(filter);
        }
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.set_targets();
        let Some(parts) = &mut self.parts else { return };
        let frames = block.audio.frames();
        let channels = block.audio.channel_count().min(parts.predelay.len());
        if channels == 0
            || parts.late.set_frames(frames).is_err()
            || parts.room.set_frames(frames).is_err()
        {
            return;
        }
        let [
            predelay,
            size,
            decay,
            damping,
            movement,
            network,
            room,
            width,
            mix,
        ] = &mut self.smooth;
        for frame in 0..frames {
            let delay = predelay.tick();
            for (channel, line) in parts.predelay.iter_mut().enumerate().take(channels) {
                line.push(block.audio.channel(channel)[frame]);
                parts.late.channel_mut(channel)[frame] = line.read(delay);
            }
        }
        let mut context = ProcessContext::non_replacing(&parts.late, &mut parts.room);
        parts.convolution.process(&mut context);
        let is_heard = self.controls.mode.get() != Mode::Convolution || network.is_moving();
        if !is_heard && !parts.is_clear {
            parts.network.reset();
        }
        parts.is_clear = !is_heard;
        for frame in 0..frames {
            let settings = Settings {
                size: size.tick(),
                decay: decay.tick().exp2(),
                damping: damping.tick().exp2(),
                movement: movement.tick(),
            };
            let (network, room) = (network.tick(), room.tick());
            let (width, mix) = (width.tick(), mix.tick());
            let sides = [0, channels.min(2) - 1];
            let hall = if is_heard {
                let input = sides.map(|channel| parts.late.channel(channel)[frame]);
                parts.network.tick(input, &settings)
            } else {
                [0.0; 2]
            };
            let mut wet = [0.0; 2];
            for (side, &channel) in sides.iter().enumerate() {
                let echo = f64::from(parts.room.channel(channel)[frame]);
                wet[side] = f64::from(hall[side]) * network + echo * room;
            }
            let middle = (wet[0] + wet[1]) / 2.0;
            let side = (wet[0] - wet[1]) / 2.0 * width;
            // One output channel gets both sides, which are louder together than either half.
            let wet = if channels == 1 {
                [middle * SQRT_2, 0.0]
            } else {
                [middle + side, middle - side]
            };
            for (channel, wet) in wet.into_iter().enumerate().take(channels) {
                let wet = parts.high_cut.tick(channel, wet).low;
                let wet = parts.low_cut.tick(channel, wet).high;
                let sample = &mut block.audio.channel_mut(channel)[frame];
                *sample = (f64::from(*sample) * (1.0 - mix) + wet * mix) as f32;
            }
        }
    }

    fn tail(&self) -> Tail {
        let controls = &self.controls;
        let decay = controls.decay.get().max(f64::from(self.impulses.seconds()));
        let seconds = decay * 1.2 + controls.predelay.get() / 1000.0;
        Tail::Frames((seconds * self.sample_rate) as u32)
    }
}
