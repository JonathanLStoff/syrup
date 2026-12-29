use syrup::dsp::Waveform;
use syrup::dsp::math::decibels_to_gain;
use syrup::processors::{Param, ParamChoice, ParamSpec, ParamStore, Params};

use crate::harmony::{Interval, Key, Scale};

/// The most bands that a mode has.
pub(crate) const BANDS: usize = 24;
pub(crate) const HARMONIES: usize = 4;
/// Anything at this volume or below is silent, in dB.
const QUIETEST: f64 = -48.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Mode {
    /// 24 bands that move gently.
    Smooth,
    /// 16 bands, like the machines of the seventies.
    Vintage,
    /// 10 narrow bands that react at once.
    Hard,
}

/// How many bands there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Count {
    /// As many as the mode has.
    #[name = "Mode"]
    Own,
    #[name = "4"]
    Four,
    #[name = "6"]
    Six,
    #[name = "8"]
    Eight,
    #[name = "12"]
    Twelve,
    #[name = "16"]
    Sixteen,
    #[name = "20"]
    Twenty,
    #[name = "24"]
    TwentyFour,
}

impl Count {
    pub(crate) fn number(self) -> Option<usize> {
        match self {
            Self::Own => None,
            Self::Four => Some(4),
            Self::Six => Some(6),
            Self::Eight => Some(8),
            Self::Twelve => Some(12),
            Self::Sixteen => Some(16),
            Self::Twenty => Some(20),
            Self::TwentyFour => Some(24),
        }
    }
}

/// The sound that talks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Source {
    Synth,
    Sidechain,
    /// The voice itself, for shifted and frozen voices.
    Voice,
}

/// Who picks the notes of the synth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Play {
    /// The keys while any is held, and the voice otherwise.
    Auto,
    Keys,
    Voice,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Wave {
    Saw,
    Square,
    Triangle,
    Sine,
    Noise,
}

impl Wave {
    /// `None` for noise.
    pub(crate) fn shape(self) -> Option<Waveform> {
        match self {
            Self::Saw => Some(Waveform::Saw),
            Self::Square => Some(Waveform::Square),
            Self::Triangle => Some(Waveform::Triangle),
            Self::Sine => Some(Waveform::Sine),
            Self::Noise => None,
        }
    }
}

/// Parameters that repeat, such as those of each band.
pub trait Row: Params {
    fn prefix(index: usize) -> String;
    fn group(index: usize) -> String;
    fn adjust(_index: usize, _spec: &mut ParamSpec) {}
}

pub struct Rows<T, const N: usize>([T; N]);

impl<T, const N: usize> Rows<T, N> {
    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        self.0.iter()
    }
}

impl<T: Row, const N: usize> Params for Rows<T, N> {
    fn specs_with(prefix: &str) -> Vec<ParamSpec> {
        let row = |index| {
            let specs = T::specs_with(&format!("{prefix}{}", T::prefix(index)));
            specs.into_iter().map(move |mut spec| {
                T::adjust(index, &mut spec);
                spec.group(&T::group(index))
            })
        };
        (0..N).flat_map(row).collect()
    }

    fn attach_with(store: &ParamStore, prefix: &str) -> Self {
        Self(std::array::from_fn(|index| {
            T::attach_with(store, &format!("{prefix}{}", T::prefix(index)))
        }))
    }
}

/// The gains of the left and the right channel. The quieter side loses, the other stays.
fn sides(gain: f64, pan: f64) -> [f64; 2] {
    let pan = pan.clamp(-1.0, 1.0);
    [-pan, pan].map(|side| gain * (1.0 + side).min(1.0))
}

fn audible(decibels: f64) -> f64 {
    if decibels <= QUIETEST {
        0.0
    } else {
        decibels_to_gain(decibels)
    }
}

#[derive(Params)]
pub struct Band {
    #[param(id = "volume", range = -48.0..=12.0, default = 0.0, unit = "dB", decimals = 1)]
    volume: Param<f64>,
    #[param(id = "pan", range = -100.0..=100.0, default = 0.0, unit = "%", decimals = 0)]
    pan: Param<f64>,
    /// The band of the voice that this band of the synth follows.
    #[param(id = "from", range = 1..=24, default = 1)]
    from: Param<i32>,
}

impl Row for Band {
    fn prefix(index: usize) -> String {
        format!("b{}.", index + 1)
    }

    fn group(index: usize) -> String {
        format!("Band {}", index + 1)
    }

