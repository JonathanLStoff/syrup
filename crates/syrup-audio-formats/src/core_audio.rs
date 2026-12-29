#![allow(unsafe_code)]

use std::ffi::c_void;
use std::io::{self, SeekFrom};
use std::mem::size_of;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::{NonNull, null_mut};

use objc2_audio_toolbox::{
    AudioConverterGetProperty, AudioConverterGetPropertyInfo, AudioConverterRef,
    AudioConverterSetProperty, AudioFileClose, AudioFileFlags, AudioFileID,
    AudioFileInitializeWithCallbacks, AudioFileOpenWithCallbacks, AudioFileTypeID,
    AudioFormatGetProperty, AudioFormatGetPropertyInfo, ExtAudioFileDispose,
    ExtAudioFileGetProperty, ExtAudioFileGetPropertyInfo, ExtAudioFileRead, ExtAudioFileRef,
    ExtAudioFileSeek, ExtAudioFileSetProperty, ExtAudioFileWrapAudioFileID, ExtAudioFileWrite,
    kAudioConverterApplicableEncodeBitRates, kAudioConverterEncodeBitRate, kAudioFileAAC_ADTSType,
    kAudioFileCAFType, kAudioFileM4AType, kAudioFormatProperty_ChannelLayoutForTag,
    kAudioFormatProperty_FormatInfo, kExtAudioFileProperty_AudioConverter,
    kExtAudioFileProperty_ClientChannelLayout, kExtAudioFileProperty_ClientDataFormat,
    kExtAudioFileProperty_ConverterConfig, kExtAudioFileProperty_FileChannelLayout,
    kExtAudioFileProperty_FileDataFormat, kExtAudioFileProperty_FileLengthFrames,
};
use objc2_core_audio_types::{
    AudioBuffer, AudioBufferList, AudioChannelBitmap, AudioChannelDescription, AudioChannelLayout,
    AudioChannelLayoutTag, AudioStreamBasicDescription, AudioValueRange,
    kAudioChannelLayoutTag_DiscreteInOrder, kAudioChannelLayoutTag_HOA_ACN_SN3D,
    kAudioChannelLayoutTag_MPEG_3_0_B, kAudioChannelLayoutTag_MPEG_4_0_B,
    kAudioChannelLayoutTag_MPEG_5_0_D, kAudioChannelLayoutTag_MPEG_5_1_D,
    kAudioChannelLayoutTag_Mono, kAudioChannelLayoutTag_Stereo,
    kAudioChannelLayoutTag_UseChannelBitmap, kAudioChannelLayoutTag_UseChannelDescriptions,
    kAudioFormatFlagIsFloat, kAudioFormatFlagIsPacked, kAudioFormatFlagIsSignedInteger,
    kAudioFormatLinearPCM, kAudioFormatMPEG4AAC,
};
use syrup_audio_basics::{ChannelSet, Channels, ChannelsMut, SpeakerSet};

use crate::output::check_channels;
use crate::{
    AudioFormat, AudioFormatReader, AudioFormatWriter, AudioInfo, FormatError, MAX_CHANNELS,
    SampleKind, Source, Target, WriteOptions, read,
};

const STEP_FRAMES: usize = 4096;
/// The system reads the start of a file again when it finishes a file.
const REMEMBERED: usize = 64;
/// The speakers that a channel bitmap can name.
const BITMAP: u64 = (1 << 18) - 1;
const DESCRIPTION_WORDS: usize = size_of::<AudioChannelDescription>() / 4;
const FAILED: i32 = -1;

/// Files that macOS and iOS read and write themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CoreAudioFormat {
    /// Reads AAC and Apple Lossless. Writes AAC with up to six channels at up to 48 kHz.
    Mpeg4,
    /// AAC without a container. Its start and end have some added silence.
    Aac,
    /// Reads anything in a Core Audio Format file. Writes uncompressed audio.
    Caf,
}

