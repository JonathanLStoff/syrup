use std::fmt;

/// A loudspeaker position, listed in channel order.
///
/// Layouts with four surround speakers have side and rear pairs. The rear pair is
/// [`Speaker::LeftSurround`] and [`Speaker::RightSurround`], as in VST3 and CLAP.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
#[non_exhaustive]
pub enum Speaker {
    Left,
    Right,
    Centre,
    /// Low-frequency effects.
    Lfe,
    LeftSurround,
    RightSurround,
    LeftCentre,
    RightCentre,
    CentreSurround,
    LeftSide,
    RightSide,
    TopCentre,
    TopFrontLeft,
    TopFrontCentre,
    TopFrontRight,
    TopRearLeft,
    TopRearCentre,
    TopRearRight,
    Lfe2,
    TopSideLeft = 24,
    TopSideRight,
    LeftWide = 59,
    RightWide,
}

impl Speaker {
    pub const ALL: [Self; 23] = [
        Self::Left,
        Self::Right,
        Self::Centre,
        Self::Lfe,
        Self::LeftSurround,
        Self::RightSurround,
        Self::LeftCentre,
        Self::RightCentre,
        Self::CentreSurround,
        Self::LeftSide,
        Self::RightSide,
        Self::TopCentre,
        Self::TopFrontLeft,
        Self::TopFrontCentre,
        Self::TopFrontRight,
        Self::TopRearLeft,
        Self::TopRearCentre,
        Self::TopRearRight,
        Self::Lfe2,
        Self::TopSideLeft,
        Self::TopSideRight,
        Self::LeftWide,
        Self::RightWide,
    ];

    /// The speaker's bit in [`SpeakerSet::mask`].
    pub const fn bit(self) -> u64 {
        1 << self as u8
    }
}

/// Speakers without repetition, always in the order of [`Speaker`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpeakerSet(u64);

impl SpeakerSet {
    pub const fn new(speakers: &[Speaker]) -> Self {
        let mut mask = 0;
        let mut index = 0;
        while index < speakers.len() {
            mask |= speakers[index].bit();
            index += 1;
        }
        Self(mask)
    }

    /// The speakers for these bits, ignoring bits that mean nothing.
    pub fn from_mask(mask: u64) -> Self {
        let all = Speaker::ALL
            .iter()
            .fold(0, |all, speaker| all | speaker.bit());
        Self(mask & all)
    }

    /// One bit for each speaker, with the bit numbers that VST3 uses.
    pub const fn mask(self) -> u64 {
        self.0
    }

    pub fn iter(self) -> impl Iterator<Item = Speaker> {
        Speaker::ALL
            .into_iter()
            .filter(move |speaker| self.0 & speaker.bit() != 0)
    }
}

/// The meaning of each channel in a bus.
///
/// Channels have the same order in every host. For speakers it is the order of [`Speaker`], so
/// 5.1 is left, right, centre, LFE, left surround, right surround.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChannelSet {
    #[default]
    Disabled,
    Mono,
    Stereo,
    /// Any other speakers. [`ChannelSet::of`] and the constants make these.
    Speakers(SpeakerSet),
    /// Ambisonics of an order from 0 to 7, in ACN channel order with SN3D levels.
    Ambisonic(u8),
    /// Channels without a speaker position.
    Discrete(u16),
}

