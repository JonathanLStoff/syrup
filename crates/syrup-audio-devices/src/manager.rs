use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, Device, FromSample, Host, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    SupportedBufferSize, SupportedStreamConfigRange,
};
use syrup_audio_basics::AudioBuffer;

use crate::bridge::{BridgeInput, BridgeSetup, bridge};
use crate::engine::{Engine, Shared};
use crate::list::{host, id_of, name_of};
use crate::{AudioCallback, AudioSettings, DeviceChoice, DeviceError, StreamInfo};

const WATCH_INTERVAL: Duration = Duration::from_secs(2);
const USUAL_BLOCK: u32 = 1024;
const MOST_BLOCK: u32 = 8192;

/// What happened to the devices.
#[derive(Clone, Debug, PartialEq)]
pub enum DeviceEvent {
    /// A device was plugged in or out.
    ListChanged,
    /// Audio runs again after a device went away, came back or stopped being the default.
    Restarted(StreamInfo),
    /// No device works now. The manager tries again when the list changes.
    Stopped(String),
}

/// Plays audio on the devices that the user chose.
///
/// Call [`AudioDeviceManager::poll`] a few times each second from a timer. It moves the audio to
/// the default device when the chosen one goes away, and back when it returns.
pub struct AudioDeviceManager {
    settings: AudioSettings,
    shared: Arc<Shared>,
    active: Option<Active>,
    watcher: Option<Watcher>,
    /// The user wants audio to run.
    is_on: bool,
}

struct Active {
    info: StreamInfo,
    output: Option<String>,
    input: Option<String>,
    _streams: Vec<Stream>,
}

impl std::fmt::Debug for AudioDeviceManager {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AudioDeviceManager")
            .field("settings", &self.settings)
            .field("info", &self.info())
            .finish_non_exhaustive()
    }
}

impl AudioDeviceManager {
    pub fn new(settings: AudioSettings) -> Self {
        Self {
            settings,
            shared: Arc::new(Shared::default()),
            active: None,
            watcher: None,
            is_on: false,
        }
    }

    pub fn settings(&self) -> &AudioSettings {
        &self.settings
    }

    /// The audio that runs now.
    pub fn info(&self) -> Option<&StreamInfo> {
        self.active.as_ref().map(|active| &active.info)
    }

    /// Changes what makes the sound and returns what did before.
    pub fn set_callback(
        &mut self,
        mut callback: Option<Box<dyn AudioCallback>>,
    ) -> Option<Box<dyn AudioCallback>> {
        if let (Some(callback), Some(active)) = (&mut callback, &self.active) {
            callback.prepare(&active.info);
        }
        let before = std::mem::replace(&mut *self.shared.callback(), callback);
        self.shared.allow_callback();
        before
    }

    /// Starts the chosen devices.
    pub fn start(&mut self) -> Result<&StreamInfo, DeviceError> {
        self.is_on = true;
        self.active = None;
        self.shared.is_lost.store(false, Ordering::Relaxed);
        let watched = self.watcher.as_ref().map(|watcher| &watcher.system);
        if watched != Some(&self.settings.system) {
            self.watcher = Watcher::start(self.settings.system.clone());
        }
        let active = self.open()?;
        Ok(&self.active.insert(active).info)
    }

    pub fn stop(&mut self) {
        self.is_on = false;
        self.active = None;
        self.watcher = None;
    }

    /// Changes the settings, and starts the audio again if it runs. When the new settings do not
    /// work, the old ones stay.
    pub fn change(&mut self, settings: AudioSettings) -> Result<(), DeviceError> {
        let before = std::mem::replace(&mut self.settings, settings);
        if !self.is_on {
            return Ok(());
        }
        let result = self.start().map(|_| ());
        if result.is_err() {
            self.settings = before;
            self.start()?;
        }
        result
    }

    /// The part of the time that the callback needs. Above 1 the sound breaks up.
    pub fn load(&self) -> f32 {
        self.shared.load.load()
    }

    /// How often audio was lost since the manager was made.
    pub fn dropouts(&self) -> u64 {
        self.shared.drops.load(Ordering::Relaxed)
    }

