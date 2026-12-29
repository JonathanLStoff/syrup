use std::time::Duration;

use crate::{Easing, Spring};

/// How often an [`Animation`] runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    Times(u32),
    Forever,
}

/// Where an animation is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    /// From 0 to 1. Springs and some curves go past the ends on the way.
    pub value: f64,
    pub is_done: bool,
}

/// A value that moves from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Animation {
    duration: Duration,
    delay: Duration,
    easing: Easing,
    repeat: Repeat,
    alternates: bool,
}

impl Animation {
    pub fn new(duration: Duration) -> Self {
        Self {
            duration,
            delay: Duration::ZERO,
            easing: Easing::default(),
            repeat: Repeat::Times(1),
            alternates: false,
        }
    }

    pub fn milliseconds(duration: u64) -> Self {
        Self::new(Duration::from_millis(duration))
    }

    /// Takes as long as the spring needs.
    pub fn spring(spring: Spring) -> Self {
        Self::new(spring.duration()).easing(Easing::Spring(spring))
    }

    pub fn easing(mut self, easing: Easing) -> Self {
        self.easing = easing;
        self
    }

    /// Waits before the first run.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn repeat(mut self, repeat: Repeat) -> Self {
        self.repeat = repeat;
        self
    }

    /// Runs every second time backwards.
    pub fn alternate(mut self) -> Self {
        self.alternates = true;
        self
    }

    /// The time until the end, with the delay. `None` if it never ends.
    pub fn total(&self) -> Option<Duration> {
        match self.repeat {
            Repeat::Times(times) => Some(
                self.delay
                    .saturating_add(self.duration.saturating_mul(times)),
            ),
            Repeat::Forever => None,
        }
    }

    pub fn at(&self, elapsed: Duration) -> Progress {
        if self.total().is_some_and(|total| elapsed >= total) {
            return Progress {
                value: self.last_value(),
                is_done: true,
            };
        }
        let elapsed = elapsed.saturating_sub(self.delay).as_secs_f64();
        let duration = self.duration.as_secs_f64();
        let runs = if duration > 0.0 {
            elapsed / duration
        } else {
            0.0
        };
        let is_backwards = self.alternates && runs.floor() % 2.0 == 1.0;
        let time = runs.fract();
        let time = if is_backwards { 1.0 - time } else { time };
        Progress {
            value: self.easing.at(time),
            is_done: false,
        }
    }

    /// The value it stays at. One that never ends counts as one run.
    pub fn last_value(&self) -> f64 {
        let is_backwards = match self.repeat {
            Repeat::Times(times) => self.alternates && times % 2 == 0,
            Repeat::Forever => false,
        };
        if is_backwards { 0.0 } else { 1.0 }
    }
}

/// Several animations with fixed places in time.
///
/// ```
/// use std::time::Duration;
/// use syrup_animation::{Animation, Timeline};
///
/// let mut timeline = Timeline::new();
/// let fade = timeline.then(Animation::milliseconds(200));
/// let slide = timeline.with(Animation::milliseconds(300));
/// let grow = timeline.then(Animation::milliseconds(100));
///
/// let at = timeline.at(Duration::from_millis(350));
/// assert!(at[fade].is_done && at[slide].is_done && !at[grow].is_done);
/// ```
#[derive(Clone, Debug, Default)]
pub struct Timeline {
    animations: Vec<(Duration, Animation)>,
    start: Duration,
    end: Duration,
}

impl Timeline {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an animation that starts when all before it are done. Returns its number. Animations
    /// that never end count as one run.
    pub fn then(&mut self, animation: Animation) -> usize {
        self.start = self.end;
        self.with(animation)
    }

    /// Adds an animation that starts together with the last one.
    pub fn with(&mut self, animation: Animation) -> usize {
        let once = animation.repeat(Repeat::Times(1)).total();
        let length = animation.total().or(once).unwrap_or_default();
        self.end = self.end.max(self.start.saturating_add(length));
        self.animations.push((self.start, animation));
        self.animations.len() - 1
    }

    /// Lets the next [`Timeline::then`] start later.
    pub fn wait(&mut self, time: Duration) {
        self.end = self.end.saturating_add(time);
    }

    pub fn duration(&self) -> Duration {
        self.end
    }

    /// Where each animation is, in the order they were added.
    pub fn at(&self, elapsed: Duration) -> Vec<Progress> {
        let animations = self.animations.iter();
        let progress = animations.map(|(start, animation)| match elapsed.checked_sub(*start) {
            Some(elapsed) => animation.at(elapsed),
            None => Progress {
                value: 0.0,
                is_done: false,
            },
        });
        progress.collect()
    }
}
