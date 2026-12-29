use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

const SMOOTHING: f32 = 0.1;

/// Measures how much of its time the audio thread needs. Any thread can read the result.
#[derive(Debug, Default)]
pub struct LoadMeasurer {
    load: AtomicU32,
    overruns: AtomicU64,
}

impl LoadMeasurer {
    /// Measures one block of `frames`, until the result is dropped.
    pub fn block(&self, frames: usize, sample_rate: f64) -> LoadTimer<'_> {
        LoadTimer {
            measurer: self,
            start: Instant::now(),
            seconds: frames as f64 / sample_rate,
        }
    }

    /// The smoothed part of the time that is used, from 0 to 1, and above 1 when it is too slow.
    pub fn load(&self) -> f32 {
        f32::from_bits(self.load.load(Ordering::Relaxed))
    }

    /// The blocks that took longer than they last.
    pub fn overruns(&self) -> u64 {
        self.overruns.load(Ordering::Relaxed)
    }

    pub fn reset(&self) {
        self.load.store(0, Ordering::Relaxed);
        self.overruns.store(0, Ordering::Relaxed);
    }
}

/// Adds the time until it is dropped to a [`LoadMeasurer`].
#[derive(Debug)]
#[must_use = "the measurement ends when this is dropped"]
pub struct LoadTimer<'a> {
    measurer: &'a LoadMeasurer,
    start: Instant,
    seconds: f64,
}

impl Drop for LoadTimer<'_> {
    fn drop(&mut self) {
        let used = (self.start.elapsed().as_secs_f64() / self.seconds) as f32;
        if !used.is_finite() {
            return;
        }
        let load = self.measurer.load();
        let load = load + (used - load) * SMOOTHING;
        self.measurer.load.store(load.to_bits(), Ordering::Relaxed);
        if used > 1.0 {
            self.measurer.overruns.fetch_add(1, Ordering::Relaxed);
        }
    }
}
