use std::num::NonZeroUsize;

use syrup_audio_basics::midi::{EventBuffer, NoteModulation};
use syrup_audio_basics::{ChannelSet, Channels, ChannelsMut, Sample};
use syrup_rt::Workgroup;

use crate::offline::{Analysis, OfflineAudioProcessor};
use crate::{Editor, ParamSpec, ParamStore, PresetManager};

pub type PluginError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginKind {
    Effect,
    Instrument,
    /// Receives and sends notes and has no audio of its own.
    NoteEffect,
    Analyzer,
}

/// The channels a plugin uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BusLayout {
    pub input: ChannelSet,
    pub output: ChannelSet,
    pub sidechain: ChannelSet,
}

impl BusLayout {
    /// The same channels in and out, without a sidechain.
    pub const fn effect(channels: ChannelSet) -> Self {
        Self {
            input: channels,
            output: channels,
            sidechain: ChannelSet::Disabled,
        }
    }

    pub const fn instrument(output: ChannelSet) -> Self {
        Self {
            input: ChannelSet::Disabled,
            output,
            sidechain: ChannelSet::Disabled,
        }
    }

    pub const fn sidechain(mut self, channels: ChannelSet) -> Self {
        self.sidechain = channels;
        self
    }

    pub const STEREO_EFFECT: Self = Self {
        input: ChannelSet::Stereo,
        output: ChannelSet::Stereo,
        sidechain: ChannelSet::Disabled,
    };
    pub const STEREO_INSTRUMENT: Self = Self {
        input: ChannelSet::Disabled,
        output: ChannelSet::Stereo,
        sidechain: ChannelSet::Disabled,
    };
}

/// Where Pro Tools lists a plugin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AaxCategory {
    /// Chosen from [`PluginKind`].
    #[default]
    Automatic,
    Equalizer,
    Dynamics,
    PitchShift,
    Reverb,
    Delay,
    Modulation,
    Harmonic,
    NoiseReduction,
    Dither,
    SoundField,
    Effect,
}

/// The permanent codes of one more channel layout in Pro Tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AaxLayoutIds {
    pub native: Option<[u8; 4]>,
    pub audiosuite: Option<[u8; 4]>,
}

impl AaxLayoutIds {
    pub const fn new(native: &[u8; 4]) -> Self {
        Self {
            native: Some(*native),
            audiosuite: None,
        }
    }

    pub const fn audiosuite(mut self, code: &[u8; 4]) -> Self {
        self.audiosuite = Some(*code);
        self
    }
}

/// The permanent codes of a plugin in Pro Tools.
///
/// Sessions find a plugin by its codes, so they must never change after release. Avid assigns the
/// manufacturer code. Every plugin of one manufacturer needs its own other codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AaxIds {
    pub manufacturer: [u8; 4],
    pub product: [u8; 4],
    /// The plugin on tracks. Without one it is only in the AudioSuite menu.
    pub native: Option<[u8; 4]>,
    /// The plugin in the AudioSuite menu. Without one it is not listed there.
    pub audiosuite: Option<[u8; 4]>,
    pub category: AaxCategory,
    /// The codes of [`PluginDescriptor::other_layouts`], in the same order.
    pub other_layouts: &'static [AaxLayoutIds],
}

impl AaxIds {
    pub const fn new(manufacturer: &[u8; 4], product: &[u8; 4], native: &[u8; 4]) -> Self {
        Self {
            manufacturer: *manufacturer,
            product: *product,
            native: Some(*native),
            audiosuite: None,
            category: AaxCategory::Automatic,
            other_layouts: &[],
        }
    }

    /// Codes for a plugin that is only in the AudioSuite menu.
    pub const fn audiosuite_only(
        manufacturer: &[u8; 4],
        product: &[u8; 4],
        audiosuite: &[u8; 4],
    ) -> Self {
        Self {
            manufacturer: *manufacturer,
            product: *product,
            native: None,
            audiosuite: Some(*audiosuite),
            category: AaxCategory::Automatic,
            other_layouts: &[],
        }
    }

    pub const fn audiosuite(mut self, code: &[u8; 4]) -> Self {
        self.audiosuite = Some(*code);
        self
    }

    pub const fn other_layouts(mut self, codes: &'static [AaxLayoutIds]) -> Self {
        self.other_layouts = codes;
        self
    }

    pub const fn category(mut self, category: AaxCategory) -> Self {
        self.category = category;
        self
    }
}

/// The permanent codes of a plugin as an Audio Unit.
///
/// Projects find a plugin by its codes and its kind, so they must never change after release. Every
/// plugin of one manufacturer needs its own subtype.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuIds {
    pub manufacturer: [u8; 4],
    pub subtype: [u8; 4],
}

