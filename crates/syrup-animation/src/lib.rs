//! Easing, springs and timelines for interfaces.
//!
//! An [`Animation`] only knows how a value from 0 to 1 moves with time. An [`Animator`] runs many
//! of them, and needs one call for each picture on the screen.

mod animation;
mod animator;
mod easing;
mod motion;

pub use animation::{Animation, Progress, Repeat, Timeline};
pub use animator::{AnimationId, Animator};
pub use easing::{Easing, Spring};
pub use motion::{Motion, prefers_reduced_motion};
