use std::time::Duration;

use crate::{Animation, Motion};

/// Names a running animation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AnimationId(u64);

type Step<T> = dyn FnMut(f64, &mut T);

struct Running<T> {
    id: AnimationId,
    animation: Animation,
    elapsed: Duration,
    step: Box<Step<T>>,
}

/// Runs animations that change a `T`.
pub struct Animator<T> {
    running: Vec<Running<T>>,
    next: u64,
    motion: Motion,
}

impl<T> std::fmt::Debug for Animator<T> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Animator")
            .field("running", &self.running.len())
            .field("motion", &self.motion)
            .finish_non_exhaustive()
    }
}

impl<T> Default for Animator<T> {
    fn default() -> Self {
        Self {
            running: Vec::new(),
            next: 0,
            motion: Motion::default(),
        }
    }
}

impl<T> Animator<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether to follow the setting of the system for reduced motion.
    pub fn set_motion(&mut self, motion: Motion) {
        self.motion = motion;
    }

    /// Starts an animation. `step` gets each new value. With reduced motion it gets only the last
    /// one, with the next picture.
    pub fn start(
        &mut self,
        animation: Animation,
        step: impl FnMut(f64, &mut T) + 'static,
    ) -> AnimationId {
        let id = AnimationId(self.next);
        self.next += 1;
        self.running.push(Running {
            id,
            animation,
            elapsed: Duration::ZERO,
            step: Box::new(step),
        });
        id
    }

    /// Stops an animation where it is.
    pub fn cancel(&mut self, id: AnimationId) {
        self.running.retain(|running| running.id != id);
    }

    pub fn is_running(&self, id: AnimationId) -> bool {
        self.running.iter().any(|running| running.id == id)
    }

    pub fn is_idle(&self) -> bool {
        self.running.is_empty()
    }

    /// Moves everything on. Call this for each picture on the screen.
    ///
    /// `animator` finds the animator in `target`, so that a step can start and stop animations.
    pub fn advance(target: &mut T, elapsed: Duration, animator: impl Fn(&mut T) -> &mut Self) {
        let is_reduced = animator(target).motion.is_reduced();
        let ids = animator(target).running.iter().map(|running| running.id);
        for id in ids.collect::<Vec<_>>() {
            let all = &mut animator(target).running;
            let Some(index) = all.iter().position(|running| running.id == id) else {
                continue;
            };
            let running = &mut all[index];
            running.elapsed = running.elapsed.saturating_add(elapsed);
            let mut progress = running.animation.at(running.elapsed);
            if is_reduced {
                progress.value = running.animation.last_value();
                progress.is_done = true;
            }
            let idle: Box<Step<T>> = Box::new(|_, _| ());
            let mut step = std::mem::replace(&mut running.step, idle);
            if progress.is_done {
                all.remove(index);
            }
            step(progress.value, target);
            let all = &mut animator(target).running;
            if let Some(running) = all.iter_mut().find(|running| running.id == id) {
                running.step = step;
            }
        }
    }
}