impl AuIds {
    /// # Panics
    ///
    /// Panics, or fails to compile in a constant, if a code has anything but visible ASCII or if
    /// the manufacturer has no capital letter. Apple keeps codes without one for itself.
    pub const fn new(manufacturer: &[u8; 4], subtype: &[u8; 4]) -> Self {
        let mut index = 0;
        let mut has_capital = false;
        while index < 4 {
            assert!(
                manufacturer[index].is_ascii_graphic() && subtype[index].is_ascii_graphic(),
                "Audio Unit codes are four visible ASCII characters"
            );
            has_capital |= manufacturer[index].is_ascii_uppercase();
            index += 1;
        }
        assert!(
            has_capital,
            "the Audio Unit manufacturer code needs a capital letter"
        );
        Self {
            manufacturer: *manufacturer,
            subtype: *subtype,
        }
    }
}

/// What a plugin is called and what it can do, for every format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginDescriptor {
    /// A reverse-domain name such as `com.example.gain`. It must never change after release.
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub version: String,
    pub url: String,
    pub description: String,
    pub kind: PluginKind,
    /// The layout that hosts get unless they ask for another.
    pub layout: BusLayout,
    /// More layouts to choose from, such as mono and surround. The chosen one is in
    /// [`ProcessSetup::layout`].
    pub other_layouts: Vec<BusLayout>,
    pub midi_input: bool,
    pub midi_output: bool,
    /// The plugin turns loud or quiet sound down and says by how much in
    /// [`AudioProcessor::gain_reduction`]. Hosts can show it in their mixers.
    pub gain_reduction: bool,
    /// The plugin has its own way to process whole clips in [`Plugin::offline`], and whether it
    /// analyzes them first. Without one, hosts run the live processor over clips.
    pub offline: Option<Analysis>,
    /// While automation moves a parameter, split blocks to at most this many frames. A processor
    /// that reads its parameters once for each block then follows the movement. `None` splits only
    /// where the movement changes.
    pub control_interval: Option<NonZeroUsize>,
    /// The most notes that sound at once, for instruments that follow changes to single notes.
    /// Hosts then offer to change the pitch, volume and more of each note. Otherwise 0.
    pub voices: u32,
}

impl PluginDescriptor {
    pub fn effect(id: &str, name: &str, vendor: &str) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            vendor: vendor.to_owned(),
            version: "1.0.0".to_owned(),
            url: String::new(),
            description: String::new(),
            kind: PluginKind::Effect,
            layout: BusLayout::STEREO_EFFECT,
            other_layouts: Vec::new(),
            midi_input: false,
            midi_output: false,
            gain_reduction: false,
            offline: None,
            control_interval: None,
            voices: 0,
        }
    }

    pub fn instrument(id: &str, name: &str, vendor: &str) -> Self {
        Self {
            kind: PluginKind::Instrument,
            layout: BusLayout::STEREO_INSTRUMENT,
            midi_input: true,
            ..Self::effect(id, name, vendor)
        }
    }

    /// Every layout, starting with the usual one.
    pub fn layouts(&self) -> impl Iterator<Item = BusLayout> {
        std::iter::once(self.layout).chain(self.other_layouts.iter().copied())
    }

    pub fn version(mut self, version: &str) -> Self {
        self.version = version.to_owned();
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProcessSetup {
    pub sample_rate: f64,
    pub max_frames: usize,
    pub layout: BusLayout,
}

/// The host's playback position. A field is `None` when the host did not say.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transport {
    pub playing: Option<bool>,
    pub recording: Option<bool>,
    pub tempo: Option<f64>,
    pub time_signature: Option<(u16, u16)>,
    /// The position in quarter notes.
    pub beats: Option<f64>,
    pub seconds: Option<f64>,
    /// The start of the current bar in quarter notes.
    pub bar_start: Option<f64>,
    /// The loop start and end in quarter notes.
    pub loop_beats: Option<(f64, f64)>,
}

impl Transport {
    /// The transport this many frames later, assuming a steady tempo.
    /// A stopped transport does not move.
    pub fn advanced(mut self, frames: usize, sample_rate: f64) -> Self {
        if frames > 0 && sample_rate > 0.0 && self.playing == Some(true) {
            let seconds = frames as f64 / sample_rate;
            self.seconds = self.seconds.map(|position| position + seconds);
            self.beats = match (self.beats, self.tempo) {
                (Some(position), Some(tempo)) => Some(position + seconds * tempo / 60.0),
                _ => None,
            };
        }
        self
    }
}

/// How long sound continues after the input stops.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tail {
    #[default]
    None,
    Frames(u32),
    Infinite,
}

