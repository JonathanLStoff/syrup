#![forbid(unsafe_code)]

mod buffer;
mod channel_set;
mod interpolate;
pub mod midi;
mod sample;
pub mod vector;

pub use buffer::{AudioBuffer, BufferError, Channels, ChannelsMut, SliceChannels, SubBlock};
pub use channel_set::{ChannelSet, Speaker, SpeakerSet};
pub use interpolate::{Interpolation, Resampled, Resampler, catmull_rom, lagrange};
pub use sample::Sample;
pub use syrup_dsp_simd::ScopedNoDenormals;
