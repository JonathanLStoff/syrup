use std::ops::ControlFlow;

use syrup_audio_basics::{AudioBuffer, Channels, ChannelsMut};

use crate::PluginError;

/// Whether an offline processor listens to the whole clip before it changes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Analysis {
    #[default]
    None,
    /// The user may ask for it.
    Optional,
    /// Nothing is rendered without it.
    Required,
}

/// The clip that an offline processor works on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OfflineSetup {
    pub sample_rate: f64,
    pub channels: usize,
    /// The length of the clip.
    pub frames: u64,
    /// The most frames in one call.
    pub max_frames: usize,
}

/// Reads any part of the clip.
pub trait OfflineSource {
    /// Fills `target` with the sound from `position` on. Parts outside the clip become silent.
    /// Returns how many frames the clip had.
    fn read(&mut self, position: u64, target: &mut dyn ChannelsMut<f32>) -> usize;
}

impl OfflineSource for AudioBuffer<f32> {
    fn read(&mut self, position: u64, target: &mut dyn ChannelsMut<f32>) -> usize {
        target.clear();
        let start = usize::try_from(position).unwrap_or(usize::MAX);
        let count = self.frames().saturating_sub(start).min(target.frames());
        if count > 0 {
            for index in 0..self.channel_count().min(target.channel_count()) {
                target.channel_mut(index)[..count]
                    .copy_from_slice(&self.channel(index)[start..start + count]);
            }
        }
        count
    }
}

/// Processes whole clips instead of live sound, as in Pro Tools AudioSuite.
///
/// It can read any part of the clip at any time, and it writes the result from start to end.
/// It never runs on the audio thread, so it may allocate and take its time.
pub trait OfflineAudioProcessor: Send + 'static {
    /// The length of the result for a clip of `frames`. A longer one leaves room for a tail.
    fn output_frames(&self, frames: u64, sample_rate: f64) -> u64 {
        let _ = sample_rate;
        frames
    }

    /// Starts listening to a clip, forgetting what earlier passes found.
    fn prepare_analysis(&mut self, setup: &OfflineSetup) -> Result<(), PluginError> {
        let _ = setup;
        Ok(())
    }

    /// Hears the clip from start to end.
    fn analyze(&mut self, position: u64, audio: &dyn Channels<f32>) {
        let _ = (position, audio);
    }

    fn finish_analysis(&mut self) -> Result<(), PluginError> {
        Ok(())
    }

    /// Called before each result, which may be a repeated preview. Findings of the analysis must
    /// survive it.
    fn prepare(&mut self, setup: &OfflineSetup) -> Result<(), PluginError>;

    /// Writes all of `output`, which starts at `position`.
    fn render(
        &mut self,
        position: u64,
        source: &mut dyn OfflineSource,
        output: &mut dyn ChannelsMut<f32>,
    ) -> Result<(), PluginError>;
}

#[derive(Debug, thiserror::Error)]
pub enum OfflineError {
    #[error("offline processing was cancelled")]
    Cancelled,
    #[error("offline processing needs at least one channel and one frame per call")]
    EmptySetup,
    #[error(transparent)]
    Failed(#[from] PluginError),
}

/// Runs an offline processor over a clip, outside any plugin host.
///
/// `sink` receives the result from start to end. `progress` receives a number from 0 to 1 after
/// every step and can cancel.
pub fn render_offline(
    processor: &mut dyn OfflineAudioProcessor,
    setup: &OfflineSetup,
    analyze: bool,
    source: &mut dyn OfflineSource,
    sink: &mut dyn FnMut(&dyn Channels<f32>) -> Result<(), PluginError>,
    progress: &mut dyn FnMut(f64) -> ControlFlow<()>,
) -> Result<(), OfflineError> {
    if setup.channels == 0 || setup.max_frames == 0 {
        return Err(OfflineError::EmptySetup);
    }
    let length = processor.output_frames(setup.frames, setup.sample_rate);
    let heard = if analyze { setup.frames } else { 0 };
    let total = (heard + length).max(1) as f64;
    let mut report = |done: u64| match progress(done as f64 / total) {
        ControlFlow::Continue(()) => Ok(()),
        ControlFlow::Break(()) => Err(OfflineError::Cancelled),
    };
    let mut buffer = AudioBuffer::new(setup.channels, setup.max_frames);
    let step = |left: u64| left.min(setup.max_frames as u64) as usize;
    if analyze {
        processor.prepare_analysis(setup)?;
        let mut position = 0;
        while position < setup.frames {
            let frames = step(setup.frames - position);
            buffer.resize(setup.channels, frames);
            source.read(position, &mut buffer);
            processor.analyze(position, &buffer);
            position += frames as u64;
            report(position)?;
        }
        processor.finish_analysis()?;
    }
    processor.prepare(setup)?;
    let mut position = 0;
    while position < length {
        let frames = step(length - position);
        buffer.resize(setup.channels, frames);
        processor.render(position, source, &mut buffer)?;
        sink(&buffer)?;
        position += frames as u64;
        report(heard + position)?;
    }
    Ok(())
}
