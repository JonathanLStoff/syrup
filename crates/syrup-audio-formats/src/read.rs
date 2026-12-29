use std::io::BufReader;
use std::panic::{AssertUnwindSafe, catch_unwind};

use atome::import::{AudioStream, stream_reader};
use lofty::config::ParseOptions;
use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::Accessor;
use syrup_audio_basics::{ChannelSet, ChannelsMut};

use crate::chunks::{self, Extras};
use crate::{
    AudioFormatReader, AudioInfo, CoverArt, FormatError, MAX_CHANNELS, Metadata, Source,
    StandardFormat, xiph,
};

const STEP_FRAMES: usize = 4096;
/// Vorbis overlaps its blocks, so the audio right after a jump is not complete.
const SETTLE_FRAMES: u64 = 8192;
/// The decoder puts the centre surround speaker of 6.1 before the other two.
const SURROUND_6_1_SOURCES: [usize; 7] = [0, 1, 2, 3, 5, 6, 4];

pub(crate) struct Decoder {
    /// Gone after the decoder failed.
    stream: Option<Box<dyn AudioStream<f32>>>,
    info: AudioInfo,
    channels: usize,
    /// Where each channel comes from in the decoded audio, if not from the same place.
    order: Option<&'static [usize]>,
    samples: Vec<f32>,
    is_past_end: bool,
    settle: u64,
}

fn damaged(error: impl std::fmt::Display) -> FormatError {
    FormatError::Damaged(error.to_string())
}

/// Runs a parser that may panic on a damaged file.
fn guarded<T>(run: impl FnOnce() -> Result<T, FormatError>) -> Result<T, FormatError> {
    catch_unwind(AssertUnwindSafe(run))
        .unwrap_or_else(|_| Err(damaged("it does not follow its format")))
}

fn tags(source: &mut dyn Source) -> Option<Metadata> {
    let options = ParseOptions::new().read_properties(false);
    let probe = Probe::new(BufReader::new(source)).options(options);
    let file = probe.guess_file_type().ok()?.read().ok()?;
    let tag = file.primary_tag().or_else(|| file.first_tag())?;
    let text = |value: Option<std::borrow::Cow<'_, str>>| value.map(|text| text.into_owned());
    let cover_art = tag.pictures().first().map(|picture| CoverArt {
        media_type: picture.mime_type().map(|kind| kind.as_str().to_owned()),
        data: picture.data().to_vec(),
    });
    Some(Metadata {
        title: text(tag.title()),
        artist: text(tag.artist()),
        album: text(tag.album()),
        genre: text(tag.genre()),
        comment: text(tag.comment()),
        cover_art,
        ..Metadata::default()
    })
}

/// Reads the tags and returns to the start. Damaged tags count as none.
pub(crate) fn safe_tags(source: &mut dyn Source) -> Result<Metadata, FormatError> {
    source.rewind()?;
    let metadata = guarded(|| Ok(tags(source))).ok().flatten();
    source.rewind()?;
    Ok(metadata.unwrap_or_default())
}

#[cfg(feature = "opus")]
pub(crate) fn opus(mut source: Box<dyn Source>) -> Result<Box<dyn AudioFormatReader>, FormatError> {
    let metadata = guarded(|| Ok(tags(&mut *source))).ok().flatten();
    let reader = crate::opus::Reader::new(source, metadata.unwrap_or_default())?;
    Ok(Box::new(reader))
}