impl CoreAudioFormat {
    pub const ALL: [Self; 3] = [Self::Mpeg4, Self::Aac, Self::Caf];

    fn file_type(self) -> AudioFileTypeID {
        match self {
            Self::Mpeg4 => kAudioFileM4AType,
            Self::Aac => kAudioFileAAC_ADTSType,
            Self::Caf => kAudioFileCAFType,
        }
    }
}

impl AudioFormat for CoreAudioFormat {
    fn name(&self) -> &str {
        match self {
            Self::Mpeg4 => "MPEG-4",
            Self::Aac => "AAC",
            Self::Caf => "CAF",
        }
    }

    fn extensions(&self) -> &[&str] {
        match self {
            Self::Mpeg4 => &["m4a", "mp4", "m4b"],
            Self::Aac => &["aac", "adts"],
            Self::Caf => &["caf"],
        }
    }

    fn matches(&self, start: &[u8]) -> bool {
        match self {
            Self::Mpeg4 => start.get(4..8) == Some(b"ftyp"),
            Self::Aac => matches!(start, [0xFF, second, ..] if second & 0xF6 == 0xF0),
            Self::Caf => start.starts_with(b"caff"),
        }
    }

    fn read(&self, mut source: Box<dyn Source>) -> Result<Box<dyn AudioFormatReader>, FormatError> {
        let metadata = read::safe_tags(&mut *source)?;
        let file = File::open(source, self.file_type())?;
        Ok(Box::new(Reader::new(file, metadata)?))
    }

    fn write(
        &self,
        target: Box<dyn Target>,
        options: &WriteOptions,
    ) -> Result<Box<dyn AudioFormatWriter>, FormatError> {
        Ok(Box::new(Writer::new(*self, target, options)?))
    }
}

enum Medium {
    Source(Box<dyn Source>),
    Target {
        target: Box<dyn Target>,
        /// Where the file starts in the target, and where the next byte would go.
        start: u64,
        position: u64,
        /// The first bytes of the file, for reading them again.
        beginning: Vec<u8>,
    },
}

struct Access {
    medium: Medium,
    size: u64,
    error: Option<io::Error>,
}

impl Access {
    fn read(&mut self, position: u64, target: &mut [u8]) -> io::Result<usize> {
        match &mut self.medium {
            Medium::Source(source) => {
                source.seek(SeekFrom::Start(position))?;
                let mut done = 0;
                while done < target.len() {
                    match source.read(&mut target[done..]) {
                        Ok(0) => break,
                        Ok(count) => done += count,
                        Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                        Err(error) => return Err(error),
                    }
                }
                Ok(done)
            }
            Medium::Target { beginning, .. } => {
                let place = usize::try_from(position).unwrap_or(usize::MAX);
                let bytes = place
                    .checked_add(target.len())
                    .and_then(|end| beginning.get(place..end))
                    .ok_or_else(|| {
                        io::Error::other("the system asked for audio that was already written")
                    })?;
                target.copy_from_slice(bytes);
                Ok(target.len())
            }
        }
    }

    fn write(&mut self, place: u64, bytes: &[u8]) -> io::Result<()> {
        let Medium::Target {
            target,
            start,
            position,
            beginning,
        } = &mut self.medium
        else {
            return Err(io::ErrorKind::PermissionDenied.into());
        };
        if *position != place {
            target.seek(SeekFrom::Start(*start + place))?;
        }
        target.write_all(bytes)?;
        *position = place + bytes.len() as u64;
        self.size = self.size.max(*position);
        let place = usize::try_from(place).unwrap_or(usize::MAX);
        if place < REMEMBERED {
            let end = REMEMBERED.min(place + bytes.len());
            beginning.resize(beginning.len().max(end), 0);
            beginning[place..end].copy_from_slice(&bytes[..end - place]);
        }
        Ok(())
    }