    fn adjust(index: usize, spec: &mut ParamSpec) {
        if spec.id.ends_with("from") {
            spec.default = (index + 1) as f64;
        }
    }
}

/// What one band of the synth does.
#[derive(Clone, Copy)]
pub(crate) struct Route {
    pub gains: [f64; 2],
    pub from: usize,
}

#[derive(Params)]
pub struct Harmony {
    /// Counts in steps of the scale, so a third is major or minor as the scale needs.
    #[param(id = "interval", default = Interval::Off)]
    interval: Param<Interval>,
    #[param(id = "level", range = -48.0..=6.0, default = 0.0, unit = "dB", decimals = 1)]
    level: Param<f64>,
    #[param(id = "pan", range = -100.0..=100.0, default = 0.0, unit = "%", decimals = 0)]
    pan: Param<f64>,
}

impl Row for Harmony {
    fn prefix(index: usize) -> String {
        format!("h{}.", index + 1)
    }

    fn group(index: usize) -> String {
        format!("Harmony {}", index + 1)
    }
}

impl Harmony {
    pub(crate) fn part(&self) -> Option<(Interval, [f64; 2])> {
        let interval = self.interval.get();
        let gains = sides(audible(self.level.get()), self.pan.get() / 100.0);
        (interval != Interval::Off).then_some((interval, gains))
    }
}

#[derive(Params)]
pub struct Controls {
    /// How loud the voice goes into the vocoder. The dry sound stays as it is.
    #[param(id = "gain", range = -24.0..=24.0, default = 0.0, unit = "dB", decimals = 1)]
    pub(crate) gain: Param<f64>,
    /// Shuts out a voice below this level. At the lowest value it is off.
    #[param(id = "gate", range = -72.0..=0.0, default = -72.0, unit = "dB", decimals = 0)]
    pub(crate) gate: Param<f64>,
    /// Lets the "s" and "t" of the voice through, which no synth can say.
    #[param(id = "sibilance", range = 0.0..=100.0, default = 30.0, unit = "%", decimals = 0)]
    pub(crate) sibilance: Param<f64>,

    #[param(id = "mode", default = Mode::Smooth)]
    pub(crate) mode: Param<Mode>,
    #[param(id = "count", name = "Bands", default = Count::Own)]
    pub(crate) count: Param<Count>,
    #[param(id = "low", range = 40.0..=500.0, default = 100.0, centre = 120.0, unit = "Hz", decimals = 0)]
    pub(crate) low: Param<f64>,
    #[param(id = "high", range = 2000.0..=16000.0, default = 10000.0, centre = 7000.0, unit = "Hz", decimals = 0)]
    pub(crate) high: Param<f64>,
    /// Moves the bands of the synth, so the same words come from a bigger or a smaller throat.
    #[param(id = "shift", range = -12.0..=12.0, default = 0.0, unit = "st", decimals = 1)]
    pub(crate) shift: Param<f64>,
    /// How long the bands take to get louder with the voice, compared with the mode's own time.
    #[param(id = "rise", range = 25.0..=3200.0, default = 100.0, centre = 200.0, unit = "%", decimals = 0)]
    pub(crate) rise: Param<f64>,
    /// How long they take to get quieter.
    #[param(id = "fall", range = 25.0..=3200.0, default = 100.0, centre = 200.0, unit = "%", decimals = 0)]
    pub(crate) fall: Param<f64>,
    /// How much the voice moves the bands. At 0 the synth passes whole, and above 100 the words
    /// stand out more.
    #[param(id = "depth", range = 0.0..=200.0, default = 100.0, unit = "%", decimals = 0)]
    pub(crate) depth: Param<f64>,
    /// Makes all bands of the synth equally loud, for dull sounds.
    #[param(id = "enhance", range = 0.0..=100.0, default = 0.0, unit = "%", decimals = 0)]
    pub(crate) enhance: Param<f64>,
    /// Moves every other band to the other side.
    #[param(id = "spread", range = 0.0..=100.0, default = 0.0, unit = "%", decimals = 0)]
    pub(crate) spread: Param<f64>,
    /// Holds the vowel that sounds now.
    #[param(id = "freeze", default = false)]
    pub(crate) freeze: Param<bool>,
    #[param(id = "level", range = -36.0..=12.0, default = 0.0, unit = "dB", decimals = 1)]
    pub(crate) level: Param<f64>,
    #[param(id = "mix", range = 0.0..=100.0, default = 100.0, unit = "%", decimals = 0)]
    pub(crate) mix: Param<f64>,

