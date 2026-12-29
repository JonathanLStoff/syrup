//! Runs plugins that others made.
//!
//! ```no_run
//! use syrup_audio_processors_headless::hosting::AudioPluginFormatManager;
//! use syrup_audio_processors_headless::{BusLayout, Graph, NodeId};
//!
//! let (mut graph, _audio) = Graph::new(BusLayout::STEREO_EFFECT);
//! let manager = AudioPluginFormatManager::new();
//! let file = manager.files().into_iter().next().ok_or("no plugins")?;
//! let plugin = manager.list(&file)?.remove(0);
//! let (instance, processor) = manager.open(&plugin)?;
//! println!("{} has {} parameters", plugin.name, instance.params().len());
//! let node = graph.add(processor, BusLayout::STEREO_EFFECT)?;
//! graph.connect_all(NodeId::INPUT, node)?;
//! graph.connect_all(node, NodeId::OUTPUT)?;
//! graph.update()?;
//! # Ok::<(), Box<dyn std::error::Error + Send + Sync>>(())
//! ```

use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};

use atome::plugins::WindowHandle;
use atome::plugins::instance::{
    self, Controller, Event, Halves, Listed, Processor, Setup, Speakers,
};
pub use atome::plugins::instance::{Changes, Edit, Error, Info, ParamInfo, State};
use raw_window_handle::RawWindowHandle;
use syrup_audio_basics::midi::{EventBuffer, MidiMessage, NoteController, SysexCollector, Ump};
use syrup_audio_basics::{ChannelSet, SpeakerSet};

use crate::{AudioProcessor, PluginError, ProcessBlock, ProcessSetup, Tail};

const SYSEX_BYTES: usize = 1 << 16;
const FOLDER_DEPTH: usize = 8;
/// VST3's type numbers of the per-note controls.
const VOLUME: u32 = 0;
const PAN: u32 = 1;
const VIBRATO: u32 = 3;
const EXPRESSION: u32 = 4;
const BRIGHTNESS: u32 = 5;
/// How far a per-note pitch bend goes, as MIDI 2.0 sets it at the start.
const BEND_SEMITONES: f64 = 48.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PluginFormat {
    #[cfg(feature = "hosting-clap")]
    Clap,
    #[cfg(feature = "hosting-lv2")]
    Lv2,
    #[cfg(feature = "hosting-vst3")]
    Vst3,
}

impl PluginFormat {
    /// The formats that this build can run.
    pub const ALL: &[Self] = &[
        #[cfg(feature = "hosting-clap")]
        Self::Clap,
        #[cfg(feature = "hosting-lv2")]
        Self::Lv2,
        #[cfg(feature = "hosting-vst3")]
        Self::Vst3,
    ];

    pub const fn extension(self) -> &'static str {
        match self {
            #[cfg(feature = "hosting-clap")]
            Self::Clap => "clap",
            #[cfg(feature = "hosting-lv2")]
            Self::Lv2 => "lv2",
            #[cfg(feature = "hosting-vst3")]
            Self::Vst3 => "vst3",
        }
    }

    /// The format of a file by its name.
    pub fn of(file: &Path) -> Option<Self> {
        let extension = file.extension()?;
        let formats = Self::ALL.iter().copied();
        formats
            .into_iter()
            .find(|format| extension.eq_ignore_ascii_case(format.extension()))
    }

    /// The folders where this system keeps plugins of this format.
    pub fn folders(self) -> Vec<PathBuf> {
        match self {
            #[cfg(feature = "hosting-clap")]
            Self::Clap => instance::clap_folders(),
            #[cfg(feature = "hosting-lv2")]
            Self::Lv2 => instance::lv2_folders(),
            #[cfg(feature = "hosting-vst3")]
            Self::Vst3 => instance::vst3_folders(),
        }
    }

    fn list(self, file: &Path) -> Result<Vec<Listed>, Error> {
        match self {
            #[cfg(feature = "hosting-clap")]
            Self::Clap => instance::list_clap(file),
            #[cfg(feature = "hosting-lv2")]
            Self::Lv2 => instance::list_lv2(file),
            #[cfg(feature = "hosting-vst3")]
            Self::Vst3 => instance::list_vst3(file),
        }
    }

    fn open(self, file: &Path, id: &str) -> Result<Halves, Error> {
        match self {
            #[cfg(feature = "hosting-clap")]
            Self::Clap => instance::open_clap(file, Some(id)),
            #[cfg(feature = "hosting-lv2")]
            Self::Lv2 => instance::open_lv2(file, Some(id)),
            #[cfg(feature = "hosting-vst3")]
            Self::Vst3 => instance::open_vst3(file, Some(id)),
        }
    }
}