    fn run<T>(&mut self, act: impl FnOnce(&mut Self) -> io::Result<T>) -> Option<T> {
        let result = catch_unwind(AssertUnwindSafe(|| act(self)))
            .unwrap_or_else(|_| Err(io::Error::other("the file access panicked")));
        result.map_err(|error| self.error = Some(error)).ok()
    }
}

unsafe extern "C-unwind" fn read_bytes(
    access: NonNull<c_void>,
    position: i64,
    count: u32,
    target: NonNull<c_void>,
    done: NonNull<u32>,
) -> i32 {
    // SAFETY: The system passes back the `Access` that `File` owns, and never two calls at once.
    let access = unsafe { access.cast::<Access>().as_mut() };
    // SAFETY: The system gives room for `count` bytes. They are set before they become a slice.
    let target = unsafe {
        target.cast::<u8>().write_bytes(0, count as usize);
        std::slice::from_raw_parts_mut(target.cast::<u8>().as_ptr(), count as usize)
    };
    let found = access.run(|access| match u64::try_from(position) {
        Ok(position) => access.read(position, target),
        Err(_) => Ok(0),
    });
    // SAFETY: The system gives a valid place for the count.
    unsafe { done.write(found.unwrap_or(0) as u32) };
    if found.is_some() { 0 } else { FAILED }
}

unsafe extern "C-unwind" fn write_bytes(
    access: NonNull<c_void>,
    position: i64,
    count: u32,
    bytes: NonNull<c_void>,
    done: NonNull<u32>,
) -> i32 {
    // SAFETY: The system passes back the `Access` that `File` owns, and never two calls at once.
    let access = unsafe { access.cast::<Access>().as_mut() };
    // SAFETY: The system gives `count` bytes to write.
    let bytes = unsafe { std::slice::from_raw_parts(bytes.cast::<u8>().as_ptr(), count as usize) };
    let is_written = access
        .run(|access| access.write(position.max(0) as u64, bytes))
        .is_some();
    // SAFETY: The system gives a valid place for the count.
    unsafe { done.write(if is_written { count } else { 0 }) };
    if is_written { 0 } else { FAILED }
}

unsafe extern "C-unwind" fn size(access: NonNull<c_void>) -> i64 {
    // SAFETY: The system passes back the `Access` that `File` owns, and never two calls at once.
    unsafe { access.cast::<Access>().as_ref() }.size as i64
}

unsafe extern "C-unwind" fn set_size(access: NonNull<c_void>, size: i64) -> i32 {
    // SAFETY: The system passes back the `Access` that `File` owns, and never two calls at once.
    let access = unsafe { access.cast::<Access>().as_mut() };
    if size as u64 == access.size {
        0
    } else {
        FAILED
    }
}

fn code(status: i32) -> String {
    let bytes = status.to_be_bytes();
    if bytes.iter().all(|byte| (b' '..=b'~').contains(byte)) {
        format!("'{}'", String::from_utf8_lossy(&bytes))
    } else {
        status.to_string()
    }
}

struct File {
    access: NonNull<Access>,
    id: AudioFileID,
    audio: ExtAudioFileRef,
}

// SAFETY: The system's file objects belong to no thread, and `File` needs `&mut` to use them.
unsafe impl Send for File {}

impl File {
    fn new(medium: Medium, size: u64) -> Self {
        let access = Box::new(Access {
            medium,
            size,
            error: None,
        });
        Self {
            access: NonNull::from(Box::leak(access)),
            id: null_mut(),
            audio: null_mut(),
        }
    }

    fn open(mut source: Box<dyn Source>, kind: AudioFileTypeID) -> Result<Self, FormatError> {
        let length = source.seek(SeekFrom::End(0))?;
        let mut file = Self::new(Medium::Source(source), length);
        // SAFETY: The callbacks fit the `Access`, which lives until the file is closed.
        let status = unsafe {
            AudioFileOpenWithCallbacks(
                file.access.cast(),
                Some(read_bytes),
                None,
                Some(size),
                None,
                kind,
                NonNull::from(&mut file.id),
            )
        };
        file.check(status)?;
        file.wrap(false)?;
        Ok(file)
    }

