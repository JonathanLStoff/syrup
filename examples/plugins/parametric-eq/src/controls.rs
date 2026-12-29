use syrup::processors::{Param, ParamChoice, ParamSpec, Params};

pub(crate) const BANDS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Kind {
    Bell,
    #[name = "Low shelf"]
    LowShelf,
    #[name = "High shelf"]
    HighShelf,
    #[name = "Low cut"]
    LowCut,
    #[name = "High cut"]
    HighCut,
    Notch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Placement {
    Stereo,
    Mid,
    Side,
}

/// How steep the cuts are, in decibels per octave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Slope {
    #[name = "6 dB"]
    Six,
    #[name = "12 dB"]
    Twelve,
    #[name = "18 dB"]
    Eighteen,
    #[name = "24 dB"]
    TwentyFour,
    #[name = "36 dB"]
    ThirtySix,
    #[name = "48 dB"]
    FortyEight,
}

impl Slope {
    /// The order of the filter.
    pub(crate) fn order(self) -> usize {
        match self {
            Self::Six => 1,
            Self::Twelve => 2,
            Self::Eighteen => 3,
            Self::TwentyFour => 4,
            Self::ThirtySix => 6,
            Self::FortyEight => 8,
        }
    }
}

#[derive(Params)]
pub struct Band {
    #[param(id = "on", default = false)]
    pub(crate) on: Param<bool>,
    #[param(id = "kind", default = Kind::Bell)]
    pub(crate) kind: Param<Kind>,
    #[param(id = "placement", default = Placement::Stereo)]
    pub(crate) placement: Param<Placement>,
    #[param(id = "frequency", range = 20.0..=20000.0, default = 1000.0, centre = 640.0, unit = "Hz", decimals = 0)]
    pub(crate) frequency: Param<f64>,
    #[param(id = "gain", range = -18.0..=18.0, default = 0.0, unit = "dB", decimals = 1)]
    pub(crate) gain: Param<f64>,
    #[param(id = "q", name = "Q", range = 0.1..=20.0, default = 0.71, centre = 1.4, decimals = 2)]
    pub(crate) q: Param<f64>,
    #[param(id = "slope", default = Slope::Twelve)]
    pub(crate) slope: Param<Slope>,
}

#[derive(Params)]
pub struct Controls {
    #[nested(id_prefix = "b1.", group = "Band 1")]
    pub(crate) band_1: Band,
    #[nested(id_prefix = "b2.", group = "Band 2")]
    pub(crate) band_2: Band,
    #[nested(id_prefix = "b3.", group = "Band 3")]
    pub(crate) band_3: Band,
    #[nested(id_prefix = "b4.", group = "Band 4")]
    pub(crate) band_4: Band,
    #[nested(id_prefix = "b5.", group = "Band 5")]
    pub(crate) band_5: Band,
    #[nested(id_prefix = "b6.", group = "Band 6")]
    pub(crate) band_6: Band,
    #[nested(id_prefix = "b7.", group = "Band 7")]
    pub(crate) band_7: Band,
    #[nested(id_prefix = "b8.", group = "Band 8")]
    pub(crate) band_8: Band,
    #[param(id = "output", range = -24.0..=24.0, default = 0.0, unit = "dB", decimals = 1)]
    pub(crate) output: Param<f64>,
    #[param(id = "bypass", default = false, bypass)]
    pub(crate) bypass: Param<bool>,
}

impl Controls {
    pub(crate) fn bands(&self) -> [&Band; BANDS] {
        [
            &self.band_1,
            &self.band_2,
            &self.band_3,
            &self.band_4,
            &self.band_5,
            &self.band_6,
            &self.band_7,
            &self.band_8,
        ]
    }

    /// The parameters, with a useful start for each band.
    pub(crate) fn declared() -> Vec<ParamSpec> {
        const STARTS: [(Kind, f64); BANDS] = [
            (Kind::LowCut, 30.0),
            (Kind::LowShelf, 100.0),
            (Kind::Bell, 250.0),
            (Kind::Bell, 600.0),
            (Kind::Bell, 1500.0),
            (Kind::Bell, 4000.0),
            (Kind::HighShelf, 9000.0),
            (Kind::HighCut, 18_000.0),
        ];
        let mut specs = Self::specs();
        for (index, (kind, frequency)) in STARTS.into_iter().enumerate() {
            for (name, default) in [("kind", kind as usize as f64), ("frequency", frequency)] {
                let id = format!("b{}.{name}", index + 1);
                if let Some(spec) = specs.iter_mut().find(|spec| spec.id == id) {
                    spec.default = default;
                }
            }
        }
        specs
    }
}
