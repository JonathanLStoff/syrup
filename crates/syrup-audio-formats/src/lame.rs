use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use syrup_audio_basics::Channels;

use crate::output::{check_channels, whole};
use crate::{
    AudioFormat, AudioFormatReader, AudioFormatWriter, FormatError, Source, StandardFormat, Target,
    WriteOptions,
};

const STEP_FRAMES: usize = 4096;
const BITS: u16 = 24;
const SAMPLE_RATES: [u32; 9] = [8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000];

/// Writes MP3 files with the LAME program, which the user installs. SYRUP does not contain it.
///
/// Add it with [`AudioFormatManager::add`](crate::AudioFormatManager::add).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LameFormat(PathBuf);

impl LameFormat {
    /// `program` is the full path of LAME.
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self(program.into())
    }

    /// Looks for LAME in the folders of `PATH`. Anyone who can write to one of these folders
    /// decides what runs, so ask the user first.
    pub fn search() -> Option<Self> {
        let name = format!("lame{}", std::env::consts::EXE_SUFFIX);
        std::env::split_paths(&std::env::var_os("PATH")?)
            .filter(|folder| folder.is_absolute())
            .map(|folder| folder.join(&name))
            .find(|program| program.is_file())
            .map(Self)
    }

    pub fn program(&self) -> &Path {
        &self.0
    }
}

impl AudioFormat for LameFormat {
    fn name(&self) -> &str {
        StandardFormat::Mp3.name()
    }

    fn extensions(&self) -> &[&str] {
        StandardFormat::Mp3.extensions()
    }

    fn matches(&self, start: &[u8]) -> bool {
        StandardFormat::Mp3.matches(start)
    }

    fn read(&self, source: Box<dyn Source>) -> Result<Box<dyn AudioFormatReader>, FormatError> {
        StandardFormat::Mp3.read(source)
    }

    fn write(
        &self,
        target: Box<dyn Target>,
        options: &WriteOptions,
    ) -> Result<Box<dyn AudioFormatWriter>, FormatError> {
        Ok(Box::new(Writer::new(&self.0, target, options)?))
    }
}

#[cfg(unix)]
fn create_private(folder: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(folder)
}

/// The temporary folder on Windows already belongs to one user.
#[cfg(not(unix))]
fn create_private(folder: &Path) -> io::Result<()> {
    fs::create_dir(folder)
}

/// A new folder that is deleted with everything in it.
struct Folder(PathBuf);

impl Folder {
    fn new() -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("syrup-lame-{}-{number}", std::process::id());
            let path = std::env::temp_dir().join(name);
            match create_private(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Program(Child);

impl Program {
    /// Closes the input and waits for the end.
    fn finish(&mut self) -> Result<(), FormatError> {
        drop(self.0.stdin.take());
        let mut message = String::new();
        if let Some(output) = self.0.stderr.take() {
            let _ = output.take(4096).read_to_string(&mut message);
        }
        let status = self.0.wait()?;
        if status.success() {
            return Ok(());
        }
        Err(FormatError::Unsupported(format!(
            "LAME failed ({status}): {}",
            message.trim()
        )))
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Writer {
    program: Program,
    folder: Folder,
    target: Box<dyn Target>,
    channels: usize,
    bytes: Vec<u8>,
}

impl Writer {
    fn new(
        program: &Path,
        target: Box<dyn Target>,
        options: &WriteOptions,
    ) -> Result<Self, FormatError> {
        let channels = options.channels.channels();
        if !(1..=2).contains(&channels) || !SAMPLE_RATES.contains(&options.sample_rate) {
            return Err(FormatError::Unsupported(format!(
                "MP3 cannot store {} at {} Hz",
                options.channels, options.sample_rate
            )));
        }
        // A bare name would run whatever `PATH` finds first.
        if !program.is_absolute() {
            return Err(FormatError::Unsupported(format!(
                "LAME needs a full path, not \"{}\"",
                program.display()
            )));
        }
        let folder = Folder::new()?;
        let quality = f64::from(options.quality.clamp(0.0, 1.0));
        let level = format!("{:.1}", (1.0 - quality) * 9.0);
        let rate = (f64::from(options.sample_rate) / 1000.0).to_string();
        let bits = BITS.to_string();
        let mode = if channels == 1 { "m" } else { "j" };
        let mut command = Command::new(program);
        command
            .args(["--quiet", "-r", "--signed", "--little-endian"])
            .args(["--bitwidth", &bits, "-s", &rate, "--resample", &rate])
            .args(["-m", mode, "-V", &level])
            .args([OsStr::new("-"), folder.0.join(OUTPUT).as_os_str()])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NO_WINDOW);
        let child = command.spawn().map_err(|error| {
            FormatError::Unsupported(format!(
                "LAME cannot run from \"{}\": {error}",
                program.display()
            ))
        })?;
        Ok(Self {
            program: Program(child),
            folder,
            target,
            channels,
            bytes: Vec::new(),
        })
    }
}

const OUTPUT: &str = "audio.mp3";
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

impl AudioFormatWriter for Writer {
    fn write(&mut self, audio: &dyn Channels<f32>) -> Result<(), FormatError> {
        check_channels(audio, self.channels)?;
        let sample_bytes = usize::from(BITS / 8);
        for start in (0..audio.frames()).step_by(STEP_FRAMES) {
            self.bytes.clear();
            for frame in start..audio.frames().min(start + STEP_FRAMES) {
                for index in 0..self.channels {
                    let sample = whole(audio.channel(index)[frame], BITS);
                    self.bytes
                        .extend_from_slice(&sample.to_le_bytes()[..sample_bytes]);
                }
            }
            let Some(input) = &mut self.program.0.stdin else {
                return Err(FormatError::Unsupported("LAME has stopped".to_owned()));
            };
            if let Err(error) = input.write_all(&self.bytes) {
                self.program.finish()?;
                return Err(error.into());
            }
        }
        Ok(())
    }

    fn save_so_far(&mut self) -> Result<(), FormatError> {
        Err(FormatError::Unsupported(
            "LAME completes this file only when it is finished".to_owned(),
        ))
    }

    fn finish(mut self: Box<Self>) -> Result<(), FormatError> {
        self.program.finish()?;
        let mut made = File::open(self.folder.0.join(OUTPUT))?;
        if io::copy(&mut made, &mut self.target)? == 0 {
            return Err(FormatError::Unsupported("LAME wrote nothing".to_owned()));
        }
        Ok(self.target.flush()?)
    }
}
