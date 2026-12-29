use syrup::processors::ParamChoice;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Key {
    C,
    #[name = "C#"]
    CSharp,
    D,
    #[name = "D#"]
    DSharp,
    E,
    F,
    #[name = "F#"]
    FSharp,
    G,
    #[name = "G#"]
    GSharp,
    A,
    #[name = "A#"]
    ASharp,
    B,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Scale {
    Chromatic,
    Major,
    Minor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    MajorPentatonic,
    MinorPentatonic,
    Blues,
    WholeTone,
    Diminished,
}

const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

impl Scale {
    /// The notes of one octave, in semitones above the key.
    fn notes(self) -> &'static [i32] {
        match self {
            Self::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            Self::Major => &MAJOR,
            Self::Minor => &[0, 2, 3, 5, 7, 8, 10],
            Self::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Self::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11],
            Self::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Self::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            Self::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            Self::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            Self::Locrian => &[0, 1, 3, 5, 6, 8, 10],
            Self::MajorPentatonic => &[0, 2, 4, 7, 9],
            Self::MinorPentatonic => &[0, 3, 5, 7, 10],
            Self::Blues => &[0, 3, 5, 6, 7, 10],
            Self::WholeTone => &[0, 2, 4, 6, 8, 10],
            Self::Diminished => &[0, 2, 3, 5, 6, 8, 9, 11],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ParamChoice)]
pub enum Interval {
    Off,
    TwoOctavesDown,
    OctaveDown,
    SixthDown,
    FifthDown,
    FourthDown,
    ThirdDown,
    SecondDown,
    Unison,
    SecondUp,
    ThirdUp,
    FourthUp,
    FifthUp,
    SixthUp,
    SeventhUp,
    OctaveUp,
    TenthUp,
    TwelfthUp,
    TwoOctavesUp,
}

impl Interval {
    /// In steps of a scale with seven notes.
    fn steps(self) -> i32 {
        match self {
            Self::Off | Self::Unison => 0,
            Self::TwoOctavesDown => -14,
            Self::OctaveDown => -7,
            Self::SixthDown => -5,
            Self::FifthDown => -4,
            Self::FourthDown => -3,
            Self::ThirdDown => -2,
            Self::SecondDown => -1,
            Self::SecondUp => 1,
            Self::ThirdUp => 2,
            Self::FourthUp => 3,
            Self::FifthUp => 4,
            Self::SixthUp => 5,
            Self::SeventhUp => 6,
            Self::OctaveUp => 7,
            Self::TenthUp => 9,
            Self::TwelfthUp => 11,
            Self::TwoOctavesUp => 14,
        }
    }
}

/// The note `step` steps above the key in a scale with seven notes, in semitones.
fn climb(notes: &[i32], step: i32) -> i32 {
    let size = notes.len() as i32;
    notes[step.rem_euclid(size) as usize] + step.div_euclid(size) * 12
}

/// The notes that may sound.
#[derive(Clone, Copy)]
pub(crate) struct Tuning {
    pub key: Key,
    pub scale: Scale,
}

impl Tuning {
    fn degree(self, note: i32) -> Option<usize> {
        let above = (note - self.key as i32).rem_euclid(12);
        self.scale.notes().iter().position(|other| *other == above)
    }

    /// The closest note of the scale. The lower one wins when two are as close.
    pub(crate) fn nearest(self, pitch: f64) -> i32 {
        let middle = pitch.round() as i32;
        let away = |note: &i32| (f64::from(*note) - pitch).abs();
        (middle - 6..=middle + 6)
            .filter(|note| self.degree(*note).is_some())
            .min_by(|left, right| away(left).total_cmp(&away(right)))
            .unwrap_or(middle)
    }

    /// Like [`Tuning::nearest`], but stays on `last` until the pitch is clearly past the middle.
    pub(crate) fn follow(self, pitch: f64, last: Option<i32>) -> i32 {
        const STICKINESS: f64 = 0.4;
        let next = self.nearest(pitch);
        let away = |note: i32| (f64::from(note) - pitch).abs();
        match last {
            Some(last) if self.degree(last).is_some() && away(last) < away(next) + STICKINESS => {
                last
            }
            _ => next,
        }
    }

    /// How many semitones a harmony is above `note`, which must be in the scale.
    ///
    /// Scales with seven notes count their own steps. The others take the interval of the major
    /// scale and move it to their closest note.
    pub(crate) fn harmony(self, note: i32, interval: Interval) -> i32 {
        let steps = interval.steps();
        let notes = self.scale.notes();
        match self.degree(note) {
            Some(degree) if notes.len() == MAJOR.len() => {
                climb(notes, degree as i32 + steps) - notes[degree]
            }
            _ => {
                let plain = climb(&MAJOR, steps.abs()) * steps.signum();
                self.nearest(f64::from(note + plain)) - note
            }
        }
    }
}
