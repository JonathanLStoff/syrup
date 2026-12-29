/// A value that moves to each new target in a straight line, avoiding clicks.
#[derive(Clone, Debug, PartialEq)]
pub struct SmoothedValue {
    current: f64,
    target: f64,
    step: f64,
    remaining: usize,
    length: usize,
}

impl SmoothedValue {
    pub fn new(value: f64) -> Self {
        Self {
            current: value,
            target: value,
            step: 0.0,
            remaining: 0,
            length: 0,
        }
    }

    /// Sets how long a change takes and jumps to the current target.
    pub fn prepare(&mut self, sample_rate: f64, seconds: f64) {
        self.length = (sample_rate * seconds).max(0.0) as usize;
        self.jump_to(self.target);
    }

    pub fn set_target(&mut self, target: f64) {
        if target == self.target {
            return;
        }
        if self.length == 0 {
            self.jump_to(target);
            return;
        }
        self.target = target;
        self.remaining = self.length;
        self.step = (target - self.current) / self.length as f64;
    }

    pub fn jump_to(&mut self, value: f64) {
        self.current = value;
        self.target = value;
        self.remaining = 0;
    }

    /// Ends a change at once.
    pub fn finish(&mut self) {
        self.jump_to(self.target);
    }

    #[inline]
    pub fn tick(&mut self) -> f64 {
        if self.remaining > 0 {
            self.remaining -= 1;
            self.current = if self.remaining == 0 {
                self.target
            } else {
                self.current + self.step
            };
        }
        self.current
    }

    /// The value now, without moving on.
    pub fn value(&self) -> f64 {
        self.current
    }

    pub fn is_moving(&self) -> bool {
        self.remaining > 0
    }
}

/// Attack, decay and release in seconds, and a sustain level from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdsrSettings {
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
}

impl Default for AdsrSettings {
    fn default() -> Self {
        Self {
            attack: 0.005,
            decay: 0.1,
            sustain: 0.7,
            release: 0.2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

/// A linear-segment envelope that restarts from its current level without clicking.
#[derive(Clone, Debug)]
pub struct Adsr {
    settings: AdsrSettings,
    sample_rate: f64,
    stage: Stage,
    level: f64,
    release_step: f64,
}

impl Adsr {
    pub fn new(sample_rate: f64, settings: AdsrSettings) -> Self {
        Self {
            settings,
            sample_rate,
            stage: Stage::Idle,
            level: 0.0,
            release_step: 0.0,
        }
    }

    pub fn set(&mut self, settings: AdsrSettings) {
        self.settings = settings;
    }

    pub fn note_on(&mut self) {
        self.stage = Stage::Attack;
    }

    pub fn note_off(&mut self) {
        if self.stage != Stage::Idle {
            self.release_step = self.step(self.level, self.settings.release);
            self.stage = Stage::Release;
        }
    }

    pub fn reset(&mut self) {
        self.stage = Stage::Idle;
        self.level = 0.0;
    }

    /// The level now, from 0 to 1, without moving on.
    pub fn level(&self) -> f64 {
        self.level
    }

    pub fn is_active(&self) -> bool {
        self.stage != Stage::Idle
    }

    fn step(&self, distance: f64, seconds: f64) -> f64 {
        distance / (seconds * self.sample_rate).max(1.0)
    }

    #[inline]
    pub fn tick(&mut self) -> f64 {
        let sustain = crate::math::limit(self.settings.sustain, 0.0, 1.0);
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level += self.step(1.0, self.settings.attack);
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                self.level -= self.step(1.0 - sustain, self.settings.decay);
                if self.level <= sustain || sustain >= 1.0 {
                    self.level = sustain;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.level = sustain,
            Stage::Release => {
                self.level -= self.release_step;
                if self.level <= 1.0e-9 {
                    self.reset();
                }
            }
        }
        self.level
    }
}

/// Follows a level, rising and falling at different speeds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ballistics {
    attack: f64,
    release: f64,
    level: f64,
}

impl Ballistics {
    /// Times are in seconds, for 63% of a change. Zero follows at once.
    pub fn set(&mut self, sample_rate: f64, attack: f64, release: f64) {
        let coefficient = |seconds: f64| {
            if seconds > 0.0 {
                (-1.0 / (seconds * sample_rate)).exp()
            } else {
                0.0
            }
        };
        self.attack = coefficient(attack);
        self.release = coefficient(release);
    }

    pub fn reset(&mut self, level: f64) {
        self.level = level;
    }

    pub fn level(&self) -> f64 {
        self.level
    }

    #[inline]
    pub fn tick(&mut self, input: f64) -> f64 {
        let coefficient = if input > self.level {
            self.attack
        } else {
            self.release
        };
        self.level = crate::math::snap_to_zero(input + coefficient * (self.level - input));
        self.level
    }
}