    fn create(
        mut target: Box<dyn Target>,
        kind: AudioFileTypeID,
        mut format: AudioStreamBasicDescription,
    ) -> Result<Self, FormatError> {
        let medium = Medium::Target {
            start: target.stream_position()?,
            target,
            position: 0,
            beginning: Vec::new(),
        };
        let mut file = Self::new(medium, 0);
        // SAFETY: The callbacks fit the `Access`, which lives until the file is closed.
        let status = unsafe {
            AudioFileInitializeWithCallbacks(
                file.access.cast(),
                Some(read_bytes),
                Some(write_bytes),
                Some(size),
                Some(set_size),
                kind,
                NonNull::from(&mut format),
                AudioFileFlags(0),
                NonNull::from(&mut file.id),
            )
        };
        file.check(status)?;
        file.wrap(true)?;
        Ok(file)
    }

    fn wrap(&mut self, is_for_writing: bool) -> Result<(), FormatError> {
        // SAFETY: The file is open, and it closes after the audio on top of it.
        let status = unsafe {
            ExtAudioFileWrapAudioFileID(self.id, is_for_writing, NonNull::from(&mut self.audio))
        };
        self.check(status)
    }

    fn take_error(&mut self) -> Option<io::Error> {
        // SAFETY: No callback runs now, so nothing else uses the `Access`.
        unsafe { self.access.as_mut() }.error.take()
    }

    fn check(&mut self, status: i32) -> Result<(), FormatError> {
        match (self.take_error(), status) {
            (Some(error), _) => Err(error.into()),
            (None, 0) => Ok(()),
            (None, status) => Err(FormatError::Damaged(format!(
                "the system reports {}",
                code(status)
            ))),
        }
    }

    /// Reads a property into `value`, which must allow any bytes.
    fn get<T: Copy>(&mut self, property: u32, mut value: T) -> Result<T, FormatError> {
        let mut bytes = size_of::<T>() as u32;
        // SAFETY: The system writes at most `bytes` into `value`.
        let status = unsafe {
            ExtAudioFileGetProperty(
                self.audio,
                property,
                NonNull::from(&mut bytes),
                NonNull::from(&mut value).cast(),
            )
        };
        self.check(status)?;
        Ok(value)
    }

    fn set<T: Copy>(&mut self, property: u32, value: &T) -> Result<(), FormatError> {
        // SAFETY: The system reads one `T`, which is the type of this property.
        let status = unsafe {
            ExtAudioFileSetProperty(
                self.audio,
                property,
                size_of::<T>() as u32,
                NonNull::from(value).cast(),
            )
        };
        self.check(status)
    }

    /// Selects interleaved `f32` samples on our side of the file.
    fn use_floats(&mut self, sample_rate: f64, channels: usize) -> Result<(), FormatError> {
        let format = plain(sample_rate, channels, SampleKind::Float32);
        self.set(kExtAudioFileProperty_ClientDataFormat, &format)
    }

    /// The speakers of the file's channels, when a bitmap can name them.
    fn speakers(&mut self) -> Option<AudioChannelBitmap> {
        let mut bytes = 0;
        // SAFETY: The size has a valid place, and the system allows no place for the other result.
        let status = unsafe {
            ExtAudioFileGetPropertyInfo(
                self.audio,
                kExtAudioFileProperty_FileChannelLayout,
                &raw mut bytes,
                null_mut(),
            )
        };
        self.check(status).ok()?;
        let mut words = layout_words(bytes);
        // SAFETY: There is room for `bytes`, and a layout consists of 32-bit parts.
        let status = unsafe {
            ExtAudioFileGetProperty(
                self.audio,
                kExtAudioFileProperty_FileChannelLayout,
                NonNull::from(&mut bytes),
                NonNull::from(&mut words[..]).cast(),
            )
        };
        self.check(status).ok()?;
        let named = [
            kAudioChannelLayoutTag_UseChannelBitmap,
            kAudioChannelLayoutTag_UseChannelDescriptions,
        ];
        if named.contains(&words[0]) {
            bitmap(&words)
        } else {
            bitmap(&described(words[0])?)
        }
    }

