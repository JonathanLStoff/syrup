//! The built-in effects of `atome` as processors.

use atome::plugins::{ParamKind, atome as built_in};
use syrup_audio_basics::Sample;

use crate::{DspError, ProcessContext, ProcessSpec, Processor};

/// One parameter of an [`Effect`].
#[derive(Clone, Debug, PartialEq)]
pub struct EffectParameter {
    pub name: String,
    /// `"dB"`, `"Hz"`, `"ms"`, or empty for a ratio or a switch.
    pub unit: String,
    pub about: String,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    /// Off at 0 and on at any other value.
    pub is_switch: bool,
}

macro_rules! kinds {
    ($($(#[$meta:meta])* $kind:ident $name:literal $effect:ident,)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum EffectKind {
            $($(#[$meta])* $kind,)+
        }

        impl EffectKind {
            pub const ALL: &[Self] = &[$(Self::$kind,)+];

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$kind => $name,)+
                }
            }

            fn build(self, sample_rate: u32) -> Box<dyn built_in::Effect> {
                match self {
                    $(Self::$kind => Box::new(built_in::$effect::new(sample_rate)),)+
                }
            }
        }
    };
}

kinds! {
    Gain "gain" GainEffect,
    /// Changes stereo sound only.
    Pan "pan" PanEffect,
    /// Changes stereo sound only.
    Width "width" WidthEffect,
    Filter "filter" FilterEffect,
    /// Low shelf, middle band and high shelf.
    Eq "eq" EqEffect,
    Compressor "compressor" CompressorEffect,
    Limiter "limiter" LimiterEffect,
    Gate "gate" GateEffect,
    Saturation "saturation" SaturationEffect,
    Tremolo "tremolo" TremoloEffect,
    Delay "delay" DelayEffect,
    Chorus "chorus" ChorusEffect,
    Flanger "flanger" FlangerEffect,
    Reverb "reverb" ReverbEffect,
    Polarity "polarity" PolarityEffect,
    Phaser "phaser" PhaserEffect,
    DeEsser "de_esser" DeEsserEffect,
}

/// One of the effects of `atome`, with its parameters by number.
///
/// Sound passes unchanged before `prepare`, and with another number of channels than prepared.
pub struct Effect {
    kind: EffectKind,
    inner: Box<dyn built_in::Effect>,
    parameters: Vec<EffectParameter>,
    values: Vec<f32>,
    interleaved: Vec<f32>,
    channels: usize,
}

impl core::fmt::Debug for Effect {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("Effect")
            .field("kind", &self.kind)
            .field("values", &self.values)
            .finish_non_exhaustive()
    }
}

impl Clone for Effect {
    /// The same settings without the sound so far. Call `prepare` before using it.
    fn clone(&self) -> Self {
        let mut effect = Self::new(self.kind);
        for (index, value) in self.values.iter().enumerate() {
            effect.set(index, *value);
        }
        effect
    }
}

impl Effect {
    pub fn new(kind: EffectKind) -> Self {
        let inner = kind.build(48_000);
        let parameters: Vec<_> = inner
            .schema()
            .into_iter()
            .map(|spec| EffectParameter {
                is_switch: matches!(spec.kind, ParamKind::Toggle),
                name: spec.name,
                unit: spec.unit,
                about: spec.about,
                min: spec.min as f32,
                max: spec.max as f32,
                default: spec.default as f32,
            })
            .collect();
        Self {
            kind,
            inner,
            values: parameters
                .iter()
                .map(|parameter| parameter.default)
                .collect(),
            parameters,
            interleaved: Vec::new(),
            channels: 0,
        }
    }

    pub fn kind(&self) -> EffectKind {
        self.kind
    }

    /// The parameters, in the order that [`set`](Self::set) counts them.
    pub fn parameters(&self) -> &[EffectParameter] {
        &self.parameters
    }

    /// The number of the parameter with this name.
    pub fn index(&self, name: &str) -> Option<usize> {
        self.parameters
            .iter()
            .position(|parameter| parameter.name == name)
    }

    /// Changes a parameter from the next block on, limited to its range. Does not allocate.
    ///
    /// The value jumps. Smooth it over several short blocks if that is audible.
    /// Returns `false` for a number without a parameter and for NaN.
    pub fn set(&mut self, index: usize, value: f32) -> bool {
        let Some(parameter) = self.parameters.get(index) else {
            return false;
        };
        if value.is_nan() {
            return false;
        }
        let value = value.clamp(parameter.min, parameter.max);
        if !self.inner.set_number(index, value) {
            return false;
        }
        self.values[index] = value;
        true
    }

    pub fn value(&self, index: usize) -> Option<f32> {
        self.values.get(index).copied()
    }
}

impl<S: Sample> Processor<S> for Effect {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        if !(1.0..=f64::from(u32::MAX)).contains(&spec.sample_rate) {
            return Err(DspError::SampleRate(spec.sample_rate));
        }
        let channels = u16::try_from(spec.channels).map_err(|_| DspError::Parameter {
            name: "channels",
            value: spec.channels as f64,
        })?;
        self.inner = self.kind.build(spec.sample_rate.round() as u32);
        for (index, value) in self.values.iter().enumerate() {
            self.inner.set_number(index, *value);
        }
        self.channels = spec.channels;
        self.interleaved = vec![0.0; spec.channels * spec.max_frames.max(1)];
        if channels > 0 {
            self.inner.process(&mut self.interleaved, channels);
            self.inner.reset();
        }
        Ok(())
    }

    fn process(&mut self, context: &mut ProcessContext<'_, S>) {
        let block = context.block();
        let channels = self.channels;
        if channels == 0 || block.channel_count() != channels {
            return;
        }
        let most = self.interleaved.len() / channels;
        let frames = block.frames();
        let mut start = 0;
        while start < frames {
            let count = most.min(frames - start);
            let part = &mut self.interleaved[..count * channels];
            for channel in 0..channels {
                let samples = &block.channel(channel)[start..start + count];
                for (frame, sample) in part.chunks_exact_mut(channels).zip(samples) {
                    frame[channel] = sample.to_f64() as f32;
                }
            }
            self.inner.process(part, channels as u16);
            for channel in 0..channels {
                let samples = &mut block.channel_mut(channel)[start..start + count];
                for (frame, sample) in part.chunks_exact(channels).zip(samples) {
                    *sample = S::from_f64(f64::from(frame[channel]));
                }
            }
            start += count;
        }
    }

    fn reset(&mut self) {
        self.inner.reset();
    }

    fn latency(&self) -> usize {
        self.inner.latency()
    }
}