/// One stretch of audio in which each parameter keeps its value or moves in a straight line.
///
/// Hosts may send blocks of any length up to the prepared maximum, and SYRUP splits them again
/// wherever a parameter jumps or changes its direction.
/// [`ParamHandle::values`](crate::ParamHandle::values) gives the value of every frame.
pub struct ProcessBlock<'a, S: Sample = f32> {
    /// The input on entry and the output on return.
    pub audio: &'a mut dyn ChannelsMut<S>,
    pub sidechain: Option<&'a dyn Channels<S>>,
    pub midi_in: &'a EventBuffer,
    /// Offsets for single notes, in time order, for parameters with
    /// [`Modulation::EachNote`](crate::Modulation::EachNote).
    pub modulations: &'a [NoteModulation],
    pub midi_out: &'a mut EventBuffer,
    /// Put a note-off here when the sound of a note has ended completely. Hosts then stop
    /// modulating it. Only instruments with [`PluginDescriptor::voices`] need this.
    pub ended_notes: &'a mut EventBuffer,
    pub transport: Transport,
    /// Threads of the host that can help. [`ProcessBlock::parallel`] uses them.
    pub workers: Option<&'a dyn Workers>,
    /// The workgroup of the audio thread, from Audio Unit hosts and standalone apps on macOS.
    /// Real-time threads of the plugin join it with [`Workgroup::join`], and move over when it
    /// changes.
    pub workgroup: Option<&'a Workgroup>,
}

/// Threads that share the work of one block.
pub trait Workers {
    /// Calls `work` once for each number below `tasks`, on several threads at once, and returns
    /// when all are done. Returns `false` without a call if it cannot.
    fn run(&self, tasks: u32, work: &(dyn Fn(u32) + Sync)) -> bool;
}

impl<S: Sample> ProcessBlock<'_, S> {
    /// Calls `work` once for each number below `tasks`, on several threads if the host offers
    /// them. `work` has the same rules as [`AudioProcessor::process`].
    pub fn parallel(&self, tasks: u32, work: &(dyn Fn(u32) + Sync)) {
        let is_done = tasks > 1 && self.workers.is_some_and(|workers| workers.run(tasks, work));
        if !is_done {
            (0..tasks).for_each(work);
        }
    }
}

impl<S: Sample> std::fmt::Debug for ProcessBlock<'_, S> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProcessBlock")
            .field("channels", &self.audio.channel_count())
            .field("frames", &self.audio.frames())
            .field("transport", &self.transport)
            .finish_non_exhaustive()
    }
}

/// The part of a plugin that runs on the audio thread.
///
/// `prepare` may allocate. `process` and `reset` must not allocate, lock or block.
pub trait AudioProcessor: Send + 'static {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError>;
    fn process(&mut self, block: &mut ProcessBlock<'_>);
    fn reset(&mut self);

    /// The host stops for now. Memory from `prepare` can go, and `prepare` comes again before the
    /// next block.
    fn release(&mut self) {}

    /// The processor again, if it can also work in double precision. Without it, SYRUP converts
    /// the audio of hosts that use double precision.
    fn double(&mut self) -> Option<&mut dyn DoubleProcessor> {
        None
    }

    /// Added delay in samples, read after `prepare`.
    fn latency(&self) -> u32 {
        0
    }

    /// Read after `prepare`.
    fn tail(&self) -> Tail {
        Tail::None
    }

    /// The largest gain reduction in the last block, in dB from 0 up. It is read on the audio
    /// thread after each `process`, for plugins with [`PluginDescriptor::gain_reduction`].
    fn gain_reduction(&self) -> f64 {
        0.0
    }
}

/// Processing in double precision, with the same rules as [`AudioProcessor::process`].
pub trait DoubleProcessor {
    fn process_double(&mut self, block: &mut ProcessBlock<'_, f64>);
}

/// A plugin as the host's main thread sees it.
pub trait Plugin: Send + 'static {
    type Processor: AudioProcessor;

    /// The codes that AAX needs. Building an AAX plugin without them is an error.
    const AAX: Option<AaxIds> = None;

    /// The codes that Audio Units need. A plugin without them is not exported as one.
    const AU: Option<AuIds> = None;

    fn descriptor() -> PluginDescriptor;
    fn params() -> Vec<ParamSpec>;
    fn new(params: &ParamStore) -> Self;

    /// Creates the audio-thread half. It is called once per instance.
    fn processor(&mut self, params: &ParamStore) -> Self::Processor;

    /// Creates the half that processes whole clips, for plugins with
    /// [`PluginDescriptor::offline`]. It reads its parameters from `params`.
    fn offline(&mut self, params: &ParamStore) -> Option<Box<dyn OfflineAudioProcessor>> {
        let _ = params;
        None
    }

    /// Creates the contents of the plugin's window. The host may ask for several.
    ///
    /// Without one, a plugin built with a WebView gets an editor made from its parameters.
    fn editor(&mut self) -> Option<Box<dyn Editor>> {
        None
    }

    /// The presets of this plugin. CLAP hosts list and load them, and the window can use the same
    /// ones. It is called several times, also for plugins that never run.
    fn presets(&self) -> Option<PresetManager> {
        None
    }

    /// Data to save besides the parameters.
    fn save_extra(&self) -> Vec<u8> {
        Vec::new()
    }

    /// Restores what [`Plugin::save_extra`] returned. It is empty for sessions that had none.
    fn load_extra(&mut self, data: &[u8]) -> Result<(), PluginError> {
        let _ = data;
        Ok(())
    }
}