    fn close(&mut self) -> Result<(), FormatError> {
        let mut status = 0;
        let audio = std::mem::replace(&mut self.audio, null_mut());
        if !audio.is_null() {
            // SAFETY: The audio is open, and is forgotten now.
            status = unsafe { ExtAudioFileDispose(audio) };
        }
        let id = std::mem::replace(&mut self.id, null_mut());
        if !id.is_null() {
            // SAFETY: The file is open, and is forgotten now.
            let closed = unsafe { AudioFileClose(id) };
            status = if status == 0 { closed } else { status };
        }
        self.check(status)
    }
}

impl Drop for File {
    fn drop(&mut self) {
        let _ = self.close();
        // SAFETY: It came from a box, and the closed file calls back no more.
        drop(unsafe { Box::from_raw(self.access.as_ptr()) });
    }
}

fn plain(sample_rate: f64, channels: usize, kind: SampleKind) -> AudioStreamBasicDescription {
    let frame = channels as u32 * u32::from(kind.bits() / 8);
    let numbers = if kind == SampleKind::Float32 {
        kAudioFormatFlagIsFloat
    } else {
        kAudioFormatFlagIsSignedInteger
    };
    AudioStreamBasicDescription {
        mSampleRate: sample_rate,
        mFormatID: kAudioFormatLinearPCM,
        mFormatFlags: numbers | kAudioFormatFlagIsPacked,
        mBytesPerPacket: frame,
        mFramesPerPacket: 1,
        mBytesPerFrame: frame,
        mChannelsPerFrame: channels as u32,
        mBitsPerChannel: u32::from(kind.bits()),
        mReserved: 0,
    }
}

fn aac(sample_rate: f64, channels: usize) -> Option<AudioStreamBasicDescription> {
    let mut format = AudioStreamBasicDescription {
        mFormatID: kAudioFormatMPEG4AAC,
        mFormatFlags: 0,
        mBytesPerPacket: 0,
        mFramesPerPacket: 0,
        mBytesPerFrame: 0,
        mBitsPerChannel: 0,
        ..plain(sample_rate, channels, SampleKind::Int16)
    };
    let mut bytes = size_of::<AudioStreamBasicDescription>() as u32;
    // SAFETY: The system completes the one format that it gets.
    let status = unsafe {
        AudioFormatGetProperty(
            kAudioFormatProperty_FormatInfo,
            0,
            std::ptr::null(),
            &raw mut bytes,
            (&raw mut format).cast(),
        )
    };
    (status == 0).then_some(format)
}

fn layout(tag: AudioChannelLayoutTag, bitmap: AudioChannelBitmap) -> AudioChannelLayout {
    AudioChannelLayout {
        mChannelLayoutTag: tag,
        mChannelBitmap: bitmap,
        mNumberChannelDescriptions: 0,
        mChannelDescriptions: [AudioChannelDescription {
            mChannelLabel: 0,
            mChannelFlags: objc2_core_audio_types::AudioChannelFlags(0),
            mCoordinates: [0.0; 3],
        }],
    }
}

fn layout_of(channels: ChannelSet) -> AudioChannelLayout {
    let count = channels.channels() as u32;
    let none = AudioChannelBitmap(0);
    let speakers = channels.speakers().map(SpeakerSet::mask);
    match (channels, speakers) {
        (ChannelSet::Mono, _) => layout(kAudioChannelLayoutTag_Mono, none),
        (ChannelSet::Ambisonic(_), _) => layout(kAudioChannelLayoutTag_HOA_ACN_SN3D | count, none),
        (_, Some(mask)) if mask & !BITMAP == 0 => layout(
            kAudioChannelLayoutTag_UseChannelBitmap,
            AudioChannelBitmap(mask as u32),
        ),
        _ => layout(kAudioChannelLayoutTag_DiscreteInOrder | count, none),
    }
}

