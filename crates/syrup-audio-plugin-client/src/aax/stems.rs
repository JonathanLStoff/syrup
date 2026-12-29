use syrup_audio_basics::{ChannelSet, Speaker};

/// The order of speakers in every AAX layout.
const FILM_ORDER: [Speaker; 19] = [
    Speaker::Left,
    Speaker::LeftCentre,
    Speaker::Centre,
    Speaker::RightCentre,
    Speaker::Right,
    Speaker::LeftWide,
    Speaker::RightWide,
    Speaker::LeftSide,
    Speaker::RightSide,
    Speaker::LeftSurround,
    Speaker::CentreSurround,
    Speaker::RightSurround,
    Speaker::Lfe,
    Speaker::TopFrontLeft,
    Speaker::TopFrontRight,
    Speaker::TopSideLeft,
    Speaker::TopSideRight,
    Speaker::TopRearLeft,
    Speaker::TopRearRight,
];

const LAYOUTS: [(ChannelSet, u32); 36] = [
    (ChannelSet::Mono, 0),
    (ChannelSet::Stereo, 1),
    (ChannelSet::LCR, 2),
    (ChannelSet::LCRS, 3),
    (ChannelSet::QUAD, 4),
    (ChannelSet::SURROUND_5_0, 5),
    (ChannelSet::SURROUND_5_1, 6),
    (ChannelSet::SURROUND_6_0, 7),
    (ChannelSet::SURROUND_6_1, 8),
    (ChannelSet::SURROUND_7_0_SDDS, 9),
    (ChannelSet::SURROUND_7_1_SDDS, 10),
    (ChannelSet::SURROUND_7_0, 11),
    (ChannelSet::SURROUND_7_1, 12),
    (ChannelSet::ATMOS_7_1_2, 13),
    (ChannelSet::Ambisonic(0), 0),
    (ChannelSet::Ambisonic(1), 14),
    (ChannelSet::Ambisonic(2), 18),
    (ChannelSet::Ambisonic(3), 19),
    (ChannelSet::ATMOS_7_0_2, 20),
    (ChannelSet::ATMOS_5_0_2, 21),
    (ChannelSet::ATMOS_5_1_2, 22),
    (ChannelSet::ATMOS_5_0_4, 23),
    (ChannelSet::ATMOS_5_1_4, 24),
    (ChannelSet::ATMOS_7_0_4, 25),
    (ChannelSet::ATMOS_7_1_4, 26),
    (ChannelSet::ATMOS_9_0_4, 27),
    (ChannelSet::ATMOS_9_1_4, 28),
    (ChannelSet::ATMOS_9_0_6, 29),
    (ChannelSet::ATMOS_9_1_6, 30),
    (ChannelSet::Ambisonic(4), 31),
    (ChannelSet::Ambisonic(5), 32),
    (ChannelSet::Ambisonic(6), 33),
    (ChannelSet::Ambisonic(7), 34),
    (ChannelSet::ATMOS_7_0_6, 35),
    (ChannelSet::ATMOS_7_1_6, 36),
    (ChannelSet::Disabled, 0),
];

/// The AAX stem format: its number in the upper half and its channel count in the lower half.
/// No channels give 0, and layouts that Pro Tools does not have give `None`.
pub(super) fn stem_format(channels: ChannelSet) -> Option<u32> {
    let (_, number) = LAYOUTS.iter().find(|(layout, _)| *layout == channels)?;
    Some((number << 16) | channels.channels() as u32)
}

/// For each SYRUP channel, the number of the same channel in AAX.
#[derive(Debug, Default)]
pub(super) struct Order(Vec<usize>);

impl Order {
    pub(super) fn new(channels: ChannelSet) -> Self {
        let Some(set) = channels.speakers() else {
            return Self((0..channels.channels()).collect());
        };
        let rank = |speaker: Speaker| FILM_ORDER.iter().position(|other| *other == speaker);
        let before = |speaker| {
            set.iter()
                .filter(|other| rank(*other) < rank(speaker))
                .count()
        };
        Self(set.iter().map(before).collect())
    }

    pub(super) fn channels(&self) -> usize {
        self.0.len()
    }

    pub(super) fn get(&self, channel: usize) -> usize {
        self.0.get(channel).copied().unwrap_or(channel)
    }
}
