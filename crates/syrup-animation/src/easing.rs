use std::time::Duration;

/// How a value speeds up and slows down on its way from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub enum Easing {
    Linear,
    /// The two control points of a curve, as in the `cubic-bezier` function of CSS.
    Curve(f64, f64, f64, f64),
    /// Moves in jumps.
    Steps(u32),
    /// Goes past the end and comes back.
    Spring(Spring),
    /// Falls on the end and bounces off.
    Bounce,
    #[default]
    Standard,
}

impl Easing {
    pub const IN: Self = Self::Curve(0.42, 0.0, 1.0, 1.0);
    pub const OUT: Self = Self::Curve(0.0, 0.0, 0.58, 1.0);
    pub const IN_OUT: Self = Self::Curve(0.42, 0.0, 0.58, 1.0);
    pub const IN_CUBIC: Self = Self::Curve(0.32, 0.0, 0.67, 0.0);
    pub const OUT_CUBIC: Self = Self::Curve(0.33, 1.0, 0.68, 1.0);
    pub const IN_OUT_CUBIC: Self = Self::Curve(0.65, 0.0, 0.35, 1.0);
    /// Moves back a little before it starts.
    pub const IN_BACK: Self = Self::Curve(0.36, 0.0, 0.66, -0.56);
    /// Goes a little too far before it ends.
    pub const OUT_BACK: Self = Self::Curve(0.34, 1.56, 0.64, 1.0);

    /// The value at a part of the time. Both go from 0 to 1, but a value can go past its end on
    /// the way.
    pub fn at(self, time: f64) -> f64 {
        if time <= 0.0 {
            return 0.0;
        }
        if time >= 1.0 || time.is_nan() {
            return 1.0;
        }
        match self {
            Self::Linear => time,
            Self::Standard => curve(0.25, 0.1, 0.25, 1.0, time),
            Self::Curve(x1, y1, x2, y2) => curve(x1, y1, x2, y2, time),
            Self::Steps(steps) => (time * f64::from(steps)).floor() / f64::from(steps.max(1)),
            Self::Spring(spring) => spring.at(time * spring.duration().as_secs_f64()),
            Self::Bounce => bounce(time),
        }
    }
}

fn curve(x1: f64, y1: f64, x2: f64, y2: f64, time: f64) -> f64 {
    let (x1, x2) = (x1.clamp(0.0, 1.0), x2.clamp(0.0, 1.0));
    let bezier = |a: f64, b: f64, t: f64| {
        let rest = 1.0 - t;
        3.0 * rest * rest * t * a + 3.0 * rest * t * t * b + t * t * t
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        if bezier(x1, x2, middle) < time {
            low = middle;
        } else {
            high = middle;
        }
    }
    bezier(y1, y2, (low + high) / 2.0)
}

fn bounce(time: f64) -> f64 {
    const STRENGTH: f64 = 7.5625;
    const PART: f64 = 2.75;
    let (shift, height) = if time < 1.0 / PART {
        (0.0, 0.0)
    } else if time < 2.0 / PART {
        (1.5, 0.75)
    } else if time < 2.5 / PART {
        (2.25, 0.9375)
    } else {
        (2.625, 0.984_375)
    };
    let time = time - shift / PART;
    STRENGTH * time * time + height
}

/// A weight on a spring that starts at 0 and comes to rest at 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    frequency: f64,
    damping: f64,
}

impl Default for Spring {
    fn default() -> Self {
        Self::new(0.4, 0.2)
    }
}

impl Spring {
    /// `period` is the time of one swing in seconds. `bounce` goes from 0 for none to 1 for a
    /// spring that hardly stops.
    pub fn new(period: f64, bounce: f64) -> Self {
        Self {
            frequency: std::f64::consts::TAU / period.clamp(0.01, 100.0),
            damping: 1.0 - bounce.clamp(0.0, 0.95),
        }
    }

    /// The time until it is so close to rest that nobody sees the difference.
    pub fn duration(self) -> Duration {
        const REST: f64 = 0.001;
        let slowest = self.damping * self.frequency;
        let extra = if self.damping >= 1.0 { 1.35 } else { 1.0 };
        Duration::from_secs_f64(extra * -REST.ln() / slowest)
    }

    fn at(self, seconds: f64) -> f64 {
        let (frequency, damping) = (self.frequency, self.damping);
        let fade = (-damping * frequency * seconds).exp();
        if damping >= 1.0 {
            return 1.0 - fade * (1.0 + frequency * seconds);
        }
        let swing = frequency * (1.0 - damping * damping).sqrt();
        let (sin, cos) = (swing * seconds).sin_cos();
        1.0 - fade * (cos + damping * frequency / swing * sin)
    }
}
