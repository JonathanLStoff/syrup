use std::sync::Arc;

use syrup_audio_basics::{AudioBuffer, Channels, ChannelsMut};
use syrup_dsp::{ResampleQuality, resample};

use crate::PlayError;

/// Something that makes sound by itself.
pub trait AudioSource: Send {
    /// Comes before the first block and whenever the device changes. It may allocate.
    fn prepare(&mut self, sample_rate: f64, max_frames: usize) -> Result<(), PlayError>;

    /// Fills `output`, which is silent at first. Returns `false` after the last sound.
    ///
    /// It runs on the audio thread and must not allocate, lock or block.
    fn render(&mut self, output: &mut dyn ChannelsMut<f32>) -> bool;
}

/// Copies `source` from `from` into `target` from `to`. Mono goes to the first two channels.
pub(crate) fn spread(
    source: &dyn Channels<f32>,
    from: usize,
    target: &mut dyn ChannelsMut<f32>,
    to: usize,
    frames: usize,
) {
    for index in 0..target.channel_count() {
        let channel = match source.channel_count() {
            1 if index < 2 => 0,
            count if index < count => index,
            _ => continue,
        };
        let samples = &source.channel(channel)[from..from + frames];
        target.channel_mut(index)[to..to + frames].copy_from_slice(samples);
    }
}

/// Plays audio from memory once.
#[derive(Clone, Debug)]
pub struct BufferSource {
    original: Arc<AudioBuffer<f32>>,
    original_rate: f64,
    /// The audio at the rate of the device.
    audio: Arc<AudioBuffer<f32>>,
    rate: f64,
    gain: f32,
    position: usize,
}

impl BufferSource {
    /// Many sources can share one `audio`.
    pub fn new(audio: Arc<AudioBuffer<f32>>, sample_rate: f64) -> Self {
        Self {
            audio: Arc::clone(&audio),
            original: audio,
            original_rate: sample_rate,
            rate: sample_rate,
            gain: 1.0,
            position: 0,
        }
    }

    pub fn gain(mut self, gain: f32) -> Self {
        self.gain = gain;
        self
    }
}

impl AudioSource for BufferSource {
    fn prepare(&mut self, sample_rate: f64, _max_frames: usize) -> Result<(), PlayError> {
        if sample_rate == self.rate {
            return Ok(());
        }
        self.audio = if sample_rate == self.original_rate {
            Arc::clone(&self.original)
        } else {
            let rates = (self.original_rate, sample_rate);
            Arc::new(resample(&*self.original, rates, ResampleQuality::Good)?)
        };
        self.position = (self.position as f64 * sample_rate / self.rate) as usize;
        self.rate = sample_rate;
        Ok(())
    }

    fn render(&mut self, output: &mut dyn ChannelsMut<f32>) -> bool {
        let left = self.audio.frames().saturating_sub(self.position);
        let frames = left.min(output.frames());
        spread(&*self.audio, self.position, output, 0, frames);
        output.apply_gain(self.gain);
        self.position += frames;
        left > frames
    }
}