/// AAC stores the centre first and the LFE last, and names its layouts by number.
fn aac_layout(channels: ChannelSet) -> Option<AudioChannelLayoutTag> {
    Some(match channels {
        ChannelSet::Mono => kAudioChannelLayoutTag_Mono,
        ChannelSet::Stereo => kAudioChannelLayoutTag_Stereo,
        ChannelSet::LCR => kAudioChannelLayoutTag_MPEG_3_0_B,
        ChannelSet::LCRS => kAudioChannelLayoutTag_MPEG_4_0_B,
        ChannelSet::SURROUND_5_0 => kAudioChannelLayoutTag_MPEG_5_0_D,
        ChannelSet::SURROUND_5_1 => kAudioChannelLayoutTag_MPEG_5_1_D,
        _ => return None,
    })
}

fn layout_words(bytes: u32) -> Vec<u32> {
    vec![0; (bytes as usize).div_ceil(4).max(3)]
}

/// The speakers of a layout that the system wrote as 32-bit parts.
fn bitmap(layout: &[u32]) -> Option<AudioChannelBitmap> {
    let [tag, bitmap, count, descriptions @ ..] = layout else {
        return None;
    };
    if *tag == kAudioChannelLayoutTag_UseChannelBitmap {
        return Some(AudioChannelBitmap(*bitmap));
    }
    let mut mask = 0;
    let (descriptions, _) = descriptions.as_chunks::<DESCRIPTION_WORDS>();
    for [label, ..] in descriptions.iter().take(*count as usize) {
        // The first labels are the speakers of the bitmap in the same order, from 1.
        let speaker = label.checked_sub(1).filter(|speaker| *speaker < 18)?;
        if mask & (1 << speaker) != 0 {
            return None;
        }
        mask |= 1 << speaker;
    }
    Some(AudioChannelBitmap(mask))
}

/// Asks the system what each channel of a numbered layout is.
fn described(tag: AudioChannelLayoutTag) -> Option<Vec<u32>> {
    let mut bytes = 0;
    let size = size_of::<AudioChannelLayoutTag>() as u32;
    let property = kAudioFormatProperty_ChannelLayoutForTag;
    // SAFETY: The system reads one tag, and the size has a valid place.
    let status = unsafe {
        AudioFormatGetPropertyInfo(
            property,
            size,
            (&raw const tag).cast(),
            NonNull::from(&mut bytes),
        )
    };
    if status != 0 {
        return None;
    }
    let mut words = layout_words(bytes);
    // SAFETY: The system reads one tag, and there is room for `bytes`.
    let status = unsafe {
        AudioFormatGetProperty(
            property,
            size,
            (&raw const tag).cast(),
            &raw mut bytes,
            words.as_mut_ptr().cast(),
        )
    };
    (status == 0).then_some(words)
}

fn list(samples: &mut [f32], channels: usize) -> AudioBufferList {
    AudioBufferList {
        mNumberBuffers: 1,
        mBuffers: [AudioBuffer {
            mNumberChannels: channels as u32,
            mDataByteSize: size_of_val(samples) as u32,
            mData: samples.as_mut_ptr().cast(),
        }],
    }
}

struct Reader {
    file: File,
    info: AudioInfo,
    channels: usize,
    samples: Vec<f32>,
    is_past_end: bool,
}