/// A plugin that can be opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginDescription {
    pub format: PluginFormat,
    pub file: PathBuf,
    /// Which plugin of the file it is.
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub version: String,
    pub is_instrument: bool,
    /// The words it is sorted by, such as `Fx` and `Reverb` in VST3 or `reverb` in CLAP.
    pub kinds: Vec<String>,
}

/// Finds and opens plugins of every format in this build.
#[derive(Clone, Debug, Default)]
pub struct AudioPluginFormatManager {
    folders: Vec<PathBuf>,
}

impl AudioPluginFormatManager {
    /// Looks in the folders of the system.
    pub fn new() -> Self {
        let folders = PluginFormat::ALL.iter().flat_map(|format| format.folders());
        Self::with_folders(folders)
    }

    /// Looks only in these folders and those inside of them.
    pub fn with_folders(folders: impl IntoIterator<Item = PathBuf>) -> Self {
        Self {
            folders: folders.into_iter().collect(),
        }
    }

    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    /// Every plugin file, sorted by name. This runs none of their code.
    pub fn files(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();
        for folder in &self.folders {
            find(folder, FOLDER_DEPTH, &mut files);
        }
        files.sort();
        files.dedup();
        files
    }

    /// The plugins in one file. This runs the code of the file, which can crash or hang.
    pub fn list(&self, file: &Path) -> Result<Vec<PluginDescription>, Error> {
        let format = PluginFormat::of(file);
        let format = format.ok_or_else(|| Error::Load("this is no plugin file".to_owned()))?;
        let describe = |plugin: Listed| PluginDescription {
            format,
            file: file.to_owned(),
            id: plugin.id,
            name: plugin.name,
            vendor: plugin.vendor,
            version: plugin.version,
            is_instrument: plugin.is_instrument,
            kinds: plugin.kinds,
        };
        Ok(format.list(file)?.into_iter().map(describe).collect())
    }

    /// Opens a plugin. Call this on the interface thread.
    pub fn open(
        &self,
        plugin: &PluginDescription,
    ) -> Result<(AudioPluginInstance, HostedProcessor), Error> {
        let (controller, processor) = plugin.format.open(&plugin.file, &plugin.id)?;
        let processor = HostedProcessor {
            processor,
            sysex: SysexCollector::with_capacity(SYSEX_BYTES),
            sample_rate: 0.0,
        };
        Ok((AudioPluginInstance { controller }, processor))
    }
}

fn find(folder: &Path, depth: usize, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if PluginFormat::of(&path).is_some() {
            files.push(path);
        } else if depth > 0 && path.is_dir() {
            find(&path, depth - 1, files);
        }
    }
}

/// The interface thread's half of a hosted plugin: its parameters, state and window.
///
/// Call [`Controller::poll`] about 30 times a second. When it reports a restart, prepare the
/// [`HostedProcessor`] again.
pub struct AudioPluginInstance {
    controller: Box<dyn Controller>,
}

impl std::fmt::Debug for AudioPluginInstance {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let info = self.controller.info();
        formatter
            .debug_tuple("AudioPluginInstance")
            .field(info)
            .finish()
    }
}

impl Deref for AudioPluginInstance {
    type Target = dyn Controller;

    fn deref(&self) -> &Self::Target {
        &*self.controller
    }
}

