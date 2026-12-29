use std::path::PathBuf;

use syrup_audio_devices::{
    AudioDeviceManager, AudioSettings, DeviceInfo, MidiManager, MidiPort, MidiSettings, inputs,
    midi_inputs, midi_outputs, outputs, systems,
};
use syrup_core::files::write_atomic;
use syrup_core::json::{Limits, Value, json, parse, to_text};

use crate::PlayerProblem;

/// The devices of the app and the file that remembers them.
pub(super) struct Devices {
    pub(super) audio: AudioDeviceManager,
    pub(super) midi: MidiManager,
    pub(super) problem: PlayerProblem,
    pub(super) wants_input: bool,
    file: PathBuf,
    /// Why the last settings did not work.
    pub(super) error: Option<String>,
}

fn describe(devices: Vec<DeviceInfo>) -> Vec<Value> {
    let describe = |device: DeviceInfo| {
        json!({
            "id": device.id,
            "name": device.name,
            "sampleRates": device.sample_rates,
            "bufferFrames": device.buffer_frames.map(|sizes| [*sizes.start(), *sizes.end()]),
            "isDefault": device.is_default,
        })
    };
    devices.into_iter().map(describe).collect()
}

fn ports(ports: Vec<MidiPort>) -> Vec<Value> {
    let describe = |port: MidiPort| json!({ "id": port.id, "name": port.name });
    ports.into_iter().map(describe).collect()
}

impl Devices {
    /// Opens the devices from the last time. `is_first` says that there was none.
    pub(super) fn load(file: PathBuf, wants_input: bool) -> (Self, bool) {
        let saved = std::fs::read(&file)
            .ok()
            .and_then(|text| parse(&text, Limits::default()).ok());
        let is_first = saved.is_none();
        let saved = saved.unwrap_or_default();
        let part = |name: &str| saved.get(name).cloned().unwrap_or_default();
        let audio = saved.get("audio").map(AudioSettings::from_json);
        let devices = Self {
            audio: AudioDeviceManager::new(audio.unwrap_or_default()),
            midi: MidiManager::new(MidiSettings::from_json(&part("midi"))),
            problem: PlayerProblem::default(),
            wants_input,
            file,
            error: None,
        };
        (devices, is_first)
    }

    pub(super) fn start(&mut self) {
        self.error = self.audio.start().err().map(|error| error.to_string());
    }

    pub(super) fn save(&self) {
        let text = to_text(&json!({
            "audio": self.audio.settings().to_json(),
            "midi": self.midi.settings().to_json(),
        }));
        if let Err(error) = write_atomic(&self.file, text.as_bytes()) {
            eprintln!("SYRUP could not save the device settings: {error}");
        }
    }

    /// Uses what the settings window sent.
    pub(super) fn change(&mut self, data: &Value) {
        if let Some(audio) = data.get("audio") {
            let result = self.audio.change(AudioSettings::from_json(audio));
            self.error = result.err().map(|error| error.to_string());
        }
        if let Some(midi) = data.get("midi") {
            self.midi.change(MidiSettings::from_json(midi));
        }
        self.save();
    }

    /// Follows devices that come and go. Returns `true` when the settings window is out of date.
    pub(super) fn poll(&mut self) -> bool {
        let events = self.audio.poll();
        if !events.is_empty() {
            self.error = None;
        }
        for event in &events {
            if let syrup_audio_devices::DeviceEvent::Stopped(error) = event {
                self.error = Some(error.clone());
            }
        }
        self.midi.poll() || !events.is_empty()
    }

    /// Everything that the settings window shows.
    pub(super) fn describe(&self) -> Value {
        let settings = self.audio.settings();
        let system = settings.system.as_deref();
        let running = self.audio.info().map(|info| {
            json!({
                "sampleRate": info.sample_rate,
                "input": info.input_name,
                "output": info.output_name,
            })
        });
        json!({
            "systems": systems(),
            "outputs": describe(outputs(system).unwrap_or_default()),
            "inputs": describe(inputs(system).unwrap_or_default()),
            "midiInputs": ports(midi_inputs().unwrap_or_default()),
            "midiOutputs": ports(midi_outputs().unwrap_or_default()),
            "audio": settings.to_json(),
            "midi": self.midi.settings().to_json(),
            "running": running,
            "error": self.error.clone().or_else(|| self.problem.get()),
            "wantsInput": self.wants_input,
        })
    }
}