impl Reader {
    fn new(mut file: File, metadata: crate::Metadata) -> Result<Self, FormatError> {
        let empty = plain(0.0, 0, SampleKind::Int16);
        let format = file.get(kExtAudioFileProperty_FileDataFormat, empty)?;
        let (rate, channels) = (format.mSampleRate, format.mChannelsPerFrame as usize);
        if !(1.0..=f64::from(u32::MAX)).contains(&rate) || channels == 0 || channels > MAX_CHANNELS
        {
            return Err(FormatError::Damaged(format!(
                "it claims {channels} channels at {rate} Hz"
            )));
        }
        file.use_floats(rate, channels)?;
        let named = file
            .speakers()
            .filter(|bitmap| channels > 2 && bitmap.0.count_ones() as usize == channels);
        let set = named.and_then(|bitmap| {
            let set = ChannelSet::from(SpeakerSet::from_mask(u64::from(bitmap.0)));
            let ours = layout(kAudioChannelLayoutTag_UseChannelBitmap, bitmap);
            let is_ordered = set.channels() == channels
                && file
                    .set(kExtAudioFileProperty_ClientChannelLayout, &ours)
                    .is_ok();
            is_ordered.then_some(set)
        });
        let frames = file.get(kExtAudioFileProperty_FileLengthFrames, 0_i64)?;
        Ok(Self {
            info: AudioInfo {
                sample_rate: rate.round() as u32,
                channels: set.unwrap_or_else(|| ChannelSet::from_count(channels as u16)),
                frames: u64::try_from(frames).ok(),
                metadata,
            },
            file,
            channels,
            samples: vec![0.0; STEP_FRAMES * channels],
            is_past_end: false,
        })
    }
}

impl AudioFormatReader for Reader {
    fn info(&self) -> &AudioInfo {
        &self.info
    }

