use std::marker::PhantomData;
use std::ops::RangeInclusive;

use syrup_audio_basics::Sample;

use crate::{ParamHandle, ParamSpec, ParamStore};

/// Follows a parameter smoothly, with the same result for any block size.
///
/// Call [`SmoothedParam::prepare`] when the plugin prepares and take one value for each frame.
#[derive(Clone, Debug)]
pub struct SmoothedParam {
    handle: ParamHandle,
    seconds: f64,
    keep: f64,
    value: f64,
    /// Below this distance the value jumps to its target.
    near: f64,
}

impl SmoothedParam {
    /// After `milliseconds`, 63 % of a change is done.
    pub fn new(handle: ParamHandle, milliseconds: f64) -> Self {
        let (min, max) = handle.spec().range();
        Self {
            seconds: milliseconds.max(0.0) / 1000.0,
            keep: 0.0,
            value: handle.get(),
            near: (max - min) * 1e-6,
            handle,
        }
    }

    pub fn prepare(&mut self, sample_rate: f64) {
        let frames = self.seconds * sample_rate;
        self.keep = if frames > 0.0 {
            (-1.0 / frames).exp()
        } else {
            0.0
        };
        self.reset();
    }

    /// Jumps to the current value.
    pub fn reset(&mut self) {
        self.value = self.handle.get();
    }

    pub fn is_moving(&self) -> bool {
        self.handle.is_moving() || self.value != self.handle.get()
    }

    /// Writes one value for each frame of the current block. Call it once for each block.
    pub fn fill<S: Sample>(&mut self, values: &mut [S]) {
        if !self.is_moving() {
            values.fill(S::from_f64(self.value));
            return;
        }
        for (value, target) in values.iter_mut().zip(self.handle.values()) {
            let distance = (self.value - target) * self.keep;
            self.value = if distance.abs() <= self.near {
                target
            } else {
                target + distance
            };
            *value = S::from_f64(self.value);
        }
    }
}

/// A type that a parameter can hold.
pub trait ParamType: Copy + PartialEq + Send + Sync + 'static {
    fn from_plain(value: f64) -> Self;
    fn to_plain(self) -> f64;
}

/// A type whose parameters need a range.
#[diagnostic::on_unimplemented(
    message = "a parameter of type `{Self}` cannot have a range",
    note = "remove `range` from its `#[param(...)]`"
)]
pub trait RangedParam: ParamType {
    fn spec(id: &str, name: &str, range: RangeInclusive<Self>, default: Self) -> ParamSpec;
}

/// A type whose parameters have a fixed set of values.
#[diagnostic::on_unimplemented(
    message = "a parameter of type `{Self}` needs a range",
    note = "add `range = 0.0..=1.0` to its `#[param(...)]`, or derive `ParamChoice` for an enum"
)]
pub trait FixedParam: ParamType {
    fn spec(id: &str, name: &str, default: Self) -> ParamSpec;
}

macro_rules! float_param {
    ($($type:ty),+) => {$(
        impl ParamType for $type {
            fn from_plain(value: f64) -> Self {
                value as Self
            }

            fn to_plain(self) -> f64 {
                f64::from(self)
            }
        }

        impl RangedParam for $type {
            fn spec(id: &str, name: &str, range: RangeInclusive<Self>, default: Self) -> ParamSpec {
                let range = f64::from(*range.start())..=f64::from(*range.end());
                ParamSpec::float(id, name, range, f64::from(default))
            }
        }
    )+};
}

float_param!(f32, f64);

impl ParamType for i32 {
    fn from_plain(value: f64) -> Self {
        value.round() as Self
    }

    fn to_plain(self) -> f64 {
        f64::from(self)
    }
}

impl RangedParam for i32 {
    fn spec(id: &str, name: &str, range: RangeInclusive<Self>, default: Self) -> ParamSpec {
        ParamSpec::int(id, name, range, default)
    }
}

