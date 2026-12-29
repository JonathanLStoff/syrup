use syrup::processors::{Param, ParamChoice, Params};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Mode {
    Chorus,
    Flanger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Voices {
    #[name = "2"]
    Two,
    #[name = "4"]
    Four,
    #[name = "6"]
    Six,
}

impl Voices {
    pub(crate) fn count(self) -> usize {
        match self {
            Self::Two => 2,
            Self::Four => 4,
            Self::Six => 6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Length {
    #[name = "4 bars"]
    FourBars,
    #[name = "2 bars"]
    TwoBars,
    #[name = "1 bar"]
    Bar,
    #[name = "1/2"]
    Half,
    #[name = "1/4"]
    Quarter,
    #[name = "1/8"]
    Eighth,
}

impl Length {
    /// In quarter notes, with four in a bar.
    pub(crate) fn beats(self) -> f64 {
        match self {
            Self::FourBars => 16.0,
            Self::TwoBars => 8.0,
            Self::Bar => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
        }
    }
}

#[derive(Params)]
pub struct Controls {
    #[param(id = "mode", default = Mode::Chorus)]
    pub(crate) mode: Param<Mode>,
    #[param(id = "voices", default = Voices::Four)]
    pub(crate) voices: Param<Voices>,
    #[param(id = "through_zero", name = "Through zero", default = false, restarts)]
    pub(crate) through_zero: Param<bool>,
    #[param(id = "sync", default = false)]
    pub(crate) sync: Param<bool>,
    #[param(id = "rate", range = 0.02..=10.0, default = 0.5, centre = 0.7, unit = "Hz", decimals = 2)]
    pub(crate) rate: Param<f64>,
    #[param(id = "length", default = Length::Bar)]
    pub(crate) length: Param<Length>,
    #[param(id = "delay", range = 0.5..=30.0, default = 12.0, centre = 6.0, unit = "ms", decimals = 1)]
    pub(crate) delay: Param<f64>,
    #[param(id = "depth", range = 0.0..=100.0, default = 25.0, unit = "%", decimals = 0)]
    pub(crate) depth: Param<f64>,
    #[param(id = "stereo", range = 0.0..=180.0, default = 180.0, unit = "°", decimals = 0)]
    pub(crate) stereo: Param<f64>,
    #[param(id = "feedback", range = -95.0..=95.0, default = 0.0, unit = "%", decimals = 0)]
    pub(crate) feedback: Param<f64>,
    #[param(id = "low_cut", name = "Keep lows below", range = 20.0..=500.0, default = 80.0, centre = 120.0, unit = "Hz", decimals = 0)]
    pub(crate) low_cut: Param<f64>,
    #[param(id = "mix", range = 0.0..=100.0, default = 50.0, unit = "%", decimals = 0)]
    pub(crate) mix: Param<f64>,
    #[param(id = "bypass", default = false, bypass)]
    pub(crate) bypass: Param<bool>,
}