impl DerefMut for AudioPluginInstance {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut *self.controller
    }
}

impl AudioPluginInstance {
    /// The channels of the main buses before the plugin is prepared, and of its side-chain.
    pub fn layout(&self) -> crate::BusLayout {
        let info = self.controller.info();
        let channels = |buses: &[Speakers], index: usize| {
            buses
                .get(index)
                .map_or(ChannelSet::Disabled, |bus| channel_set(*bus))
        };
        crate::BusLayout {
            input: channels(&info.inputs, 0),
            output: channels(&info.outputs, 0),
            sidechain: channels(&info.inputs, 1),
        }
    }

    /// Opens the editor inside of a window and returns its size.
    ///
    /// `resize` runs when the plugin wants another size, and returns whether the window took it.
    pub fn open_editor_in(
        &mut self,
        parent: RawWindowHandle,
        scale: f64,
        resize: impl FnMut(u32, u32) -> bool + 'static,
    ) -> Result<(u32, u32), Error> {
        let parent = match parent {
            RawWindowHandle::AppKit(window) => WindowHandle::NSView(window.ns_view.as_ptr()),
            RawWindowHandle::Win32(window) => WindowHandle::HWND(
                std::ptr::with_exposed_provenance_mut(window.hwnd.get() as usize),
            ),
            RawWindowHandle::Xlib(window) => WindowHandle::X11(window.window as _),
            RawWindowHandle::Xcb(window) => WindowHandle::X11(window.window.get() as _),
            _ => return Err(Error::Refused("open its editor in this kind of window")),
        };
        self.controller.open_editor(parent, scale, Box::new(resize))
    }
}

/// The audio thread's half of a hosted plugin, for a [`Graph`](crate::Graph) or any other host of
/// processors. Drop it on the interface thread.
pub struct HostedProcessor {
    processor: Box<dyn Processor>,
    sysex: SysexCollector,
    sample_rate: f64,
}

impl std::fmt::Debug for HostedProcessor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HostedProcessor")
            .field("sample_rate", &self.sample_rate)
            .finish_non_exhaustive()
    }
}

impl HostedProcessor {
    /// Moves a parameter at a frame of the next block. A VST3 plugin moves the value in a straight
    /// line between two points, and the others jump. Returns `false` if there are too many.
    pub fn set_value(&mut self, frame: usize, id: u32, value: f64) -> bool {
        self.processor.set_value(frame, id, value)
    }

    fn send(&mut self, frame: usize, packet: &Ump) {
        if packet.is_sysex() {
            if let Some(message) = self.sysex.push(packet) {
                self.processor.send(frame, Event::Sysex(message));
            }
        } else if let Some(event) = event(&packet.upscaled()) {
            self.processor.send(frame, event);
        }
    }
}

