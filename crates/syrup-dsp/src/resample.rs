use audioadapter_buffers::direct::SequentialSliceOfVecs;
use rubato::{Async, FixedAsync, Resampler as _, SincInterpolationParameters, WindowFunction};
use syrup_audio_basics::{AudioBuffer, Channels, ChannelsMut, Sample};

use crate::DspError;

/// The sample types that can be resampled: `f32` and `f64`.
pub trait ResamplerSample: Sample + rubato::Sample {}

impl<S: Sample + rubato::Sample> ResamplerSample for S {}

/// How much of the sound survives, against speed and delay.
///
/// The figures say up to where the response stays within 0.1 dB, as a part of half the lower
/// sample rate, when halving the rate. Smaller changes keep more. Noise stays below -130 dB.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResampleQuality {
    /// Flat up to 57%.
    Fast,
    /// Flat up to 85%.
    #[default]
    Good,
    /// Flat up to 94%.
    Best,
}

impl ResampleQuality {
    fn parameters(self) -> SincInterpolationParameters {
        let length = match self {
            Self::Fast => 64,
            Self::Good => 192,
            Self::Best => 512,
        };
        SincInterpolationParameters::new(length, WindowFunction::BlackmanHarris2)
    }
}

/// Changes the sample rate of running audio. Only [`SincResampler::new`] allocates.
pub struct SincResampler<S: ResamplerSample> {
    inner: Async<S>,
    input: AudioBuffer<S>,
    wide_input: Vec<Vec<S>>,
    output: Vec<Vec<S>>,
    max_frames: usize,
    most_speed: f64,
}

impl<S: ResamplerSample> std::fmt::Debug for SincResampler<S> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SincResampler")
            .field("ratio", &self.inner.resample_ratio())
            .field("channels", &self.output.len())
            .finish_non_exhaustive()
    }
}

fn engine<S: ResamplerSample>(
    (from, to): (f64, f64),
    most_speed: f64,
    quality: ResampleQuality,
    frames: usize,
    channels: usize,
) -> Result<Async<S>, DspError> {
    for rate in [from, to] {
        if !rate.is_finite() || rate <= 0.0 {
            return Err(DspError::SampleRate(rate));
        }
    }
    let invalid = |name, value| Err(DspError::Parameter { name, value });
    if !(1.0..=16.0).contains(&most_speed) {
        return invalid("most_speed", most_speed);
    }
    if channels == 0 {
        return invalid("channels", 0.0);
    }
    if frames == 0 {
        return invalid("frames", 0.0);
    }
    let parameters = quality.parameters();
    let fixed = FixedAsync::Output;
    Async::new_sinc(to / from, most_speed, &parameters, frames, channels, fixed).map_err(|_| {
        DspError::Parameter {
            name: "sample rate ratio",
            value: to / from,
        }
    })
}

impl<S: ResamplerSample> SincResampler<S> {
    /// Prepares to change audio from one sample rate to another.
    ///
    /// `most_speed` limits [`SincResampler::set_speed`]. Use 1 for a fixed ratio.
    pub fn new(
        (from, to): (f64, f64),
        most_speed: f64,
        quality: ResampleQuality,
        max_frames: usize,
        channels: usize,
    ) -> Result<Self, DspError> {
        let inner = engine((from, to), most_speed, quality, max_frames, channels)?;
        let most_input = inner.input_frames_max();
        Ok(Self {
            input: AudioBuffer::new(channels, most_input),
            wide_input: vec![vec![S::ZERO; most_input]; channels],
            output: vec![vec![S::ZERO; max_frames]; channels],
            inner,
            max_frames,
            most_speed,
        })
    }

    /// Fills `output` with resampled audio. `read` is called with blocks of the size needed, and
    /// must fill them with the next input. Channels that were not prepared are cleared.
    pub fn process(
        &mut self,
        output: &mut dyn ChannelsMut<S>,
        mut read: impl FnMut(&mut dyn ChannelsMut<S>),
    ) {
        let channels = self.output.len();
        let mut done = 0;
        while done < output.frames() {
            let frames = (output.frames() - done).min(self.max_frames);
            if let Some(resizable) = self.inner.as_resizable() {
                resizable
                    .set_chunk_size(frames)
                    .expect("the size was prepared");
            }
            let needed = self.inner.input_frames_next();
            self.input
                .set_frames(needed)
                .expect("the size was prepared");
            self.input.clear();
            read(&mut self.input);
            for (index, channel) in self.wide_input.iter_mut().enumerate() {
                channel[..needed].copy_from_slice(self.input.channel(index));
            }
            let from = SequentialSliceOfVecs::new(self.wide_input.as_slice(), channels, needed);
            let to = SequentialSliceOfVecs::new_mut(self.output.as_mut_slice(), channels, frames);
            let (from, mut to) = from.ok().zip(to.ok()).expect("the size was prepared");
            self.inner
                .process_into_buffer(&from, &mut to, None)
                .expect("the size was prepared");
            for index in 0..output.channel_count() {
                let target = &mut output.channel_mut(index)[done..done + frames];
                match self.output.get(index) {
                    Some(source) => target.copy_from_slice(&source[..frames]),
                    None => target.fill(S::ZERO),
                }
            }
            done += frames;
        }
    }

    /// Plays faster or slower, gliding to the new speed during the next block.
    /// It stays within the limit given to [`SincResampler::new`].
    ///
    /// High speeds let through more high frequencies than the output can hold.
    pub fn set_speed(&mut self, speed: f64) {
        let speed = crate::math::limit(speed, 1.0 / self.most_speed, self.most_speed);
        if let Some(adjustable) = self.inner.as_adjustable() {
            let _ = adjustable.set_resample_ratio_relative(1.0 / speed, true);
        }
    }

    /// Added delay in output samples.
    pub fn latency(&self) -> usize {
        self.inner.output_delay()
    }

    pub fn reset(&mut self) {
        self.inner.reset();
    }
}

/// Changes the sample rate of a whole recording. The result starts within one sample of the input.
pub fn resample<S: ResamplerSample>(
    audio: &dyn Channels<S>,
    (from, to): (f64, f64),
    quality: ResampleQuality,
) -> Result<AudioBuffer<S>, DspError> {
    let (channels, frames) = (audio.channel_count(), audio.frames());
    let mut inner = engine::<S>((from, to), 1.0, quality, 1024, channels)?;
    let input: Vec<Vec<S>> = (0..channels)
        .map(|index| audio.channel(index).to_vec())
        .collect();
    let needed = inner.process_all_needed_output_len(frames);
    let mut output = vec![vec![S::ZERO; needed]; channels];
    let source = SequentialSliceOfVecs::new(input.as_slice(), channels, frames);
    let target = SequentialSliceOfVecs::new_mut(output.as_mut_slice(), channels, needed);
    let (source, mut target) = source.ok().zip(target.ok()).expect("the sizes match");
    let (_, written) = inner
        .process_all_into_buffer(&source, &mut target, frames, None)
        .expect("the sizes match");
    let mut result = AudioBuffer::new(channels, written);
    for (index, channel) in output.iter().enumerate() {
        result
            .channel_mut(index)
            .copy_from_slice(&channel[..written]);
    }
    Ok(result)
}
