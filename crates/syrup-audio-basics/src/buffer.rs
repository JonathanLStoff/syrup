use core::ops::Range;

use crate::{Sample, vector};

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BufferError {
    #[error("{requested} frames requested from a buffer that holds {capacity}")]
    FramesExceedCapacity { requested: usize, capacity: usize },
    #[error("{samples} interleaved samples do not divide into {channels} channels")]
    UnevenInterleaved { samples: usize, channels: usize },
    #[error("expected {expected} channels but got {actual}")]
    ChannelCount { expected: usize, actual: usize },
    #[error("channels differ in length")]
    UnequalChannels,
}

/// Read access to separate audio channels of equal length.
pub trait Channels<S: Sample> {
    fn channel_count(&self) -> usize;
    fn frames(&self) -> usize;

    /// # Panics
    ///
    /// Panics if `index` is not below [`Channels::channel_count`].
    fn channel(&self, index: usize) -> &[S];
}

/// Write access to separate audio channels of equal length.
pub trait ChannelsMut<S: Sample>: Channels<S> {
    /// # Panics
    ///
    /// Panics if `index` is not below [`Channels::channel_count`].
    fn channel_mut(&mut self, index: usize) -> &mut [S];

    fn clear(&mut self) {
        for index in 0..self.channel_count() {
            self.channel_mut(index).fill(S::ZERO);
        }
    }

    /// Copies every channel both sides have and silences the rest.
    fn copy_from(&mut self, source: &dyn Channels<S>) {
        for index in 0..self.channel_count() {
            let channel = self.channel_mut(index);
            let copied = if index < source.channel_count() {
                let frames = channel.len().min(source.frames());
                channel[..frames].copy_from_slice(&source.channel(index)[..frames]);
                frames
            } else {
                0
            };
            channel[copied..].fill(S::ZERO);
        }
    }

    fn apply_gain(&mut self, gain: S) {
        for index in 0..self.channel_count() {
            vector::scale(self.channel_mut(index), gain);
        }
    }

    fn apply_gain_ramp(&mut self, start: S, end: S) {
        for index in 0..self.channel_count() {
            vector::ramp(self.channel_mut(index), start, end);
        }
    }
}

/// Owned audio stored one channel after another.
///
/// Memory is allocated by [`AudioBuffer::new`] and [`AudioBuffer::resize`] only.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioBuffer<S: Sample = f32> {
    samples: Vec<S>,
    channels: usize,
    capacity: usize,
    frames: usize,
}

impl<S: Sample> Default for AudioBuffer<S> {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl<S: Sample> AudioBuffer<S> {
    /// Creates a silent buffer.
    pub fn new(channels: usize, frames: usize) -> Self {
        Self {
            samples: vec![S::ZERO; channels * frames],
            channels,
            capacity: frames,
            frames,
        }
    }

    pub fn from_interleaved(samples: &[S], channels: usize) -> Result<Self, BufferError> {
        if channels == 0 || samples.len() % channels != 0 {
            return Err(BufferError::UnevenInterleaved {
                samples: samples.len(),
                channels,
            });
        }
        let mut buffer = Self::new(channels, samples.len() / channels);
        buffer.read_interleaved(samples)?;
        Ok(buffer)
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Changes the number of frames in use without allocating.
    pub fn set_frames(&mut self, frames: usize) -> Result<(), BufferError> {
        if frames > self.capacity {
            return Err(BufferError::FramesExceedCapacity {
                requested: frames,
                capacity: self.capacity,
            });
        }
        self.frames = frames;
        Ok(())
    }

    /// Replaces the contents with silence of a new size. This may allocate.
    pub fn resize(&mut self, channels: usize, frames: usize) {
        self.samples.clear();
        self.samples.resize(channels * frames, S::ZERO);
        self.channels = channels;
        self.capacity = frames;
        self.frames = frames;
    }

    /// Fills the buffer from interleaved samples without allocating.
    pub fn read_interleaved(&mut self, samples: &[S]) -> Result<(), BufferError> {
        if self.channels == 0 || samples.len() % self.channels != 0 {
            return Err(BufferError::UnevenInterleaved {
                samples: samples.len(),
                channels: self.channels,
            });
        }
        self.set_frames(samples.len() / self.channels)?;
        let channels = self.channels;
        for index in 0..channels {
            let source = samples.iter().skip(index).step_by(channels);
            for (sample, &value) in self.channel_mut(index).iter_mut().zip(source) {
                *sample = value;
            }
        }
        Ok(())
    }

    /// Writes interleaved samples and returns the number of frames written.
    pub fn write_interleaved(&self, destination: &mut [S]) -> usize {
        if self.channels == 0 {
            return 0;
        }
        let frames = self.frames.min(destination.len() / self.channels);
        for index in 0..self.channels {
            let target = destination.iter_mut().skip(index).step_by(self.channels);
            for (sample, &value) in target.zip(&self.channel(index)[..frames]) {
                *sample = value;
            }
        }
        frames
    }

    pub fn peak(&self) -> S {
        (0..self.channels)
            .map(|index| vector::peak(self.channel(index)))
            .fold(S::ZERO, Sample::max)
    }
}

impl<S: Sample> Channels<S> for AudioBuffer<S> {
    fn channel_count(&self) -> usize {
        self.channels
    }