impl ParamType for bool {
    fn from_plain(value: f64) -> Self {
        value >= 0.5
    }

    fn to_plain(self) -> f64 {
        f64::from(u8::from(self))
    }
}

impl FixedParam for bool {
    fn spec(id: &str, name: &str, default: Self) -> ParamSpec {
        ParamSpec::bool(id, name, default)
    }
}

/// An enum that a parameter can choose from. Derive it with `#[derive(ParamChoice)]`.
pub trait ParamChoice: Copy + PartialEq + Send + Sync + 'static {
    /// Every variant with the name that people see.
    const CHOICES: &'static [(Self, &'static str)];
}

impl<T: ParamChoice> ParamType for T {
    fn from_plain(value: f64) -> Self {
        let index = (value.max(0.0) as usize).min(T::CHOICES.len() - 1);
        T::CHOICES[index].0
    }

    fn to_plain(self) -> f64 {
        let index = T::CHOICES.iter().position(|(choice, _)| *choice == self);
        index.unwrap_or(0) as f64
    }
}

impl<T: ParamChoice> FixedParam for T {
    fn spec(id: &str, name: &str, default: Self) -> ParamSpec {
        let names: Vec<&str> = T::CHOICES.iter().map(|(_, name)| *name).collect();
        ParamSpec::choice(id, name, &names, default.to_plain() as usize)
    }
}

/// One parameter of a struct that derives [`Params`].
#[derive(Clone, Debug)]
pub struct Param<T> {
    handle: ParamHandle,
    kind: PhantomData<fn() -> T>,
}

impl<T: ParamType> Param<T> {
    /// # Panics
    ///
    /// Panics if no parameter has this id.
    pub fn attach(store: &ParamStore, id: &str) -> Self {
        Self {
            handle: store.handle(id),
            kind: PhantomData,
        }
    }

    /// The value at the start of the current block.
    #[inline]
    pub fn get(&self) -> T {
        T::from_plain(self.handle.get())
    }

    /// Every value of the current block, frame by frame, without an end.
    pub fn values(&self) -> impl Iterator<Item = T> + '_ {
        self.handle.values().map(T::from_plain)
    }

    pub fn smoothed(&self, milliseconds: f64) -> SmoothedParam {
        self.handle.smoothed(milliseconds)
    }

    pub fn handle(&self) -> &ParamHandle {
        &self.handle
    }
}

/// What `#[derive(Params)]` needs from the type of a field.
#[doc(hidden)]
pub trait ParamField {
    type Type;

    fn ranged(
        id: &str,
        name: &str,
        range: RangeInclusive<Self::Type>,
        default: Self::Type,
    ) -> ParamSpec
    where
        Self::Type: RangedParam;

    fn fixed(id: &str, name: &str, default: Self::Type) -> ParamSpec
    where
        Self::Type: FixedParam;
}

impl<T: ParamType> ParamField for Param<T> {
    type Type = T;

    fn ranged(id: &str, name: &str, range: RangeInclusive<T>, default: T) -> ParamSpec
    where
        T: RangedParam,
    {
        T::spec(id, name, range, default)
    }

    fn fixed(id: &str, name: &str, default: T) -> ParamSpec
    where
        T: FixedParam,
    {
        T::spec(id, name, default)
    }
}

/// A struct of parameters. Derive it with `#[derive(Params)]`.
pub trait Params: Sized {
    /// The definitions, with `prefix` in front of every id.
    fn specs_with(prefix: &str) -> Vec<ParamSpec>;
    fn attach_with(store: &ParamStore, prefix: &str) -> Self;

    /// The definitions, for [`Plugin::params`](crate::Plugin::params).
    fn specs() -> Vec<ParamSpec> {
        Self::specs_with("")
    }

    /// Connects the fields to the parameters of a plugin instance.
    fn attach(store: &ParamStore) -> Self {
        Self::attach_with(store, "")
    }
}