impl Decoder {
    pub(crate) fn open(
        format: StandardFormat,
        mut source: Box<dyn Source>,
    ) -> Result<Self, FormatError> {
        let extras = match format {
            StandardFormat::Wave => chunks::wave(&mut source).unwrap_or_default(),
            StandardFormat::Aiff => chunks::aiff(&mut source).unwrap_or_default(),
            _ => Extras::default(),
        };
        if format == StandardFormat::Caf && !chunks::has_sane_caf_packets(&mut source)? {
            return Err(damaged("its packets have an impossible size"));
        }
        let metadata = safe_tags(&mut *source)?;
        let stream =
            guarded(|| stream_reader::<f32>(Box::new(source), "the audio file").map_err(damaged))?;
        let (sample_rate, channels) = (stream.sample_rate(), usize::from(stream.channels()));
        if sample_rate == 0 || channels == 0 || channels > MAX_CHANNELS {
            return Err(FormatError::Damaged(format!(
                "it claims {channels} channels at {sample_rate} Hz"
            )));
        }
        let is_xiph = matches!(format, StandardFormat::Ogg | StandardFormat::Flac);
        let usual = xiph::layout(channels).filter(|_| is_xiph).map_or_else(
            || ChannelSet::from_count(channels as u16),
            |layout| layout.0,
        );
        let named = extras.channels.filter(|set| set.channels() == channels);
        Ok(Self {
            info: AudioInfo {
                sample_rate,
                channels: named.unwrap_or(usual),
                frames: stream.total_frames(),
                metadata: Metadata {
                    root_note: extras.root_note,
                    loops: extras.loops,
                    ..metadata
                },
            },
            stream: Some(stream),
            channels,
            order: (is_xiph && channels == 7).then_some(&SURROUND_6_1_SOURCES),
            samples: vec![0.0; STEP_FRAMES * channels],
            is_past_end: false,
            settle: if format == StandardFormat::Ogg {
                SETTLE_FRAMES
            } else {
                0
            },
        })
    }

    fn with_stream<T>(
        &mut self,
        run: impl FnOnce(&mut dyn AudioStream<f32>, &mut [f32]) -> Result<T, FormatError>,
    ) -> Result<T, FormatError> {
        let mut stream = self
            .stream
            .take()
            .ok_or_else(|| damaged("reading it failed before"))?;
        let samples = &mut self.samples;
        let (result, stream) = guarded(move || {
            let result = run(&mut *stream, samples);
            Ok((result, stream))
        })?;
        self.stream = Some(stream);
        result
    }

    fn decode(&mut self, start: usize, end: usize) -> Result<usize, FormatError> {
        self.with_stream(|stream, samples| stream.read(&mut samples[start..end]).map_err(damaged))
    }
}

impl AudioFormatReader for Decoder {
    fn info(&self) -> &AudioInfo {
        &self.info
    }

    fn read(&mut self, target: &mut dyn ChannelsMut<f32>) -> Result<usize, FormatError> {
        let mut done = 0;
        while done < target.frames() && !self.is_past_end {
            let wanted = (target.frames() - done).min(STEP_FRAMES) * self.channels;
            let mut found = self.decode(0, wanted)?;
            if found == 0 {
                break;
            }
            while found % self.channels != 0 {
                let end = found.next_multiple_of(self.channels);
                let more = self.decode(found, end)?;
                if more == 0 {
                    self.samples[found..end].fill(0.0);
                    found = end;
                }
                found += more;
            }
            let frames = found / self.channels;
            for index in 0..target.channel_count() {
                let channel = &mut target.channel_mut(index)[done..done + frames];
                if index >= self.channels {
                    channel.fill(0.0);
                    continue;
                }
                let source = self.order.map_or(index, |order| order[index]);
                let samples = self.samples[source..found].iter().step_by(self.channels);
                for (to, from) in channel.iter_mut().zip(samples) {
                    *to = *from;
                }
            }
            done += frames;
        }
        for index in 0..target.channel_count() {
            target.channel_mut(index)[done..].fill(0.0);
        }
        Ok(done)
    }

    fn seek(&mut self, frame: u64) -> Result<(), FormatError> {
        self.is_past_end = self.info.frames.is_some_and(|frames| frame >= frames);
        if self.is_past_end {
            return Ok(());
        }
        let start = frame.saturating_sub(self.settle);
        self.with_stream(|stream, _| stream.seek(start).map(drop).map_err(damaged))?;
        let mut skip = (frame - start) as usize * self.channels;
        while skip > 0 {
            match self.decode(0, skip.min(STEP_FRAMES * self.channels))? {
                0 => break,
                found => skip -= found,
            }
        }
        Ok(())
    }
}
