use syrup::processors::{Param, ParamChoice, Params};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Curve {
    Tape,
    Triode,
    Pentode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Quality {
    #[name = "1x"]
    One,
    #[name = "2x"]
    Two,
    #[name = "4x"]
    Four,
    #[name = "8x"]
    Eight,
}

#[derive(Params)]
pub struct Controls {
    #[param(id = "curve", default = Curve::Tape)]
    pub(crate) curve: Param<Curve>,
    #[param(id = "drive", range = 0.0..=36.0, default = 9.0, unit = "dB", decimals = 1)]
    pub(crate) drive: Param<f64>,
    #[param(id = "bias", range = -100.0..=100.0, default = 0.0, unit = "%", decimals = 0)]
    pub(crate) bias: Param<f64>,
    #[param(id = "tone", range = -12.0..=12.0, default = 0.0, unit = "dB", decimals = 1)]
    pub(crate) tone: Param<f64>,
    #[param(id = "auto_gain", name = "Auto gain", default = true)]
    pub(crate) auto_gain: Param<bool>,
    #[param(id = "output", range = -24.0..=12.0, default = 0.0, centre = 0.0, unit = "dB", decimals = 1)]
    pub(crate) output: Param<f64>,
    #[param(id = "mix", range = 0.0..=100.0, default = 100.0, unit = "%", decimals = 0)]
    pub(crate) mix: Param<f64>,
    #[param(id = "oversampling", default = Quality::Four, restarts)]
    pub(crate) oversampling: Param<Quality>,
    #[param(id = "bypass", default = false, bypass)]
    pub(crate) bypass: Param<bool>,
}
