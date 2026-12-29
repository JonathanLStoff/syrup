use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::{SeekFrom, Write};

use ogg::{PacketReader, PacketWriteEndInfo, PacketWriter};
use opusic_c::multistream::{Config, Decoder, Encoder};
use opusic_c::{Application, Bitrate, ErrorCode, SampleRate};
use syrup_audio_basics::{Channels, ChannelsMut};

use crate::movable::Movable;
use crate::output::check_channels;
use crate::{
    AudioFormatReader, AudioFormatWriter, AudioInfo, FormatError, Metadata, Source, Target,
    WriteOptions, xiph,
};

/// Opus files count time in this rate, whatever rate the encoder was given.
const RATE: u32 = 48_000;
/// The codec always gets this many channels, and the ones that a file lacks are not coded.
const SLOTS: usize = 8;
const UNUSED: u8 = 255;
const MOST_PACKET_FRAMES: usize = 5760;
const MOST_PACKET_BYTES: usize = 1276 * SLOTS;
const PACKETS_PER_SECOND: u32 = 50;
/// How much audio the decoder needs before its output is right after a jump.
const SETTLE_FRAMES: u64 = 3840;

/// How the channels of a file divide into streams: all streams, stereo streams, and a slot for
/// each channel.
const STREAMS: [(u8, u8, &[u8]); SLOTS] = [
    (1, 0, &[0]),
    (1, 1, &[0, 1]),
    (2, 1, &[0, 2, 1]),
    (2, 2, &[0, 1, 2, 3]),
    (3, 2, &[0, 4, 1, 2, 3]),
    (4, 2, &[0, 4, 1, 2, 3, 5]),
    (4, 3, &[0, 4, 1, 2, 3, 5, 6]),
    (5, 3, &[0, 6, 1, 2, 3, 4, 5, 7]),
];

fn damaged(error: impl std::fmt::Display) -> FormatError {
    FormatError::Damaged(error.to_string())
}

fn refused(error: ErrorCode) -> FormatError {
    FormatError::Unsupported(format!("the Opus encoder failed: {}", error.message()))
}

fn config(streams: u8, coupled: u8, slots: &[u8]) -> Option<Config<SLOTS>> {
    let mut mapping = [UNUSED; SLOTS];
    mapping.get_mut(..slots.len())?.copy_from_slice(slots);
    let most = u16::from(streams) + u16::from(coupled);
    let is_valid = |slot: &u8| *slot == UNUSED || u16::from(*slot) < most;
    if !slots.iter().all(is_valid) {
        return None;
    }
    Config::try_new(streams, coupled, mapping)
}

/// The first packet of an Opus file.
struct Head {
    channels: usize,
    lead: u16,
    gain: i16,
    config: Config<SLOTS>,
}

impl Head {
    fn parse(data: &[u8]) -> Result<Self, FormatError> {
        let short = || damaged("its Opus header is not complete");
        let fixed = data.get(..19).ok_or_else(short)?;
        if !fixed.starts_with(b"OpusHead") || fixed[8] >> 4 != 0 {
            return Err(damaged("its Opus header is not valid"));
        }
        let channels = usize::from(fixed[9]);
        if channels == 0 || channels > SLOTS {
            return Err(FormatError::Unsupported(format!(
                "SYRUP reads Opus files with up to {SLOTS} channels, but this one has {channels}"
            )));
        }
        let config = if fixed[18] == 0 {
            let layout = STREAMS[..2].get(channels - 1);
            layout.and_then(|(streams, coupled, slots)| config(*streams, *coupled, slots))
        } else {
            let slots = data.get(21..21 + channels).ok_or_else(short)?;
            config(data[19], data[20], slots)
        };
        Ok(Self {
            channels,
            lead: u16::from_le_bytes([fixed[10], fixed[11]]),
            gain: i16::from_le_bytes([fixed[16], fixed[17]]),
            config: config.ok_or_else(|| damaged("its Opus header is not valid"))?,
        })
    }
}

/// A page that starts with a whole packet.
struct Page {
    byte: u64,
    /// The time at its start, with the lead counted.
    start: u64,
}

/// Lists the pages after the headers and finds the time at the end.
fn pages(source: &mut dyn Source, serial: u32) -> std::io::Result<(Vec<Page>, u64)> {
    const NO_TIME: u64 = u64::MAX;
    let mut pages = Vec::new();
    let (mut byte, mut time) = (0, 0);
    let mut headers = 2;
    let length = source.seek(SeekFrom::End(0))?;
    while byte + 27 <= length {
        source.seek(SeekFrom::Start(byte))?;
        let mut head = [0; 27];
        source.read_exact(&mut head)?;
        if !head.starts_with(b"OggS") {
            break;
        }
        let mut sizes = [0; 255];
        let sizes = &mut sizes[..usize::from(head[26])];
        source.read_exact(sizes)?;
        let is_ours = head[14..18] == serial.to_le_bytes();
        if is_ours && headers == 0 {
            if head[5] & 1 == 0 {
                pages.push(Page { byte, start: time });
            }
            let mut end = [0; 8];
            end.copy_from_slice(&head[6..14]);
            let end = u64::from_le_bytes(end);
            if end != NO_TIME && end > time {
                time = end;
            }
        } else if is_ours {
            headers -= sizes
                .iter()
                .filter(|size| **size < 255)
                .count()
                .min(headers);
        }
        let body: u64 = sizes.iter().map(|size| u64::from(*size)).sum();
        byte += 27 + sizes.len() as u64 + body;
    }
    Ok((pages, time))
}