impl AudioProcessor for HostedProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        let layout = setup.layout;
        let buses = [layout.input, layout.output, layout.sidechain].map(speakers);
        let [Some(input), Some(output), Some(sidechain)] = buses else {
            return Err("this plugin format cannot express these channels".into());
        };
        let setup = Setup {
            sidechain,
            ..Setup::new(setup.sample_rate, setup.max_frames, input, output)
        };
        let (got_input, got_output) = self.processor.activate(&setup)?;
        let is_wrong = |wanted: Speakers, got: Speakers| {
            wanted != Speakers::NONE && wanted.channels() != got.channels()
        };
        if is_wrong(input, got_input) || is_wrong(output, got_output) {
            self.processor.deactivate();
            return Err("the plugin does not support these channels".into());
        }
        self.sample_rate = setup.sample_rate;
        Ok(())
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let frames = block.audio.frames();
        for channel in 0..block.audio.channel_count() {
            if let Some(input) = self.processor.input(0, channel) {
                input[..frames].copy_from_slice(block.audio.channel(channel));
            }
        }
        if let Some(sidechain) = block.sidechain {
            for channel in 0..sidechain.channel_count() {
                if let Some(input) = self.processor.input(1, channel) {
                    input[..frames].copy_from_slice(sidechain.channel(channel));
                }
            }
        }
        self.sysex.clear();
        for event in block.midi_in.events() {
            self.send(event.frame as usize, &event.packet);
        }
        let transport = instance::Transport {
            is_playing: block.transport.playing.unwrap_or(false),
            is_recording: block.transport.recording.unwrap_or(false),
            tempo: block.transport.tempo,
            time_signature: block.transport.time_signature,
            beats: block.transport.beats,
            frames: block
                .transport
                .seconds
                .map(|seconds| (seconds * self.sample_rate).round() as i64),
            bar_start: block.transport.bar_start,
            loop_beats: block.transport.loop_beats,
        };
        if self.processor.process(frames, &transport).is_err() {
            block.audio.clear();
            return;
        }
        for channel in 0..block.audio.channel_count() {
            let output = block.audio.channel_mut(channel);
            match self.processor.output(0, channel) {
                Some(sound) => output.copy_from_slice(&sound[..frames]),
                None => output.fill(0.0),
            }
        }
        self.processor.receive(&mut |frame, event| {
            let frame = u32::try_from(frame.min(frames.saturating_sub(1))).unwrap_or(u32::MAX);
            receive(frame, event, block.midi_out);
        });
    }

    fn reset(&mut self) {
        self.processor.reset();
    }

    fn release(&mut self) {
        self.processor.deactivate();
    }

    fn latency(&self) -> u32 {
        self.processor.latency()
    }

    fn tail(&self) -> Tail {
        match self.processor.tail() {
            0 => Tail::None,
            u32::MAX => Tail::Infinite,
            frames => Tail::Frames(frames),
        }
    }
}

/// The bits of the ambisonic channels, which start at two places.
fn ambisonic(order: u8) -> Option<u64> {
    let channels = (u64::from(order) + 1).pow(2);
    let all: u64 = (0xF << 20) | (((1 << 21) - 1) << 38);
    let mut bits = (0..64).filter(|bit| all >> bit & 1 != 0);
    (order <= 4).then(|| {
        bits.by_ref()
            .take(channels as usize)
            .fold(0, |mask, bit| mask | 1 << bit)
    })
}

fn speakers(channels: ChannelSet) -> Option<Speakers> {
    Some(match channels {
        ChannelSet::Disabled => Speakers::NONE,
        ChannelSet::Mono => Speakers::MONO,
        ChannelSet::Stereo => Speakers::STEREO,
        ChannelSet::Speakers(set) => Speakers(set.mask()),
        ChannelSet::Ambisonic(order) => Speakers(ambisonic(order)?),
        ChannelSet::Discrete(count) if count < 64 => Speakers((1 << count) - 1),
        _ => return None,
    })
}

fn channel_set(speakers: Speakers) -> ChannelSet {
    let known = SpeakerSet::from_mask(speakers.0);
    match speakers {
        Speakers::NONE => ChannelSet::Disabled,
        Speakers::MONO => ChannelSet::Mono,
        Speakers::STEREO => ChannelSet::Stereo,
        _ => match (0..=4).find(|order| ambisonic(*order) == Some(speakers.0)) {
            Some(order) => ChannelSet::Ambisonic(order),
            None if known.mask() == speakers.0 => ChannelSet::Speakers(known),
            None => ChannelSet::from_count(speakers.channels() as u16),
        },
    }
}

/// Every key of a channel has its own number, so that MIDI's per-note messages find their note.
fn note_id(channel: u8, key: u8) -> i32 {
    i32::from(channel) << 7 | i32::from(key)
}