    /// Follows changes of the devices and reports them.
    pub fn poll(&mut self) -> Vec<DeviceEvent> {
        let mut events = Vec::new();
        if !self.is_on {
            return events;
        }
        let list = self.watcher.as_ref().and_then(|watcher| watcher.latest());
        let mut must_restart = self.shared.is_lost.swap(false, Ordering::Acquire);
        if let Some(list) = list {
            events.push(DeviceEvent::ListChanged);
            must_restart |= match &self.active {
                None => true,
                Some(active) => {
                    list.wants(&self.settings.output, &active.output, &list.output)
                        || list.wants(&self.settings.input, &active.input, &list.input)
                }
            };
        }
        if must_restart {
            events.push(match self.start() {
                Ok(info) => DeviceEvent::Restarted(info.clone()),
                Err(error) => DeviceEvent::Stopped(error.to_string()),
            });
        }
        events
    }

    fn open(&self) -> Result<Active, DeviceError> {
        let settings = &self.settings;
        let host = host(settings.system.as_deref())?;
        let output = choose(
            &host,
            &settings.output,
            host.default_output_device(),
            "output",
        )?;
        let input = match choose(&host, &settings.input, host.default_input_device(), "input") {
            Err(_) if output.is_some() => None,
            input => input?,
        };
        let output = output
            .map(|device| Plan::output(device, settings))
            .transpose()?;
        let rate = output.as_ref().map(|plan| plan.config.sample_rate);
        let input = input
            .map(|device| Plan::input(device, settings, rate))
            .transpose()?;
        let main = output.as_ref().or(input.as_ref());
        let main = main.ok_or(DeviceError::NothingChosen)?;
        let max_frames = match main.config.buffer_size {
            BufferSize::Fixed(frames) => frames,
            BufferSize::Default => USUAL_BLOCK,
        } as usize;
        let info = StreamInfo {
            sample_rate: f64::from(main.config.sample_rate),
            max_frames,
            inputs: input.as_ref().map_or(0, |plan| plan.config.channels.into()),
            outputs: output
                .as_ref()
                .map_or(0, |plan| plan.config.channels.into()),
            input_name: input.as_ref().map(|plan| name_of(&plan.device)),
            output_name: output.as_ref().map(|plan| name_of(&plan.device)),
            workgroup: crate::workgroup::of(&main.device),
        };
        if let Some(callback) = &mut *self.shared.callback() {
            callback.prepare(&info);
        }
        self.shared.allow_callback();
        let mut engine = Engine {
            shared: Arc::clone(&self.shared),
            bridge: None,
            input: AudioBuffer::new(info.inputs, max_frames),
            output: AudioBuffer::new(info.outputs, max_frames),
            sample_rate: info.sample_rate,
        };
        let ids = [&output, &input].map(|plan| plan.as_ref().and_then(|plan| id_of(&plan.device)));
        let mut streams = Vec::new();
        match (output, input) {
            (Some(output), Some(input)) => {
                let setup = BridgeSetup {
                    input_rate: input.config.sample_rate,
                    output_rate: output.config.sample_rate,
                    channels: input.config.channels.into(),
                    input_frames: match input.config.buffer_size {
                        BufferSize::Fixed(frames) => frames as usize,
                        BufferSize::Default => input.config.sample_rate as usize / 100,
                    },
                    output_frames: max_frames,
                    has_one_clock: has_one_clock(&output.device, &input.device),
                };
                let (to, from) = bridge(&setup, &self.shared.drops)
                    .map_err(|_| DeviceError::Format(name_of(&input.device)))?;
                engine.bridge = Some(from);
                streams.push(input.record(&self.shared, Recorder::Bridge(to))?);
                streams.push(output.play(engine)?);
            }
            (Some(output), None) => streams.push(output.play(engine)?),
            (None, Some(input)) => {
                streams.push(input.record(&self.shared, Recorder::Engine(Box::new(engine)))?);
            }
            (None, None) => {}
        }
        for stream in &streams {
            stream.play()?;
        }
        let [output, input] = ids;
        Ok(Active {
            info,
            output,
            input,
            _streams: streams,
        })
    }
}

fn choose(
    host: &Host,
    choice: &DeviceChoice,
    default: Option<Device>,
    kind: &'static str,
) -> Result<Option<Device>, DeviceError> {
    let wanted = match choice {
        DeviceChoice::Off => return Ok(None),
        DeviceChoice::Default => None,
        DeviceChoice::Device { id, .. } => id
            .parse()
            .ok()
            .and_then(|id| host.device_by_id(&id))
            .filter(|device| match kind {
                "input" => device.supports_input(),
                _ => device.supports_output(),
            }),
    };
    let device = wanted.or(default);
    device.map(Some).ok_or(DeviceError::Missing(kind))
}

