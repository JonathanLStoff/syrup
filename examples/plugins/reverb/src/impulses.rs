use std::io::Cursor;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use syrup::audio_basics::{AudioBuffer, Channels};
use syrup::audio_formats::AudioFormatManager;
use syrup::core::json::{Value, json};
use syrup::dsp::{ImpulseLoader, ImpulseOptions};
use syrup::processors::PluginError;

use crate::Room;

mod rooms {
    include!(concat!(env!("OUT_DIR"), "/rooms.rs"));
}

/// Files under this size are saved inside the session, and larger ones as their path.
const KEPT_BYTES: usize = 5 << 20;
const MAX_SECONDS: f64 = 30.0;
const MAX_SAMPLES: u64 = 1 << 24;
const PEAKS: usize = 400;

struct Impulse {
    audio: AudioBuffer<f32>,
    sample_rate: f64,
}

impl Impulse {
    fn read(bytes: Vec<u8>, extension: &str) -> Result<Self, PluginError> {
        let formats = AudioFormatManager::new();
        let mut reader = formats.read(Cursor::new(bytes), extension)?;
        let sample_rate = f64::from(reader.info().sample_rate);
        let audio = reader.read_at_most(MAX_SAMPLES)?;
        let impulse = Self { audio, sample_rate };
        if impulse.audio.frames() == 0 {
            return Err("The file has no sound.".into());
        }
        if impulse.seconds() > MAX_SECONDS {
            return Err(format!("The file is longer than {MAX_SECONDS} seconds.").into());
        }
        Ok(impulse)
    }

    fn built_in(room: Room) -> Result<Self, PluginError> {
        let name = match room {
            Room::Room => "Room.wav",
            Room::Plate => "Plate.wav",
            Room::Hall | Room::File => "Hall.wav",
        };
        let file = rooms::FILES.iter().find(|(file, _)| *file == name);
        let (_, bytes) = file.ok_or("The plugin was built without its rooms.")?;
        Self::read(bytes.to_vec(), "wav")
    }

    fn seconds(&self) -> f64 {
        self.audio.frames() as f64 / self.sample_rate
    }

    fn load(&self, loader: &ImpulseLoader) -> Result<(), PluginError> {
        let options = ImpulseOptions::default();
        Ok(loader.load(self.audio.clone(), self.sample_rate, options)?)
    }

    /// The loudest sample of each part of the file, from 0 to 1.
    fn peaks(&self) -> Vec<f32> {
        let frames = self.audio.frames();
        let count = PEAKS.min(frames);
        let mut peaks: Vec<f32> = (0..count)
            .map(|part| {
                let range = part * frames / count..(part + 1) * frames / count;
                (0..self.audio.channel_count())
                    .flat_map(|channel| &self.audio.channel(channel)[range.clone()])
                    .fold(0.0, |peak: f32, sample| peak.max(sample.abs()))
            })
            .collect();
        let loudest = peaks.iter().copied().fold(f32::MIN_POSITIVE, f32::max);
        peaks.iter_mut().for_each(|peak| *peak /= loudest);
        peaks
    }
}

/// The user's own impulse response.
struct File {
    /// The full path, or only the name if the file was dropped on the window.
    path: String,
    /// Empty if the file is too large to save.
    bytes: Vec<u8>,
    impulse: Result<Impulse, String>,
}

impl File {
    fn open(path: &str) -> Self {
        match std::fs::read(path) {
            Ok(bytes) => Self::from_bytes(path, bytes),
            Err(error) => Self {
                path: path.to_owned(),
                bytes: Vec::new(),
                impulse: Err(error.to_string()),
            },
        }
    }

    fn from_bytes(path: &str, bytes: Vec<u8>) -> Self {
        let kept = if bytes.len() < KEPT_BYTES {
            bytes.clone()
        } else {
            Vec::new()
        };
        let extension = Path::new(path).extension().unwrap_or_default();
        let impulse = Impulse::read(bytes, &extension.to_string_lossy());
        Self {
            path: path.to_owned(),
            bytes: kept,
            impulse: impulse.map_err(|error| error.to_string()),
        }
    }

    fn restore(path: &str, bytes: Vec<u8>) -> Self {
        if bytes.is_empty() {
            Self::open(path)
        } else {
            Self::from_bytes(path, bytes)
        }
    }
}

#[derive(Default)]
struct State {
    file: Option<File>,
    active: Option<(Room, ImpulseLoader)>,
}