pub(crate) struct Reader {
    packets: PacketReader<Box<dyn Source>>,
    serial: u32,
    decoder: Movable<Decoder>,
    info: AudioInfo,
    order: &'static [usize],
    pages: Vec<Page>,
    lead: u64,
    end: u64,
    /// The time after the last decoded packet.
    time: u64,
    /// The time of the next frame that the caller gets.
    wanted: u64,
    /// The last decoded packet, with [`SLOTS`] samples for each frame.
    samples: Vec<f32>,
    ready: std::ops::Range<usize>,
}

impl Reader {
    pub(crate) fn new(
        mut source: Box<dyn Source>,
        metadata: Metadata,
    ) -> Result<Self, FormatError> {
        source.rewind()?;
        let mut packets = PacketReader::new(source);
        let first = packets.read_packet_expected().map_err(damaged)?;
        let head = Head::parse(&first.data)?;
        let serial = first.stream_serial();
        let mut source = packets.into_inner();
        let (pages, end) = pages(&mut *source, serial)?;
        let mut decoder = Decoder::new(head.config, SampleRate::Hz48000)
            .map_err(|error| damaged(error.message()))?;
        decoder
            .set_gain(i32::from(head.gain))
            .map_err(|error| damaged(error.message()))?;
        let (channels, order) =
            xiph::layout(head.channels).ok_or_else(|| damaged("its channel count is not valid"))?;
        let lead = u64::from(head.lead);
        let mut reader = Self {
            packets: PacketReader::new(source),
            serial,
            decoder: Movable::decoder(decoder),
            info: AudioInfo {
                sample_rate: RATE,
                channels,
                frames: Some(end.saturating_sub(lead)),
                metadata,
            },
            order,
            pages,
            lead,
            end,
            time: 0,
            wanted: 0,
            samples: vec![0.0; MOST_PACKET_FRAMES * SLOTS],
            ready: 0..0,
        };
        reader.seek(0)?;
        Ok(reader)
    }

    /// Decodes until there is audio at the wanted time. Returns false at the end.
    fn decode(&mut self) -> Result<bool, FormatError> {
        while self.ready.is_empty() {
            if self.time >= self.end {
                return Ok(false);
            }
            let Some(packet) = self.packets.read_packet().map_err(damaged)? else {
                return Ok(false);
            };
            if packet.stream_serial() != self.serial {
                continue;
            }
            let frames = self
                .decoder
                .decode_float_to_slice(&packet.data, &mut self.samples, false)
                .map_err(|error| damaged(error.message()))?;
            let start = self.time;
            self.time += frames as u64;
            let stop = self.time.min(self.end);
            let first = self.wanted.clamp(start, stop.max(start));
            self.ready = (first - start) as usize..(stop.max(start) - start) as usize;
        }
        Ok(true)
    }
}

impl AudioFormatReader for Reader {
    fn info(&self) -> &AudioInfo {
        &self.info
    }

    fn read(&mut self, target: &mut dyn ChannelsMut<f32>) -> Result<usize, FormatError> {
        let mut done = 0;
        while done < target.frames() && self.decode()? {
            let frames = self.ready.len().min(target.frames() - done);
            for index in 0..target.channel_count() {
                let channel = &mut target.channel_mut(index)[done..done + frames];
                let Some(slot) = self.order.iter().position(|place| *place == index) else {
                    channel.fill(0.0);
                    continue;
                };
                let first = self.ready.start * SLOTS + slot;
                for (to, from) in channel
                    .iter_mut()
                    .zip(self.samples[first..].iter().step_by(SLOTS))
                {
                    *to = *from;
                }
            }
            self.ready.start += frames;
            self.wanted += frames as u64;
            done += frames;
        }
        for index in 0..target.channel_count() {
            target.channel_mut(index)[done..].fill(0.0);
        }
        Ok(done)
    }

    fn seek(&mut self, frame: u64) -> Result<(), FormatError> {
        self.wanted = frame.saturating_add(self.lead).min(self.end.max(self.lead));
        self.ready = 0..0;
        let from = self.wanted.saturating_sub(SETTLE_FRAMES);
        let after = self.pages.partition_point(|page| page.start <= from);
        let Some(page) = self.pages.get(after.saturating_sub(1)) else {
            self.time = self.end;
            return Ok(());
        };
        self.time = page.start;
        self.packets.seek_bytes(SeekFrom::Start(page.byte))?;
        self.decoder
            .reset()
            .map_err(|error| damaged(error.message()))
    }
}