fn event(packet: &Ump) -> Option<Event<'static>> {
    let &[head, value] = packet.words() else {
        return None;
    };
    let channel = (head >> 16 & 0xF) as u8;
    let key = (head >> 8 & 0x7F) as u8;
    let id = note_id(channel, key);
    let level = f64::from(value) / f64::from(u32::MAX);
    let velocity = (value >> 16) as f32 / f32::from(u16::MAX);
    let bend = f64::from(value) / 2_f64.powi(32);
    if packet.message_type() != 4 {
        return None;
    }
    Some(match head >> 20 & 0xF {
        0x0 => note_control(id, (head & 0x7F) as u8, value)?,
        0x6 => Event::NoteTuning {
            id,
            semitones: (bend - 0.5) * 2.0 * BEND_SEMITONES,
        },
        0x8 => Event::NoteOff {
            channel,
            key,
            velocity,
            id,
        },
        0x9 => Event::NoteOn {
            channel,
            key,
            velocity,
            id,
        },
        0xA => Event::KeyPressure {
            channel,
            key,
            pressure: level as f32,
            id,
        },
        0xB => Event::Controller {
            channel,
            number: key,
            value: level,
        },
        0xC => Event::Program {
            channel,
            number: (value >> 24 & 0x7F) as u8,
        },
        0xD => Event::ChannelPressure {
            channel,
            pressure: level,
        },
        0xE => Event::PitchBend {
            channel,
            value: bend,
        },
        _ => return None,
    })
}

fn note_control(id: i32, controller: u8, value: u32) -> Option<Event<'static>> {
    let level = f64::from(value) / f64::from(u32::MAX);
    let middle = f64::from(value) / 2_f64.powi(32);
    let is = |other: NoteController| controller == other as u8;
    if is(NoteController::Pitch) {
        let pitch = f64::from(value) / f64::from(1 << 25);
        return Some(Event::NoteTuning {
            id,
            semitones: pitch - f64::from(id & 0x7F),
        });
    }
    let (kind, value) = if is(NoteController::Volume) {
        (VOLUME, middle * middle)
    } else if is(NoteController::Pan) {
        (PAN, middle)
    } else if is(NoteController::Vibrato) {
        (VIBRATO, level)
    } else if is(NoteController::Expression) {
        (EXPRESSION, level)
    } else if is(NoteController::Brightness) {
        (BRIGHTNESS, level)
    } else {
        return None;
    };
    Some(Event::NoteExpression { id, kind, value })
}

fn receive(frame: u32, event: Event<'_>, events: &mut EventBuffer) {
    let wide = |value: f64| (value.clamp(0.0, 1.0) * f64::from(u32::MAX)).round() as u32;
    let middle = |value: f64| (value.clamp(0.0, 1.0) * 2_f64.powi(32)).round() as u32;
    let velocity = |value: f32| (value.clamp(0.0, 1.0) * f32::from(u16::MAX)).round() as u16;
    let small = |value: f64| (value.clamp(0.0, 1.0) * 127.0).round() as u8;
    let packet = match event {
        Event::NoteOn {
            channel,
            key,
            velocity: level,
            ..
        } => Ump::note_on(0, channel, key, velocity(level)),
        Event::NoteOff {
            channel,
            key,
            velocity: level,
            ..
        } => Ump::note_off(0, channel, key, velocity(level)),
        Event::KeyPressure {
            channel,
            key,
            pressure,
            ..
        } => Ump::poly_pressure(0, channel, key, wide(pressure.into())),
        Event::Controller {
            channel,
            number,
            value,
        } => Ump::control_change(0, channel, number, wide(value)),
        Event::PitchBend { channel, value } => Ump::pitch_bend(0, channel, middle(value)),
        Event::Program { channel, number } => {
            let message = MidiMessage::ProgramChange {
                channel,
                program: number,
            };
            Ump::from_midi1(0, message)
        }
        Event::ChannelPressure { channel, pressure } => {
            let message = MidiMessage::ChannelPressure {
                channel,
                pressure: small(pressure),
            };
            Ump::from_midi1(0, message)
        }
        Event::Sysex(bytes) => {
            for packet in Ump::sysex(0, bytes) {
                events.push(frame, packet);
            }
            return;
        }
        Event::NoteTuning { .. } | Event::NoteExpression { .. } => return,
    };
    events.push(frame, packet);
}