/// The impulse responses of one plugin. The audio thread only reads the two atomics.
#[derive(Default)]
pub(crate) struct Impulses {
    state: Mutex<State>,
    is_ready: AtomicBool,
    seconds: AtomicU32,
}

impl Impulses {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the convolution has something to play. Without a file it stays silent.
    pub(crate) fn is_ready(&self) -> bool {
        self.is_ready.load(Ordering::Relaxed)
    }

    pub(crate) fn seconds(&self) -> f32 {
        f32::from_bits(self.seconds.load(Ordering::Relaxed))
    }

    fn load(&self, impulse: Option<&Impulse>, loader: &ImpulseLoader) -> Result<(), PluginError> {
        if let Some(impulse) = impulse {
            impulse.load(loader)?;
            let seconds = impulse.seconds() as f32;
            self.seconds.store(seconds.to_bits(), Ordering::Relaxed);
        }
        self.is_ready.store(impulse.is_some(), Ordering::Relaxed);
        Ok(())
    }

    /// Gives a convolution the chosen room, and later every new file of the user.
    pub(crate) fn connect(&self, room: Room, loader: ImpulseLoader) -> Result<(), PluginError> {
        let mut state = self.state();
        if room == Room::File {
            let file = state.file.as_ref();
            self.load(file.and_then(|file| file.impulse.as_ref().ok()), &loader)?;
        } else {
            self.load(Some(&Impulse::built_in(room)?), &loader)?;
        }
        state.active = Some((room, loader));
        Ok(())
    }

    fn set_file(&self, file: Option<File>) -> Result<(), PluginError> {
        let mut state = self.state();
        state.file = file;
        let impulse = state
            .file
            .as_ref()
            .and_then(|file| file.impulse.as_ref().ok());
        match &state.active {
            Some((Room::File, loader)) => self.load(impulse, loader),
            _ => Ok(()),
        }
    }

    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    pub(crate) fn open(&self, path: &Path) -> Result<(), PluginError> {
        self.set_file(Some(File::open(&path.to_string_lossy())))
    }

    /// Takes a file that the page read: its name and its contents as Base64.
    pub(crate) fn receive(&self, data: &Value) -> Result<(), PluginError> {
        let text = |key| data.get(key).and_then(Value::as_str).unwrap_or_default();
        let bytes = BASE64_STANDARD.decode(text("data"))?;
        self.set_file(Some(File::from_bytes(text("name"), bytes)))
    }

    /// What the window shows of a room.
    pub(crate) fn describe(&self, room: Room) -> Value {
        let state = self.state();
        let show = |name: &str, impulse: &Impulse| json!({ "name": name, "seconds": impulse.seconds(), "peaks": impulse.peaks() });
        if room != Room::File {
            return Impulse::built_in(room).map_or(Value::Null, |impulse| show("", &impulse));
        }
        let Some(file) = &state.file else {
            return json!({ "name": "" });
        };
        let name = Path::new(&file.path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        match &file.impulse {
            Ok(impulse) => show(&name, impulse),
            Err(problem) => json!({ "name": name, "problem": problem }),
        }
    }

    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        let state = self.state();
        let Some(file) = &state.file else {
            return Vec::new();
        };
        let mut data = (file.path.len() as u32).to_le_bytes().to_vec();
        data.extend_from_slice(file.path.as_bytes());
        data.extend_from_slice(&file.bytes);
        data
    }

    pub(crate) fn load_bytes(&self, data: &[u8]) -> Result<(), PluginError> {
        let file = if data.is_empty() {
            None
        } else {
            let split = data.split_first_chunk().and_then(|(length, rest)| {
                rest.split_at_checked(u32::from_le_bytes(*length) as usize)
            });
            let (path, bytes) = split.ok_or("the saved impulse response is damaged")?;
            Some(File::restore(std::str::from_utf8(path)?, bytes.to_vec()))
        };
        self.set_file(file)
    }

    pub(crate) fn to_json(&self) -> Value {
        self.state().file.as_ref().map_or(
            Value::Null,
            |file| json!({ "path": file.path, "data": BASE64_STANDARD.encode(&file.bytes) }),
        )
    }

    /// A preset without a file keeps the one that is loaded now.
    pub(crate) fn load_json(&self, value: &Value) -> Result<(), PluginError> {
        let text = |key| value.get(key).and_then(Value::as_str);
        let Some(path) = text("path") else {
            return Ok(());
        };
        let bytes = BASE64_STANDARD.decode(text("data").unwrap_or_default())?;
        self.set_file(Some(File::restore(path, bytes)))
    }
}
