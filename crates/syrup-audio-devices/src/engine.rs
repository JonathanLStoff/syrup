use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::Instant;

use cpal::{FromSample, SizedSample};
use syrup_audio_basics::{AudioBuffer, Channels, ChannelsMut, ScopedNoDenormals};

use crate::AudioCallback;
use crate::bridge::BridgeOutput;

/// What the audio thread and the manager both use.
#[derive(Default)]
pub(crate) struct Shared {
    callback: Mutex<Option<Box<dyn AudioCallback>>>,
    has_panicked: AtomicBool,
    load: AtomicU32,
    pub(crate) drops: Arc<AtomicU64>,
    /// The device stopped or changed, so the streams must be made again.
    pub(crate) is_lost: AtomicBool,
}

impl Shared {
    /// Waits for the block that runs now, so never call this on the audio thread.
    pub(crate) fn callback(&self) -> MutexGuard<'_, Option<Box<dyn AudioCallback>>> {
        self.callback.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn allow_callback(&self) {
        self.has_panicked.store(false, Ordering::Relaxed);
    }

    /// The part of the time that the callback needs, from 0 to 1 and above when it is too slow.
    pub(crate) fn load(&self) -> f32 {
        f32::from_bits(self.load.load(Ordering::Relaxed))
    }

    pub(crate) fn heard(&self, error: &cpal::Error) {
        use cpal::ErrorKind::*;
        match error.kind() {
            Xrun => {
                self.drops.fetch_add(1, Ordering::Relaxed);
            }
            DeviceNotAvailable | StreamInvalidated | DeviceChanged | BackendError => {
                self.is_lost.store(true, Ordering::Release);
            }
            _ => {}
        }
    }
}

/// Runs the callback for one stream.
pub(crate) struct Engine {
    pub(crate) shared: Arc<Shared>,
    pub(crate) bridge: Option<BridgeOutput>,
    pub(crate) input: AudioBuffer<f32>,
    pub(crate) output: AudioBuffer<f32>,
    pub(crate) sample_rate: f64,
}

impl Engine {
    /// Fills a block of the output device.
    pub(crate) fn play<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T]) {
        let _denormals = ScopedNoDenormals::new();
        let start = Instant::now();
        let channels = self.output.channel_count();
        for part in data.chunks_mut(self.output.capacity() * channels) {
            self.set_frames(part.len() / channels);
            if let Some(bridge) = &mut self.bridge {
                bridge.pull(&mut self.input);
            }
            self.run();
            for channel in 0..channels {
                let samples = self.output.channel(channel);
                let targets = part.iter_mut().skip(channel).step_by(channels);
                for (target, sample) in targets.zip(samples) {
                    *target = T::from_sample(if T::FORMAT.is_float() {
                        *sample
                    } else {
                        sample.clamp(-1.0, 1.0)
                    });
                }
            }
        }
        self.measure(start, data.len() / channels);
    }

    /// Hears a block of the input device when there is no output device.
    pub(crate) fn hear(&mut self, interleaved: &[f32]) {
        let _denormals = ScopedNoDenormals::new();
        let start = Instant::now();
        let channels = self.input.channel_count();
        for part in interleaved.chunks(self.input.capacity() * channels) {
            self.set_frames(part.len() / channels);
            for channel in 0..channels {
                let samples = part.iter().skip(channel).step_by(channels);
                let targets = self.input.channel_mut(channel).iter_mut();
                targets.zip(samples).for_each(|(to, from)| *to = *from);
            }
            self.run();
        }
        self.measure(start, interleaved.len() / channels);
    }

    fn set_frames(&mut self, frames: usize) {
        for buffer in [&mut self.input, &mut self.output] {
            buffer
                .set_frames(frames)
                .expect("blocks are cut to the size of the buffers");
        }
        self.output.clear();
    }

    fn run(&mut self) {
        let mut callback = match self.shared.callback.try_lock() {
            Ok(callback) => callback,
            Err(TryLockError::Poisoned(error)) => error.into_inner(),
            Err(TryLockError::WouldBlock) => return,
        };
        if self.shared.has_panicked.load(Ordering::Relaxed) {
            return;
        }
        if let Some(callback) = &mut *callback {
            let (input, output) = (&self.input, &mut self.output);
            if catch_unwind(AssertUnwindSafe(|| callback.process(input, output))).is_err() {
                self.shared.has_panicked.store(true, Ordering::Relaxed);
                self.output.clear();
            }
        }
    }

    fn measure(&self, start: Instant, frames: usize) {
        if frames == 0 {
            return;
        }
        let used = start.elapsed().as_secs_f64() * self.sample_rate / frames as f64;
        let load = self.shared.load();
        let load = load + (used as f32 - load) * 0.1;
        self.shared.load.store(load.to_bits(), Ordering::Relaxed);
    }
}
