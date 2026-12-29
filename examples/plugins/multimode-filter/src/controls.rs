use syrup::dsp::FilterMode;
use syrup::processors::{Param, ParamChoice, Params};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Model {
    /// 24 dB per octave, with saturation in every stage.
    Ladder,
    /// 12 dB per octave, with resonance that gives way when it gets loud.
    #[name = "State variable"]
    StateVariable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Mode {
    #[name = "Low-pass"]
    LowPass,
    #[name = "High-pass"]
    HighPass,
    #[name = "Band-pass"]
    BandPass,
    Notch,
}

impl Mode {
    pub(crate) fn filter(self) -> FilterMode {
        match self {
            Self::LowPass => FilterMode::LowPass,
            Self::HighPass => FilterMode::HighPass,
            Self::BandPass => FilterMode::BandPass,
            Self::Notch => FilterMode::Notch,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Shape {
    Sine,
    Triangle,
    Saw,
    Square,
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
    #[name = "1/16"]
    Sixteenth,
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
            Self::Sixteenth => 0.25,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Quality {
    #[name = "1x"]
    One,
    #[name = "2x"]
    Two,
    #[name = "4x"]
    Four,
}

impl Quality {
    pub(crate) fn factor(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Four => 4,
        }
    }
}

#[derive(Params)]
pub struct Controls {
    #[param(id = "model", default = Model::Ladder)]
    pub(crate) model: Param<Model>,
    #[param(id = "mode", default = Mode::LowPass)]
    pub(crate) mode: Param<Mode>,
    #[param(id = "cutoff", range = 20.0..=20000.0, default = 1000.0, centre = 640.0, unit = "Hz", decimals = 0)]
    pub(crate) cutoff: Param<f64>,
    #[param(id = "resonance", range = 0.0..=100.0, default = 20.0, unit = "%", decimals = 0)]
    pub(crate) resonance: Param<f64>,
    #[param(id = "drive", range = 0.0..=24.0, default = 0.0, unit = "dB", decimals = 1)]
    pub(crate) drive: Param<f64>,
    #[param(id = "lfo_depth", name = "LFO depth", range = 0.0..=5.0, default = 0.0, unit = "oct", decimals = 2)]
    pub(crate) lfo_depth: Param<f64>,
    #[param(id = "lfo_shape", name = "LFO shape", default = Shape::Sine)]
    pub(crate) lfo_shape: Param<Shape>,
    #[param(id = "lfo_sync", name = "LFO sync", default = true)]
    pub(crate) lfo_sync: Param<bool>,
    #[param(id = "lfo_rate", name = "LFO rate", range = 0.02..=20.0, default = 1.0, centre = 1.0, unit = "Hz", decimals = 2)]
    pub(crate) lfo_rate: Param<f64>,
    #[param(id = "lfo_length", name = "LFO length", default = Length::Quarter)]
    pub(crate) lfo_length: Param<Length>,
    #[param(id = "envelope", name = "Envelope amount", range = -5.0..=5.0, default = 0.0, unit = "oct", decimals = 2)]
    pub(crate) envelope: Param<f64>,
    #[param(id = "sensitivity", range = 0.0..=36.0, default = 12.0, unit = "dB", decimals = 1)]
    pub(crate) sensitivity: Param<f64>,
    #[param(id = "attack", range = 0.1..=200.0, default = 5.0, centre = 10.0, unit = "ms", decimals = 1)]
    pub(crate) attack: Param<f64>,
    #[param(id = "release", range = 5.0..=2000.0, default = 150.0, centre = 150.0, unit = "ms", decimals = 0)]
    pub(crate) release: Param<f64>,
    #[param(id = "key_track", name = "Key tracking", range = 0.0..=100.0, default = 0.0, unit = "%", decimals = 0)]
    pub(crate) key_track: Param<f64>,
    #[param(id = "output", range = -24.0..=24.0, default = 0.0, unit = "dB", decimals = 1)]
    pub(crate) output: Param<f64>,
    #[param(id = "mix", range = 0.0..=100.0, default = 100.0, unit = "%", decimals = 0)]
    pub(crate) mix: Param<f64>,
    #[param(id = "oversampling", default = Quality::Two, restarts)]
    pub(crate) oversampling: Param<Quality>,
    #[param(id = "bypass", default = false, bypass)]
    pub(crate) bypass: Param<bool>,
}