/// Whether both devices are parts of one interface, which has one clock.
fn has_one_clock(output: &Device, input: &Device) -> bool {
    if id_of(output) == id_of(input) {
        return true;
    }
    let address = |device: &Device| {
        let about = device.description().ok()?;
        about.address().map(str::to_owned)
    };
    address(output).is_some_and(|output| Some(output) == address(input))
}

/// A device with the format that it will use.
struct Plan {
    device: Device,
    config: StreamConfig,
    format: SampleFormat,
}

enum Recorder {
    Bridge(BridgeInput),
    Engine(Box<Engine>),
}

impl Recorder {
    fn record(&mut self, interleaved: &[f32]) {
        match self {
            Self::Bridge(bridge) => bridge.push(interleaved),
            Self::Engine(engine) => engine.hear(interleaved),
        }
    }
}

/// The formats that SYRUP uses, best first.
const FORMATS: [SampleFormat; 7] = [
    SampleFormat::F32,
    SampleFormat::I32,
    SampleFormat::I24,
    SampleFormat::F64,
    SampleFormat::I16,
    SampleFormat::U16,
    SampleFormat::U8,
];

macro_rules! with_format {
    ($format:expr, $sample:ident => $run:expr) => {
        match $format {
            SampleFormat::F32 => {
                type $sample = f32;
                $run
            }
            SampleFormat::I32 => {
                type $sample = i32;
                $run
            }
            SampleFormat::I24 => {
                type $sample = cpal::I24;
                $run
            }
            SampleFormat::F64 => {
                type $sample = f64;
                $run
            }
            SampleFormat::I16 => {
                type $sample = i16;
                $run
            }
            SampleFormat::U16 => {
                type $sample = u16;
                $run
            }
            _ => {
                type $sample = u8;
                $run
            }
        }
    };
}

impl Plan {
    fn output(device: Device, settings: &AudioSettings) -> Result<Self, DeviceError> {
        let default = device.default_output_config()?;
        let ranges = device.supported_output_configs()?.collect();
        let channels = settings.output_channels.unwrap_or(default.channels());
        let rate = settings.sample_rate.unwrap_or(default.sample_rate());
        let rates = [rate, default.sample_rate()];
        Self::new(device, ranges, channels, &rates, settings.buffer_frames)
    }

    /// The rate of the output comes first, so that little has to be resampled.
    fn input(
        device: Device,
        settings: &AudioSettings,
        rate: Option<u32>,
    ) -> Result<Self, DeviceError> {
        let default = device.default_input_config()?;
        let ranges = device.supported_input_configs()?.collect();
        let channels = settings.input_channels.unwrap_or(default.channels());
        let rate = rate.or(settings.sample_rate);
        let rates = [rate.unwrap_or(default.sample_rate()), default.sample_rate()];
        Self::new(device, ranges, channels, &rates, settings.buffer_frames)
    }

    fn new(
        device: Device,
        ranges: Vec<SupportedStreamConfigRange>,
        channels: u16,
        rates: &[u32],
        frames: Option<u32>,
    ) -> Result<Self, DeviceError> {
        let rank = |range: &SupportedStreamConfigRange| {
            let format = FORMATS
                .iter()
                .position(|format| *format == range.sample_format())?;
            let missing = channels.saturating_sub(range.channels());
            let extra = range.channels().saturating_sub(channels);
            Some((missing, extra, format))
        };
        let best = rates.iter().find_map(|rate| {
            let able = ranges.iter().filter(|range| range.contains_rate(*rate));
            let ranked = able.filter_map(|range| Some((rank(range)?, range)));
            let (_, range) = ranked.min_by_key(|(rank, _)| *rank)?;
            Some((*rate, range))
        });
        let Some((sample_rate, range)) = best else {
            return Err(DeviceError::Format(name_of(&device)));
        };
        let buffer_size = match (frames, range.buffer_size()) {
            (Some(frames), SupportedBufferSize::Range { min, max }) => {
                BufferSize::Fixed(frames.clamp(*min, (*max).max(*min)).min(MOST_BLOCK))
            }
            (Some(frames), SupportedBufferSize::Unknown) => {
                BufferSize::Fixed(frames.min(MOST_BLOCK))
            }
            (None, _) => BufferSize::Default,
        };
        Ok(Self {
            config: StreamConfig {
                channels: range.channels(),
                sample_rate,
                buffer_size,
            },
            format: range.sample_format(),
            device,
        })
    }

