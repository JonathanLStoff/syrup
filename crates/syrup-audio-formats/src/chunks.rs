use std::io::{Read, Seek, SeekFrom};

use syrup_audio_basics::{ChannelSet, Speaker, SpeakerSet};

use crate::SampleLoop;

const MOST_CHUNKS: usize = 4096;
const MOST_LOOPS: usize = 1024;
const MOST_BYTES: u64 = 1 << 16;

/// Facts from a WAV or AIFF file that its decoder does not pass on.
#[derive(Debug, Default)]
pub(crate) struct Extras {
    pub(crate) channels: Option<ChannelSet>,
    pub(crate) root_note: Option<u8>,
    pub(crate) loops: Vec<SampleLoop>,
}

fn u32_at(bytes: &[u8], position: usize, is_big: bool) -> Option<u32> {
    let bytes: [u8; 4] = bytes.get(position..position + 4)?.try_into().ok()?;
    Some(if is_big {
        u32::from_be_bytes(bytes)
    } else {
        u32::from_le_bytes(bytes)
    })
}

fn u16_at(bytes: &[u8], position: usize, is_big: bool) -> Option<u16> {
    let bytes: [u8; 2] = bytes.get(position..position + 2)?.try_into().ok()?;
    Some(if is_big {
        u16::from_be_bytes(bytes)
    } else {
        u16::from_le_bytes(bytes)
    })
}

/// Calls `visit` with the name and the first bytes of each wanted chunk.
fn walk(
    source: &mut (impl Read + Seek),
    is_big: bool,
    wanted: &[&[u8; 4]],
    mut visit: impl FnMut(&[u8; 4], &[u8]),
) -> std::io::Result<()> {
    let length = source.seek(SeekFrom::End(0))?;
    let mut position = 12;
    for _ in 0..MOST_CHUNKS {
        if position + 8 > length {
            break;
        }
        source.seek(SeekFrom::Start(position))?;
        let mut header = [0; 8];
        source.read_exact(&mut header)?;
        let name = [header[0], header[1], header[2], header[3]];
        let size = u64::from(u32_at(&header, 4, is_big).unwrap_or(0));
        if wanted.contains(&&name) {
            let mut bytes = Vec::new();
            let most = size.min(MOST_BYTES);
            source.by_ref().take(most).read_to_end(&mut bytes)?;
            visit(&name, &bytes);
        }
        position += 8 + size + size % 2;
    }
    Ok(())
}

fn wave_channels(format: &[u8]) -> Option<ChannelSet> {
    const EXTENSIBLE: u16 = 0xFFFE;
    let channels = u16_at(format, 2, false)?;
    if u16_at(format, 0, false)? != EXTENSIBLE {
        return None;
    }
    const REAR: u64 = Speaker::LeftSurround.bit() | Speaker::RightSurround.bit();
    const SIDE: u64 = Speaker::LeftSide.bit() | Speaker::RightSide.bit();
    let mut mask = u64::from(u32_at(format, 20, false)?);
    if mask & SIDE == SIDE && mask & (REAR | Speaker::CentreSurround.bit()) == 0 {
        mask = mask & !SIDE | REAR;
    }
    let set = SpeakerSet::from_mask(mask);
    (set.iter().count() == usize::from(channels)).then(|| ChannelSet::from(set))
}

pub(crate) fn wave(source: &mut (impl Read + Seek)) -> std::io::Result<Extras> {
    let mut extras = Extras::default();
    walk(source, false, &[b"fmt ", b"smpl"], |name, bytes| {
        if name == b"fmt " {
            extras.channels = wave_channels(bytes);
            return;
        }
        extras.root_note = u32_at(bytes, 12, false)
            .and_then(|note| u8::try_from(note).ok())
            .filter(|note| *note < 128);
        let count = u32_at(bytes, 28, false).unwrap_or(0) as usize;
        let loops = (0..count.min(MOST_LOOPS)).map_while(|index| {
            let start = u32_at(bytes, 36 + index * 24 + 8, false)?;
            let last = u32_at(bytes, 36 + index * 24 + 12, false)?;
            Some(SampleLoop {
                start: u64::from(start),
                end: u64::from(last) + 1,
            })
        });
        extras.loops = loops.filter(|part| part.start < part.end).collect();
    })?;
    Ok(extras)
}

pub(crate) fn aiff(source: &mut (impl Read + Seek)) -> std::io::Result<Extras> {
    let mut extras = Extras::default();
    let mut markers: Vec<(u16, u32)> = Vec::new();
    let mut ends = None;
    walk(source, true, &[b"MARK", b"INST"], |name, bytes| {
        if name == b"MARK" {
            let mut position = 2;
            while let (Some(id), Some(frame), Some(length)) = (
                u16_at(bytes, position, true),
                u32_at(bytes, position + 2, true),
                bytes.get(position + 6),
            ) {
                markers.push((id, frame));
                let text = usize::from(*length) + 1;
                position += 6 + text + text % 2;
            }
            return;
        }
        extras.root_note = bytes.first().copied().filter(|note| *note < 128);
        let is_on = u16_at(bytes, 8, true).is_some_and(|mode| mode != 0);
        ends = u16_at(bytes, 10, true)
            .zip(u16_at(bytes, 12, true))
            .filter(|_| is_on);
    })?;
    let place = |id| markers.iter().find(|marker| marker.0 == id);
    if let Some((start, end)) = ends.and_then(|(start, end)| place(start).zip(place(end)))
        && start.1 < end.1
    {
        extras.loops.push(SampleLoop {
            start: u64::from(start.1),
            end: u64::from(end.1),
        });
    }
    Ok(extras)
}

/// Whether the packets of a CAF file have a believable size. Decoders reserve memory for a whole
/// packet before they read it.
pub(crate) fn has_sane_caf_packets(source: &mut (impl Read + Seek)) -> std::io::Result<bool> {
    const MOST_FRAMES: u32 = 1 << 16;
    let mut start = [0; 52];
    source.seek(SeekFrom::Start(0))?;
    source.read_exact(&mut start)?;
    let frames = u32_at(&start, 40, true).unwrap_or(u32::MAX);
    let is_pcm = &start[28..32] == b"lpcm";
    Ok(&start[8..12] == b"desc" && frames <= if is_pcm { 1 } else { MOST_FRAMES })
}