    fn frames(&self) -> usize {
        self.frames
    }

    fn channel(&self, index: usize) -> &[S] {
        assert!(
            index < self.channels,
            "channel {index} of {}",
            self.channels
        );
        let start = index * self.capacity;
        &self.samples[start..start + self.frames]
    }
}

impl<S: Sample> ChannelsMut<S> for AudioBuffer<S> {
    fn channel_mut(&mut self, index: usize) -> &mut [S] {
        assert!(
            index < self.channels,
            "channel {index} of {}",
            self.channels
        );
        let start = index * self.capacity;
        &mut self.samples[start..start + self.frames]
    }
}

/// Borrows channels that already exist as separate slices, as plugin formats supply them.
#[derive(Debug)]
pub struct SliceChannels<'a, 'b, S: Sample> {
    channels: &'a mut [&'b mut [S]],
    frames: usize,
}

impl<'a, 'b, S: Sample> SliceChannels<'a, 'b, S> {
    pub fn new(channels: &'a mut [&'b mut [S]]) -> Result<Self, BufferError> {
        let frames = channels.first().map_or(0, |channel| channel.len());
        if channels.iter().any(|channel| channel.len() != frames) {
            return Err(BufferError::UnequalChannels);
        }
        Ok(Self { channels, frames })
    }
}

impl<S: Sample> Channels<S> for SliceChannels<'_, '_, S> {
    fn channel_count(&self) -> usize {
        self.channels.len()
    }

    fn frames(&self) -> usize {
        self.frames
    }

    fn channel(&self, index: usize) -> &[S] {
        self.channels[index]
    }
}

impl<S: Sample> ChannelsMut<S> for SliceChannels<'_, '_, S> {
    fn channel_mut(&mut self, index: usize) -> &mut [S] {
        self.channels[index]
    }
}

/// A range of frames inside another set of channels.
pub struct SubBlock<'a, S: Sample> {
    source: &'a mut dyn ChannelsMut<S>,
    range: Range<usize>,
}

impl<S: Sample> core::fmt::Debug for SubBlock<'_, S> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("SubBlock")
            .field("range", &self.range)
            .finish_non_exhaustive()
    }
}

impl<'a, S: Sample> SubBlock<'a, S> {
    pub fn new(
        source: &'a mut dyn ChannelsMut<S>,
        range: Range<usize>,
    ) -> Result<Self, BufferError> {
        if range.start > range.end || range.end > source.frames() {
            return Err(BufferError::FramesExceedCapacity {
                requested: range.end.max(range.start),
                capacity: source.frames(),
            });
        }
        Ok(Self { source, range })
    }
}

impl<S: Sample> Channels<S> for SubBlock<'_, S> {
    fn channel_count(&self) -> usize {
        self.source.channel_count()
    }

    fn frames(&self) -> usize {
        self.range.len()
    }

    fn channel(&self, index: usize) -> &[S] {
        &self.source.channel(index)[self.range.clone()]
    }
}

impl<S: Sample> ChannelsMut<S> for SubBlock<'_, S> {
    fn channel_mut(&mut self, index: usize) -> &mut [S] {
        &mut self.source.channel_mut(index)[self.range.clone()]
    }
}