    fn play(&self, engine: Engine) -> Result<Stream, DeviceError> {
        fn build<T: SizedSample + FromSample<f32>>(
            plan: &Plan,
            mut engine: Engine,
        ) -> Result<Stream, cpal::Error> {
            let shared = Arc::clone(&engine.shared);
            plan.device.build_output_stream(
                plan.config,
                move |data: &mut [T], _: &cpal::OutputCallbackInfo| engine.play(data),
                move |error| shared.heard(&error),
                None,
            )
        }
        Ok(with_format!(self.format, T => build::<T>(self, engine))?)
    }

    fn record(&self, shared: &Arc<Shared>, recorder: Recorder) -> Result<Stream, DeviceError> {
        fn build<T: SizedSample>(
            plan: &Plan,
            shared: Arc<Shared>,
            mut recorder: Recorder,
        ) -> Result<Stream, cpal::Error>
        where
            f32: FromSample<T>,
        {
            let channels = usize::from(plan.config.channels);
            let mut samples = vec![0.0_f32; MOST_BLOCK as usize * channels];
            plan.device.build_input_stream(
                plan.config,
                move |data: &[T], _: &cpal::InputCallbackInfo| {
                    for part in data.chunks(samples.len()) {
                        let samples = &mut samples[..part.len()];
                        for (to, from) in samples.iter_mut().zip(part) {
                            *to = f32::from_sample(*from);
                        }
                        recorder.record(samples);
                    }
                },
                move |error| shared.heard(&error),
                None,
            )
        }
        let shared = Arc::clone(shared);
        Ok(with_format!(self.format, T => build::<T>(self, shared, recorder))?)
    }
}

/// The devices at one moment.
#[derive(Clone, Default, PartialEq)]
struct Snapshot {
    devices: Vec<String>,
    output: Option<String>,
    input: Option<String>,
}

impl Snapshot {
    fn of(system: Option<&str>) -> Option<Self> {
        let host = host(system).ok()?;
        let mut devices: Vec<String> = host
            .devices()
            .ok()?
            .filter_map(|device| id_of(&device))
            .collect();
        devices.sort_unstable();
        devices.dedup();
        Some(Self {
            devices,
            output: host
                .default_output_device()
                .and_then(|device| id_of(&device)),
            input: host
                .default_input_device()
                .and_then(|device| id_of(&device)),
        })
    }

    /// Whether another device than `active` should run now.
    fn wants(
        &self,
        choice: &DeviceChoice,
        active: &Option<String>,
        default: &Option<String>,
    ) -> bool {
        match choice {
            DeviceChoice::Device { id, .. } if self.devices.contains(id) => {
                active.as_ref() != Some(id)
            }
            DeviceChoice::Off => false,
            _ => default.is_some() && active != default,
        }
    }
}

/// Looks for new and missing devices on its own thread, because some systems are slow to answer.
struct Watcher {
    system: Option<String>,
    found: Receiver<Snapshot>,
    _stop: Sender<()>,
}

impl Watcher {
    fn start(system: Option<String>) -> Option<Self> {
        if system.as_deref() == Some("ASIO") {
            return None;
        }
        let (stop, stopped) = channel::<()>();
        let (send, found) = mpsc::channel();
        let watched = system.clone();
        thread::Builder::new()
            .name("audio device watcher".to_owned())
            .spawn(move || {
                let mut last = Snapshot::of(watched.as_deref());
                while stopped.recv_timeout(WATCH_INTERVAL) == Err(RecvTimeoutError::Timeout) {
                    let now = Snapshot::of(watched.as_deref());
                    if now != last {
                        if now.clone().is_some_and(|now| send.send(now).is_err()) {
                            return;
                        }
                        last = now;
                    }
                }
            })
            .ok()?;
        Some(Self {
            system,
            found,
            _stop: stop,
        })
    }

    fn latest(&self) -> Option<Snapshot> {
        self.found.try_iter().last()
    }
}
