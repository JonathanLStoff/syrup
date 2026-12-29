#![cfg_attr(not(has_fftw_api), forbid(unsafe_code))]
#![deny(unsafe_code)]

pub mod analysis;
mod biquad;
mod convolution;
mod delay;
pub mod design;
mod dynamics;
#[cfg(feature = "effects")]
pub mod effects;
mod envelope;
pub mod fft;
mod fir;
mod loudness;
pub mod math;
mod oscillator;
mod oversample;
mod pitch;
mod process;
mod resample;
pub mod sampler;
mod stretch;
mod svf;
pub mod synth;

pub use biquad::{Biquad, BiquadCoefficients};
pub use convolution::{Convolution, ImpulseLoader, ImpulseOptions, Job};
pub use delay::{DelayLine, DryWetMixer};
pub use dynamics::{
    Compressor, CompressorSettings, Expander, ExpanderSettings, Gate, GateSettings, Limiter,
};
pub use envelope::{Adsr, AdsrSettings, Ballistics, SmoothedValue};
pub use fir::{Fir, design_low_pass};
pub use loudness::LoudnessMeter;
pub use oscillator::{Oscillator, Phaser, PhaserSettings, Sweep, Waveform, Waveshaper, Wavetable};
pub use oversample::{Oversampled, OversamplingFilter};
pub use pitch::PitchTracker;
pub use process::{DspError, ProcessContext, ProcessSpec, Processor};
pub use resample::{ResampleQuality, ResamplerSample, SincResampler, resample};
pub use stretch::{StretchSettings, Stretcher, stretch};
pub use svf::{FilterMode, LadderFilter, StateVariableFilter, SvfOutputs};
/// Calculates with several numbers at once.
pub use syrup_dsp_simd as simd;