    #[param(id = "key", group = "Harmony", default = Key::C)]
    pub(crate) key: Param<Key>,
    #[param(id = "scale", group = "Harmony", default = Scale::Chromatic)]
    pub(crate) scale: Param<Scale>,
    /// How far each note moves to the nearest one of the scale.
    #[param(id = "tune", group = "Harmony", range = 0.0..=100.0, default = 100.0, unit = "%", decimals = 0)]
    pub(crate) tune: Param<f64>,
    #[param(id = "glide", group = "Harmony", range = 0.0..=1000.0, default = 0.0, centre = 120.0, unit = "ms", decimals = 0)]
    pub(crate) glide: Param<f64>,
    /// The note that is played or sung, beside its harmonies.
    #[param(id = "lead", group = "Harmony", range = -48.0..=6.0, default = 0.0, unit = "dB", decimals = 1)]
    pub(crate) lead: Param<f64>,
    #[nested]
    pub(crate) harmonies: Rows<Harmony, HARMONIES>,

    #[param(id = "source", group = "Synth", default = Source::Synth)]
    pub(crate) source: Param<Source>,
    #[param(id = "play", name = "Notes from", group = "Synth", default = Play::Auto)]
    pub(crate) play: Param<Play>,
    #[param(id = "wave", group = "Synth", default = Wave::Saw)]
    pub(crate) wave: Param<Wave>,
    /// How much of its cycle the square wave is up.
    #[param(id = "width", group = "Synth", range = 5.0..=95.0, default = 50.0, unit = "%", decimals = 0)]
    pub(crate) width: Param<f64>,
    #[param(id = "octave", group = "Synth", range = -2..=2, default = 0)]
    pub(crate) octave: Param<i32>,
    #[param(id = "detune", group = "Synth", range = 0.0..=50.0, default = 8.0, unit = "ct", decimals = 1)]
    pub(crate) detune: Param<f64>,
    /// A square wave an octave below the lead.
    #[param(id = "sub", group = "Synth", range = 0.0..=100.0, default = 0.0, unit = "%", decimals = 0)]
    pub(crate) sub: Param<f64>,
    /// Carries the sounds that have no pitch, such as "s" and "t".
    #[param(id = "breath", group = "Synth", range = 0.0..=100.0, default = 35.0, unit = "%", decimals = 0)]
    pub(crate) breath: Param<f64>,
    #[param(id = "vibrato", group = "Synth", range = 0.0..=100.0, default = 0.0, unit = "ct", decimals = 0)]
    pub(crate) vibrato: Param<f64>,
    #[param(id = "vibrato_rate", group = "Synth", range = 0.1..=12.0, default = 5.5, unit = "Hz", decimals = 1)]
    pub(crate) vibrato_rate: Param<f64>,
    #[param(id = "drive", group = "Synth", range = 0.0..=100.0, default = 0.0, unit = "%", decimals = 0)]
    pub(crate) drive: Param<f64>,
    /// Three moving copies of the synth, like a string machine.
    #[param(id = "ensemble", group = "Synth", range = 0.0..=100.0, default = 0.0, unit = "%", decimals = 0)]
    pub(crate) ensemble: Param<f64>,
    #[param(id = "attack", group = "Synth", range = 1.0..=2000.0, default = 5.0, centre = 100.0, unit = "ms", decimals = 0)]
    pub(crate) attack: Param<f64>,
    #[param(id = "release", group = "Synth", range = 5.0..=4000.0, default = 200.0, centre = 300.0, unit = "ms", decimals = 0)]
    pub(crate) release: Param<f64>,

    #[nested]
    pub(crate) bands: Rows<Band, BANDS>,

    #[param(id = "bypass", default = false, bypass)]
    pub(crate) bypass: Param<bool>,
}

impl Controls {
    pub(crate) fn lead_gain(&self) -> f64 {
        audible(self.lead.get())
    }

    pub(crate) fn routes(&self) -> impl Iterator<Item = Route> {
        let spread = self.spread.get() / 100.0;
        self.bands.iter().enumerate().map(move |(index, band)| {
            let side = if index % 2 == 0 { -spread } else { spread };
            Route {
                gains: sides(audible(band.volume.get()), band.pan.get() / 100.0 + side),
                from: (band.from.get().max(1) - 1) as usize,
            }
        })
    }
}
