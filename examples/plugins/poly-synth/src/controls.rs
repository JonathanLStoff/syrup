use syrup::dsp::{AdsrSettings, FilterMode, Waveform};
use syrup::processors::{Modulation, Param, ParamChoice, Params};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Wave {
    Saw,
    Square,
    Triangle,
    Sine,
}

impl From<Wave> for Waveform {
    fn from(wave: Wave) -> Self {
        match wave {
            Wave::Saw => Self::Saw,
            Wave::Square => Self::Square,
            Wave::Triangle => Self::Triangle,
            Wave::Sine => Self::Sine,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Filter {
    #[name = "Low pass"]
    LowPass,
    #[name = "Band pass"]
    BandPass,
    #[name = "High pass"]
    HighPass,
}

impl From<Filter> for FilterMode {
    fn from(filter: Filter) -> Self {
        match filter {
            Filter::LowPass => Self::LowPass,
            Filter::BandPass => Self::BandPass,
            Filter::HighPass => Self::HighPass,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Echo {
    #[name = "1/2"]
    Half,
    #[name = "1/4 dotted"]
    DottedQuarter,
    #[name = "1/4"]
    Quarter,
    #[name = "1/8 dotted"]
    DottedEighth,
    #[name = "1/8"]
    Eighth,
    #[name = "1/16"]
    Sixteenth,
}

impl Echo {
    /// In quarter notes.
    pub(crate) fn beats(self) -> f64 {
        match self {
            Self::Half => 2.0,
            Self::DottedQuarter => 1.5,
            Self::Quarter => 1.0,
            Self::DottedEighth => 0.75,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
        }
    }
}

#[derive(Params)]
pub struct Envelope {
    #[param(id = "attack", range = 0.001..=5.0, default = 0.005, centre = 0.2, unit = "s", decimals = 3)]
    attack: Param<f64>,
    #[param(id = "decay", range = 0.005..=8.0, default = 0.4, centre = 0.5, unit = "s", decimals = 3)]
    decay: Param<f64>,
    #[param(id = "sustain", range = 0.0..=100.0, default = 70.0, unit = "%", decimals = 0)]
    sustain: Param<f64>,
    #[param(id = "release", range = 0.005..=8.0, default = 0.3, centre = 0.5, unit = "s", decimals = 3)]
    release: Param<f64>,
}

impl Envelope {
    pub(crate) fn settings(&self) -> AdsrSettings {
        AdsrSettings {
            attack: self.attack.get(),
            decay: self.decay.get(),
            sustain: self.sustain.get() / 100.0,
            release: self.release.get(),
        }
    }
}

#[derive(Params)]
pub struct Controls {
    #[param(id = "wave_1", name = "Wave 1", default = Wave::Saw)]
    pub(crate) wave_1: Param<Wave>,
    #[param(id = "wave_2", name = "Wave 2", default = Wave::Square)]
    pub(crate) wave_2: Param<Wave>,
    #[param(id = "interval", range = -24..=24, default = 0, unit = "st")]
    pub(crate) interval: Param<i32>,
    #[param(id = "detune", range = 0.0..=50.0, default = 8.0, unit = "ct", decimals = 1)]
    pub(crate) detune: Param<f64>,
    #[param(id = "balance", range = 0.0..=100.0, default = 40.0, unit = "%", decimals = 0)]
    pub(crate) balance: Param<f64>,
    #[param(id = "sub", range = 0.0..=100.0, default = 20.0, unit = "%", decimals = 0)]
    pub(crate) sub: Param<f64>,
    #[param(id = "noise", range = 0.0..=100.0, default = 0.0, unit = "%", decimals = 0)]
    pub(crate) noise: Param<f64>,
    #[param(id = "pitch", range = -12.0..=12.0, default = 0.0, unit = "st", decimals = 2, modulation = Modulation::EachNote)]
    pub(crate) pitch: Param<f64>,

    #[param(id = "filter", default = Filter::LowPass)]
    pub(crate) filter: Param<Filter>,
    #[param(id = "cutoff", range = 20.0..=20000.0, default = 1800.0, centre = 1000.0, unit = "Hz", decimals = 0, modulation = Modulation::EachNote)]
    pub(crate) cutoff: Param<f64>,
    #[param(id = "resonance", range = 0.0..=100.0, default = 20.0, unit = "%", decimals = 0)]
    pub(crate) resonance: Param<f64>,
    #[param(id = "tracking", name = "Key tracking", range = 0.0..=100.0, default = 30.0, unit = "%", decimals = 0)]
    pub(crate) tracking: Param<f64>,
    #[param(id = "filter_envelope", name = "Envelope", range = -6.0..=6.0, default = 2.0, unit = "oct", decimals = 1)]
    pub(crate) filter_envelope: Param<f64>,
    #[param(id = "touch", name = "Touch", range = 0.0..=6.0, default = 2.0, unit = "oct", decimals = 1)]
    pub(crate) touch: Param<f64>,

    #[nested(id_prefix = "amp.", group = "Volume envelope")]
    pub(crate) amp: Envelope,
    #[nested(id_prefix = "mod.", group = "Filter envelope")]
    pub(crate) modulation: Envelope,

    #[param(id = "vibrato_rate", name = "LFO 1 rate", range = 0.05..=20.0, default = 5.0, centre = 3.0, unit = "Hz", decimals = 2)]
    pub(crate) vibrato_rate: Param<f64>,
    #[param(id = "vibrato", name = "LFO 1 to pitch", range = 0.0..=100.0, default = 0.0, unit = "ct", decimals = 0)]
    pub(crate) vibrato: Param<f64>,
    #[param(id = "wah_rate", name = "LFO 2 rate", range = 0.05..=20.0, default = 0.4, centre = 3.0, unit = "Hz", decimals = 2)]
    pub(crate) wah_rate: Param<f64>,
    #[param(id = "wah", name = "LFO 2 to cutoff", range = 0.0..=4.0, default = 0.0, unit = "oct", decimals = 1)]
    pub(crate) wah: Param<f64>,

    #[param(id = "chorus", range = 0.0..=100.0, default = 30.0, unit = "%", decimals = 0)]
    pub(crate) chorus: Param<f64>,
    #[param(id = "echo", default = Echo::DottedEighth)]
    pub(crate) echo: Param<Echo>,
    #[param(id = "echo_repeats", name = "Repeats", range = 0.0..=90.0, default = 35.0, unit = "%", decimals = 0)]
    pub(crate) echo_repeats: Param<f64>,
    #[param(id = "echo_mix", name = "Echo mix", range = 0.0..=100.0, default = 15.0, unit = "%", decimals = 0)]
    pub(crate) echo_mix: Param<f64>,
    #[param(id = "volume", range = -48.0..=12.0, default = -6.0, unit = "dB", decimals = 1)]
    pub(crate) volume: Param<f64>,
    /// Starts with one channel for each note. Many controllers also ask for this themselves.
    #[param(id = "mpe", name = "MPE", default = false, restarts)]
    pub(crate) mpe: Param<bool>,
}
