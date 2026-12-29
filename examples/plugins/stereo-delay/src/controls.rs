use syrup::processors::{Param, ParamChoice, Params};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Routing {
    Stereo,
    #[name = "Ping-pong"]
    PingPong,
}

/// What a new delay time does to the echoes that already play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Change {
    /// The read head moves, which bends the pitch.
    Tape,
    /// The old and the new time crossfade.
    Clean,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Division {
    #[name = "1/1"]
    Whole,
    #[name = "1/2"]
    Half,
    #[name = "1/4"]
    Quarter,
    #[name = "1/8"]
    Eighth,
    #[name = "1/16"]
    Sixteenth,
    #[name = "1/32"]
    ThirtySecond,
}

impl Division {
    /// In quarter notes.
    pub(crate) fn beats(self) -> f64 {
        match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::ThirtySecond => 0.125,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Feel {
    Straight,
    Dotted,
    Triplet,
}

impl Feel {
    pub(crate) fn factor(self) -> f64 {
        match self {
            Self::Straight => 1.0,
            Self::Dotted => 1.5,
            Self::Triplet => 2.0 / 3.0,
        }
    }
}

#[derive(Params)]
pub struct Controls {
    #[param(id = "routing", default = Routing::Stereo)]
    pub(crate) routing: Param<Routing>,
    #[param(id = "sync", default = true)]
    pub(crate) sync: Param<bool>,
    #[param(id = "time", range = 1.0..=2000.0, default = 350.0, centre = 300.0, unit = "ms", decimals = 0)]
    pub(crate) time: Param<f64>,
    #[param(id = "division", default = Division::Eighth)]
    pub(crate) division: Param<Division>,
    #[param(id = "feel", default = Feel::Dotted)]
    pub(crate) feel: Param<Feel>,
    #[param(id = "offset", name = "Right offset", range = -50.0..=50.0, default = 0.0, unit = "%", decimals = 1)]
    pub(crate) offset: Param<f64>,
    #[param(id = "change", name = "Time change", default = Change::Tape)]
    pub(crate) change: Param<Change>,
    #[param(id = "feedback", range = 0.0..=110.0, default = 40.0, unit = "%", decimals = 0)]
    pub(crate) feedback: Param<f64>,
    #[param(id = "low_cut", name = "Low cut", range = 20.0..=2000.0, default = 80.0, centre = 200.0, unit = "Hz", decimals = 0)]
    pub(crate) low_cut: Param<f64>,
    #[param(id = "high_cut", name = "High cut", range = 500.0..=20000.0, default = 8000.0, centre = 4000.0, unit = "Hz", decimals = 0)]
    pub(crate) high_cut: Param<f64>,
    #[param(id = "saturation", range = 0.0..=100.0, default = 25.0, unit = "%", decimals = 0)]
    pub(crate) saturation: Param<f64>,
    #[param(id = "wobble", name = "Wow and flutter", range = 0.0..=100.0, default = 10.0, unit = "%", decimals = 0)]
    pub(crate) wobble: Param<f64>,
    #[param(id = "ducking", range = 0.0..=24.0, default = 0.0, unit = "dB", decimals = 1)]
    pub(crate) ducking: Param<f64>,
    #[param(id = "mix", range = 0.0..=100.0, default = 35.0, unit = "%", decimals = 0)]
    pub(crate) mix: Param<f64>,
    #[param(id = "bypass", default = false, bypass)]
    pub(crate) bypass: Param<bool>,
}