    fn read(&mut self, target: &mut dyn ChannelsMut<f32>) -> Result<usize, FormatError> {
        let mut done = 0;
        while done < target.frames() && !self.is_past_end {
            let mut frames = (target.frames() - done).min(STEP_FRAMES) as u32;
            let mut buffers = list(&mut self.samples, self.channels);
            // SAFETY: The buffer has room for `STEP_FRAMES` frames.
            let status = unsafe {
                ExtAudioFileRead(
                    self.file.audio,
                    NonNull::from(&mut frames),
                    NonNull::from(&mut buffers),
                )
            };
            self.file.check(status)?;
            let frames = (frames as usize).min(target.frames() - done);
            if frames == 0 {
                break;
            }
            for index in 0..target.channel_count() {
                let channel = &mut target.channel_mut(index)[done..done + frames];
                if index >= self.channels {
                    channel.fill(0.0);
                    continue;
                }
                let samples = self.samples[index..].iter().step_by(self.channels);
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
        // SAFETY: The file is open.
        let status = unsafe { ExtAudioFileSeek(self.file.audio, frame as i64) };
        self.file.check(status)
    }
}

struct Writer {
    file: File,
    channels: usize,
    samples: Vec<f32>,
}

impl Writer {
    fn new(
        format: CoreAudioFormat,
        target: Box<dyn Target>,
        options: &WriteOptions,
    ) -> Result<Self, FormatError> {
        let channels = options.channels.channels();
        if channels == 0 || channels > MAX_CHANNELS || options.sample_rate == 0 {
            return Err(FormatError::Unsupported(
                "an audio file needs channels and a sample rate".to_owned(),
            ));
        }
        let rate = f64::from(options.sample_rate);
        let ours = layout_of(options.channels);
        let is_plain = format == CoreAudioFormat::Caf;
        let (kind, stored) = if is_plain {
            (plain(rate, channels, options.samples), ours)
        } else {
            let tag = aac_layout(options.channels).ok_or_else(|| {
                FormatError::Unsupported(format!(
                    "the system cannot store {} as AAC",
                    options.channels
                ))
            })?;
            let kind = aac(rate, channels)
                .filter(|_| rate <= 48000.0)
                .ok_or_else(|| {
                    FormatError::Unsupported(format!("the system cannot store {rate} Hz as AAC"))
                })?;
            (kind, layout(tag, AudioChannelBitmap(0)))
        };
        let mut file = File::create(target, format.file_type(), kind)?;
        file.set(kExtAudioFileProperty_FileChannelLayout, &stored)?;
        file.use_floats(rate, channels)
            .map_err(|_| FormatError::Unsupported(format!("the system cannot store {rate} Hz")))?;
        if !is_plain {
            file.set(kExtAudioFileProperty_ClientChannelLayout, &ours)?;
            set_quality(&mut file, options.quality)?;
        }
        Ok(Self {
            file,
            channels,
            samples: vec![0.0; STEP_FRAMES * channels],
        })
    }
}

/// Picks one of the encoder's bit rates.
fn set_quality(file: &mut File, quality: f32) -> Result<(), FormatError> {
    let converter: AudioConverterRef =
        file.get(kExtAudioFileProperty_AudioConverter, null_mut())?;
    let mut bytes = 0;
    // SAFETY: The size has a valid place, and the system allows no place for the other result.
    let status = unsafe {
        AudioConverterGetPropertyInfo(
            converter,
            kAudioConverterApplicableEncodeBitRates,
            &raw mut bytes,
            null_mut(),
        )
    };
    file.check(status)?;
    let empty = AudioValueRange {
        mMinimum: 0.0,
        mMaximum: 0.0,
    };
    let mut rates = vec![empty; bytes as usize / size_of::<AudioValueRange>()];
    if rates.is_empty() {
        return Ok(());
    }
    let mut bytes = size_of_val(&rates[..]) as u32;
    // SAFETY: There is room for `bytes`.
    let status = unsafe {
        AudioConverterGetProperty(
            converter,
            kAudioConverterApplicableEncodeBitRates,
            NonNull::from(&mut bytes),
            NonNull::from(&mut rates[..]).cast(),
        )
    };
    file.check(status)?;
    rates.truncate(bytes as usize / size_of::<AudioValueRange>());
    let place = f64::from(quality.clamp(0.0, 1.0)) * rates.len().saturating_sub(1) as f64;
    let Some(range) = rates.get(place.round() as usize) else {
        return Ok(());
    };
    let mut rate = range.mMaximum as u32;
    // SAFETY: This property is one `u32`.
    let status = unsafe {
        AudioConverterSetProperty(
            converter,
            kAudioConverterEncodeBitRate,
            size_of::<u32>() as u32,
            NonNull::from(&mut rate).cast(),
        )
    };
    file.check(status)?;
    file.set(
        kExtAudioFileProperty_ConverterConfig,
        &std::ptr::null::<c_void>(),
    )
}

impl AudioFormatWriter for Writer {
    fn write(&mut self, audio: &dyn Channels<f32>) -> Result<(), FormatError> {
        check_channels(audio, self.channels)?;
        for start in (0..audio.frames()).step_by(STEP_FRAMES) {
            let frames = (audio.frames() - start).min(STEP_FRAMES);
            for index in 0..self.channels {
                let channel = &audio.channel(index)[start..start + frames];
                let samples = self.samples[index..].iter_mut().step_by(self.channels);
                for (to, from) in samples.zip(channel) {
                    *to = *from;
                }
            }
            let mut buffers = list(&mut self.samples[..frames * self.channels], self.channels);
            // SAFETY: The buffer holds `frames` frames.
            let status = unsafe {
                ExtAudioFileWrite(self.file.audio, frames as u32, NonNull::from(&mut buffers))
            };
            self.file.check(status)?;
        }
        Ok(())
    }

    fn save_so_far(&mut self) -> Result<(), FormatError> {
        Err(FormatError::Unsupported(
            "the system completes this file only when it is finished".to_owned(),
        ))
    }

    fn finish(mut self: Box<Self>) -> Result<(), FormatError> {
        self.file.close()?;
        // SAFETY: The file is closed, so nothing else uses the `Access`.
        let access = unsafe { self.file.access.as_mut() };
        if let Medium::Target { target, .. } = &mut access.medium {
            target.flush()?;
        }
        Ok(())
    }
}
