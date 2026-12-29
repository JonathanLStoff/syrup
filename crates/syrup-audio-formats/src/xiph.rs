use syrup_audio_basics::ChannelSet;

/// The speakers that Ogg files fix for a channel count, and where each file channel goes.
pub(crate) fn layout(channels: usize) -> Option<(ChannelSet, &'static [usize])> {
    Some(match channels {
        1 => (ChannelSet::Mono, &[0]),
        2 => (ChannelSet::Stereo, &[0, 1]),
        3 => (ChannelSet::LCR, &[0, 2, 1]),
        4 => (ChannelSet::QUAD, &[0, 1, 2, 3]),
        5 => (ChannelSet::SURROUND_5_0, &[0, 2, 1, 3, 4]),
        6 => (ChannelSet::SURROUND_5_1, &[0, 2, 1, 4, 5, 3]),
        7 => (ChannelSet::SURROUND_6_1, &[0, 2, 1, 4, 5, 6, 3]),
        8 => (ChannelSet::SURROUND_7_1, &[0, 2, 1, 6, 7, 4, 5, 3]),
        _ => return None,
    })
}

/// Where each file channel comes from, if an Ogg file can hold `channels`.
#[cfg(any(feature = "vorbis", feature = "opus"))]
pub(crate) fn order(channels: ChannelSet) -> Result<&'static [usize], crate::FormatError> {
    layout(channels.channels())
        .filter(|(set, _)| *set == channels || matches!(channels, ChannelSet::Discrete(_)))
        .map(|(_, order)| order)
        .ok_or_else(|| {
            crate::FormatError::Unsupported(format!("an Ogg file cannot hold {channels} audio"))
        })
}
