use syrup::processors::{Param, ParamChoice, Params};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Mode {
    Algorithm,
    Convolution,
    Blend,
}

/// The impulse response that the convolution uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Room {
    Room,
    Hall,
    Plate,
    #[name = "Your file"]
    File,
}

#[derive(Params)]
pub struct Controls {
    #[param(id = "mode", default = Mode::Algorithm)]
    pub(crate) mode: Param<Mode>,
    #[param(id = "blend", range = 0.0..=100.0, default = 50.0, unit = "%", decimals = 0)]
    pub(crate) blend: Param<f64>,
    #[param(id = "room", name = "Impulse", default = Room::Hall, restarts)]
    pub(crate) room: Param<Room>,
    #[param(id = "predelay", name = "Pre-delay", range = 0.0..=250.0, default = 15.0, centre = 50.0, unit = "ms", decimals = 0)]
    pub(crate) predelay: Param<f64>,
    #[param(id = "size", range = 0.0..=100.0, default = 60.0, unit = "%", decimals = 0)]
    pub(crate) size: Param<f64>,
    #[param(id = "decay", range = 0.2..=20.0, default = 2.5, centre = 2.5, unit = "s", decimals = 2)]
    pub(crate) decay: Param<f64>,
    #[param(id = "damping", range = 500.0..=20000.0, default = 6000.0, centre = 5000.0, unit = "Hz", decimals = 0)]
    pub(crate) damping: Param<f64>,
    #[param(id = "movement", range = 0.0..=100.0, default = 30.0, unit = "%", decimals = 0)]
    pub(crate) movement: Param<f64>,
    #[param(id = "width", range = 0.0..=150.0, default = 100.0, unit = "%", decimals = 0)]
    pub(crate) width: Param<f64>,
    #[param(id = "low_cut", name = "Low cut", range = 20.0..=1000.0, default = 80.0, centre = 150.0, unit = "Hz", decimals = 0)]
    pub(crate) low_cut: Param<f64>,
    #[param(id = "high_cut", name = "High cut", range = 1000.0..=20000.0, default = 14000.0, centre = 6000.0, unit = "Hz", decimals = 0)]
    pub(crate) high_cut: Param<f64>,
    #[param(id = "mix", range = 0.0..=100.0, default = 30.0, unit = "%", decimals = 0)]
    pub(crate) mix: Param<f64>,
    #[param(id = "bypass", default = false, bypass)]
    pub(crate) bypass: Param<bool>,
}