macro_rules! layouts {
    ($($(#[$note:meta])* $name:ident: $($speaker:ident)+;)+) => {
        impl ChannelSet {
            $($(#[$note])* pub const $name: Self = Self::of(&[$(Speaker::$speaker),+]);)+
        }
    };
}

layouts! {
    LCR: Left Right Centre;
    LRS: Left Right CentreSurround;
    LCRS: Left Right Centre CentreSurround;
    QUAD: Left Right LeftSurround RightSurround;
    /// The five speakers of a pentagon, the same as 5.0.
    PENTAGONAL: Left Right Centre LeftSurround RightSurround;
    /// The six speakers of a hexagon, the same as 6.0 Cine.
    HEXAGONAL: Left Right Centre LeftSurround RightSurround CentreSurround;
    OCTAGONAL: Left Right Centre LeftSurround RightSurround CentreSurround LeftWide RightWide;
    SURROUND_5_0: Left Right Centre LeftSurround RightSurround;
    SURROUND_5_1: Left Right Centre Lfe LeftSurround RightSurround;
    SURROUND_6_0: Left Right Centre LeftSurround RightSurround CentreSurround;
    SURROUND_6_1: Left Right Centre Lfe LeftSurround RightSurround CentreSurround;
    SURROUND_6_0_MUSIC: Left Right LeftSurround RightSurround LeftSide RightSide;
    SURROUND_6_1_MUSIC: Left Right Lfe LeftSurround RightSurround LeftSide RightSide;
    /// 7.0 with side and rear speakers, also called DTS.
    SURROUND_7_0: Left Right Centre LeftSurround RightSurround LeftSide RightSide;
    /// 7.1 with side and rear speakers, also called DTS.
    SURROUND_7_1: Left Right Centre Lfe LeftSurround RightSurround LeftSide RightSide;
    SURROUND_7_0_SDDS: Left Right Centre LeftSurround RightSurround LeftCentre RightCentre;
    SURROUND_7_1_SDDS: Left Right Centre Lfe LeftSurround RightSurround LeftCentre RightCentre;
    ATMOS_5_0_2: Left Right Centre LeftSurround RightSurround TopSideLeft TopSideRight;
    ATMOS_5_1_2: Left Right Centre Lfe LeftSurround RightSurround TopSideLeft TopSideRight;
    ATMOS_5_0_4: Left Right Centre LeftSurround RightSurround
        TopFrontLeft TopFrontRight TopRearLeft TopRearRight;
    ATMOS_5_1_4: Left Right Centre Lfe LeftSurround RightSurround
        TopFrontLeft TopFrontRight TopRearLeft TopRearRight;
    ATMOS_7_0_2: Left Right Centre LeftSurround RightSurround LeftSide RightSide
        TopSideLeft TopSideRight;
    ATMOS_7_1_2: Left Right Centre Lfe LeftSurround RightSurround LeftSide RightSide
        TopSideLeft TopSideRight;
    ATMOS_7_0_4: Left Right Centre LeftSurround RightSurround LeftSide RightSide
        TopFrontLeft TopFrontRight TopRearLeft TopRearRight;
    ATMOS_7_1_4: Left Right Centre Lfe LeftSurround RightSurround LeftSide RightSide
        TopFrontLeft TopFrontRight TopRearLeft TopRearRight;
    ATMOS_7_0_6: Left Right Centre LeftSurround RightSurround LeftSide RightSide
        TopFrontLeft TopFrontRight TopRearLeft TopRearRight TopSideLeft TopSideRight;
    ATMOS_7_1_6: Left Right Centre Lfe LeftSurround RightSurround LeftSide RightSide
        TopFrontLeft TopFrontRight TopRearLeft TopRearRight TopSideLeft TopSideRight;
    ATMOS_9_0_4: Left Right Centre LeftSurround RightSurround LeftSide RightSide
        TopFrontLeft TopFrontRight TopRearLeft TopRearRight LeftWide RightWide;
    ATMOS_9_1_4: Left Right Centre Lfe LeftSurround RightSurround LeftSide RightSide
        TopFrontLeft TopFrontRight TopRearLeft TopRearRight LeftWide RightWide;
    ATMOS_9_0_6: Left Right Centre LeftSurround RightSurround LeftSide RightSide
        TopFrontLeft TopFrontRight TopRearLeft TopRearRight TopSideLeft TopSideRight
        LeftWide RightWide;
    ATMOS_9_1_6: Left Right Centre Lfe LeftSurround RightSurround LeftSide RightSide
        TopFrontLeft TopFrontRight TopRearLeft TopRearRight TopSideLeft TopSideRight
        LeftWide RightWide;
}

impl ChannelSet {
    /// The layout with these speakers, in any order.
    pub const fn of(speakers: &[Speaker]) -> Self {
        Self::from_set(SpeakerSet::new(speakers))
    }

    const fn from_set(set: SpeakerSet) -> Self {
        const MONO: u64 = Speaker::Centre.bit();
        const STEREO: u64 = Speaker::Left.bit() | Speaker::Right.bit();
        match set {
            SpeakerSet(0) => Self::Disabled,
            SpeakerSet(MONO) => Self::Mono,
            SpeakerSet(STEREO) => Self::Stereo,
            set => Self::Speakers(set),
        }
    }

    /// The usual layout for a channel count: mono, stereo, or discrete channels.
    pub fn from_count(channels: u16) -> Self {
        match channels {
            0 => Self::Disabled,
            1 => Self::Mono,
            2 => Self::Stereo,
            count => Self::Discrete(count),
        }
    }

    pub fn channels(self) -> usize {
        match self {
            Self::Disabled => 0,
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Speakers(set) => set.mask().count_ones() as usize,
            Self::Ambisonic(order) => (usize::from(order) + 1).pow(2),
            Self::Discrete(count) => usize::from(count),
        }
    }

    /// The speakers of the channels, or `None` when channels are not speakers.
    pub const fn speakers(self) -> Option<SpeakerSet> {
        match self {
            Self::Mono => Some(SpeakerSet::new(&[Speaker::Centre])),
            Self::Stereo => Some(SpeakerSet::new(&[Speaker::Left, Speaker::Right])),
            Self::Speakers(set) => Some(set),
            Self::Disabled | Self::Ambisonic(_) | Self::Discrete(_) => None,
        }
    }
}

impl From<SpeakerSet> for ChannelSet {
    fn from(set: SpeakerSet) -> Self {
        Self::from_set(set)
    }
}

impl fmt::Display for ChannelSet {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let set = match self {
            Self::Disabled => return formatter.write_str("None"),
            Self::Mono => return formatter.write_str("Mono"),
            Self::Stereo => return formatter.write_str("Stereo"),
            Self::Ambisonic(order) => return write!(formatter, "Ambisonics order {order}"),
            Self::Discrete(count) => return write!(formatter, "{count} channels"),
            Self::Speakers(set) => set,
        };
        let is_low = |speaker: &Speaker| matches!(speaker, Speaker::Lfe | Speaker::Lfe2);
        let is_high = |speaker: &Speaker| {
            !is_low(speaker) && (Speaker::TopCentre..Speaker::LeftWide).contains(speaker)
        };
        let low = set.iter().filter(is_low).count();
        let high = set.iter().filter(is_high).count();
        write!(formatter, "{}.{low}", self.channels() - low - high)?;
        if high > 0 {
            write!(formatter, ".{high}")?;
        }
        Ok(())
    }
}
