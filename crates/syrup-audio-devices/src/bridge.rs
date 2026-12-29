use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use syrup_audio_basics::{AudioBuffer, Channels, ChannelsMut};

use syrup_dsp::{DspError, ResampleQuality, SincResampler};
use syrup_rt::{Consumer, Producer, spsc};

/// The largest change of speed that corrects two clocks. Real clocks differ by far less.
const MOST_CORRECTION: f64 = 0.005;
const MOST_TARGET_SECONDS: f64 = 0.25;

/// Takes recorded audio on the thread of the input device.
pub(crate) struct BridgeInput {
    queue: Producer<f32>,
    drops: Arc<AtomicU64>,
}

impl BridgeInput {
    /// Only whole blocks go in, so the channels stay in order.
    pub(crate) fn push(&mut self, interleaved: &[f32]) {
        if !self.queue.push_all(interleaved) {
            self.drops.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Gives recorded audio to the thread of the output device, at the speed of that device.
pub(crate) struct BridgeOutput {
    queue: Consumer<f32>,
    channels: usize,
    drops: Arc<AtomicU64>,
    resampler: Option<SincResampler<f32>>,
    /// The frames that should wait in the queue.
    target: f64,
    most_target: f64,
    fill: f64,
    is_flowing: bool,
}

/// The two clocks and the blocks of a bridge.
pub(crate) struct BridgeSetup {
    pub(crate) input_rate: u32,
    pub(crate) output_rate: u32,
    pub(crate) channels: usize,
    pub(crate) input_frames: usize,
    pub(crate) output_frames: usize,
    pub(crate) has_one_clock: bool,
}

pub(crate) fn bridge(
    setup: &BridgeSetup,
    drops: &Arc<AtomicU64>,
) -> Result<(BridgeInput, BridgeOutput), DspError> {
    let (from, to) = (f64::from(setup.input_rate), f64::from(setup.output_rate));
    let is_direct = setup.has_one_clock && setup.input_rate == setup.output_rate;
    let resampler = (!is_direct)
        .then(|| {
            SincResampler::new(
                (from, to),
                1.0 + MOST_CORRECTION,
                ResampleQuality::default(),
                setup.output_frames,
                setup.channels,
            )
        })
        .transpose()?;
    let used = (setup.output_frames as f64 * from / to).ceil();
    let target = setup.input_frames as f64 + used + 32.0;
    let most_target = (from * MOST_TARGET_SECONDS).max(target);
    let capacity = (most_target * 3.0) as usize * setup.channels;
    let (producer, consumer) = spsc(capacity);
    Ok((
        BridgeInput {
            queue: producer,
            drops: Arc::clone(drops),
        },
        BridgeOutput {
            queue: consumer,
            channels: setup.channels,
            drops: Arc::clone(drops),
            resampler,
            target,
            most_target,
            fill: target,
            is_flowing: false,
        },
    ))
}

fn pop_frames(queue: &mut Consumer<f32>, target: &mut dyn ChannelsMut<f32>) -> bool {
    let channels = target.channel_count();
    for frame in 0..target.frames() {
        if queue.len() < channels {
            return false;
        }
        for channel in 0..channels {
            target.channel_mut(channel)[frame] = queue.pop().unwrap_or(0.0);
        }
    }
    true
}

impl BridgeOutput {
    /// Fills `output`, with silence when too little was recorded.
    pub(crate) fn pull(&mut self, output: &mut AudioBuffer<f32>) {
        let waiting = self.queue.len() / self.channels;
        if !self.is_flowing {
            if (waiting as f64) < self.target {
                output.clear();
                return;
            }
            self.is_flowing = true;
            self.fill = self.target;
            self.skip(waiting - self.target as usize);
        } else if waiting as f64 > self.target * 2.0 + output.frames() as f64 * 2.0 {
            self.skip(waiting - self.target as usize);
            self.fill = self.target;
            self.drops.fetch_add(1, Ordering::Relaxed);
        }
        let mut is_whole = true;
        let queue = &mut self.queue;
        if let Some(resampler) = &mut self.resampler {
            let waiting = (queue.len() / self.channels) as f64;
            self.fill += (waiting - self.fill) * 0.02;
            let excess = (self.fill - self.target) / self.target;
            resampler.set_speed(1.0 + excess * MOST_CORRECTION);
            resampler.process(output, |input| is_whole &= pop_frames(queue, input));
        } else {
            output.clear();
            is_whole = pop_frames(queue, output);
        }
        if !is_whole {
            self.is_flowing = false;
            self.target = (self.target * 1.25).min(self.most_target);
            self.drops.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn skip(&mut self, frames: usize) {
        for _ in 0..frames * self.channels {
            self.queue.pop();
        }
    }
}