pub(crate) struct Writer {
    packets: PacketWriter<'static, Box<dyn Target>>,
    serial: u32,
    encoder: Movable<Encoder>,
    order: &'static [usize],
    /// How many file frames one input frame lasts.
    scale: u64,
    packet_frames: usize,
    lead: u64,
    /// Input that does not fill a packet yet, with [`SLOTS`] samples for each frame.
    waiting: Vec<f32>,
    received: u64,
    encoded: u64,
    packet: Vec<u8>,
}

impl Writer {
    pub(crate) fn new(
        target: Box<dyn Target>,
        options: &WriteOptions,
    ) -> Result<Self, FormatError> {
        let rate = match options.sample_rate {
            8_000 => SampleRate::Hz8000,
            12_000 => SampleRate::Hz12000,
            16_000 => SampleRate::Hz16000,
            24_000 => SampleRate::Hz24000,
            48_000 => SampleRate::Hz48000,
            other => {
                return Err(FormatError::Unsupported(format!(
                    "Opus cannot store audio at {other} Hz. Resample it to {RATE} Hz first"
                )));
            }
        };
        let order = xiph::order(options.channels)?;
        let channels = order.len();
        let (streams, coupled, slots) = STREAMS[channels - 1];
        let config = config(streams, coupled, slots).ok_or(FormatError::Unknown)?;
        let mut encoder = Encoder::new(config, rate, Application::Audio).map_err(refused)?;
        let bits_per_channel = 16_000.0 + 112_000.0 * options.quality.clamp(0.0, 1.0);
        let bits = (bits_per_channel * channels as f32) as u32;
        encoder.set_bitrate(Bitrate::Value(bits)).map_err(refused)?;
        let scale = u64::from(RATE / options.sample_rate);
        let lead = u64::from(encoder.get_look_ahead().map_err(refused)?) * scale;

        let mut head = b"OpusHead\x01".to_vec();
        head.push(channels as u8);
        head.extend_from_slice(&(lead as u16).to_le_bytes());
        head.extend_from_slice(&options.sample_rate.to_le_bytes());
        head.extend_from_slice(&[0, 0]);
        if channels <= 2 {
            head.push(0);
        } else {
            head.extend_from_slice(&[1, streams, coupled]);
            head.extend_from_slice(slots);
        }
        let mut tags = b"OpusTags".to_vec();
        tags.extend_from_slice(&5_u32.to_le_bytes());
        tags.extend_from_slice(b"SYRUP");
        tags.extend_from_slice(&0_u32.to_le_bytes());

        let serial = RandomState::new().build_hasher().finish() as u32;
        let mut packets = PacketWriter::new(target);
        for header in [head, tags] {
            packets.write_packet(header, serial, PacketWriteEndInfo::EndPage, 0)?;
        }
        Ok(Self {
            packets,
            serial,
            encoder: Movable::encoder(encoder),
            order,
            scale,
            packet_frames: (options.sample_rate / PACKETS_PER_SECOND) as usize,
            lead,
            waiting: Vec::new(),
            received: 0,
            encoded: 0,
            packet: vec![0; MOST_PACKET_BYTES],
        })
    }

    fn encode(&mut self, is_last: bool) -> Result<(), FormatError> {
        let samples = self.packet_frames * SLOTS;
        let bytes = self
            .encoder
            .encode_float_to_slice(&self.waiting[..samples], &mut self.packet)
            .map_err(refused)?;
        self.waiting.drain(..samples);
        self.encoded += self.packet_frames as u64;
        let packets = self.encoded / self.packet_frames as u64;
        let (end, time) = if is_last {
            let time = self.lead + self.received * self.scale;
            (PacketWriteEndInfo::EndStream, time)
        } else if packets.is_multiple_of(u64::from(PACKETS_PER_SECOND)) {
            (PacketWriteEndInfo::EndPage, self.encoded * self.scale)
        } else {
            (PacketWriteEndInfo::NormalPacket, self.encoded * self.scale)
        };
        let packet = self.packet[..bytes].to_vec();
        self.packets.write_packet(packet, self.serial, end, time)?;
        Ok(())
    }
}

impl AudioFormatWriter for Writer {
    fn write(&mut self, audio: &dyn Channels<f32>) -> Result<(), FormatError> {
        check_channels(audio, self.order.len())?;
        for frame in 0..audio.frames() {
            let mut slots = [0.0; SLOTS];
            for (slot, index) in slots.iter_mut().zip(self.order) {
                *slot = audio.channel(*index)[frame];
            }
            self.waiting.extend_from_slice(&slots);
            if self.waiting.len() == self.packet_frames * SLOTS {
                self.encode(false)?;
            }
        }
        self.received += audio.frames() as u64;
        Ok(())
    }

    fn save_so_far(&mut self) -> Result<(), FormatError> {
        Err(FormatError::Unsupported(
            "an Ogg file is only complete after it is finished".to_owned(),
        ))
    }

    fn finish(mut self: Box<Self>) -> Result<(), FormatError> {
        let needed = self.received + self.lead.div_ceil(self.scale);
        while self.encoded < needed {
            let is_last = self.encoded + self.packet_frames as u64 >= needed;
            self.waiting.resize(self.packet_frames * SLOTS, 0.0);
            self.encode(is_last)?;
        }
        Ok(self.packets.inner_mut().flush()?)
    }
}
