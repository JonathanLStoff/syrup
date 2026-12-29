use std::cell::{Cell, Ref, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use syrup_audio_devices::{
    AudioCallback, AudioDeviceManager, AudioSettings, DeviceChoice, DeviceError, DeviceEvent,
    DeviceInfo, MidiManager, MidiPort, MidiReceiver, MidiSettings, inputs, midi_inputs,
    midi_outputs, outputs, systems,
};
use syrup_gui_basics::{
    Align, Choice, ComboBox, Component, ComponentId, Context, Event, Handle, Item, Label, Number,
    Panel, Toggle, Track,
};

const POLL: Duration = Duration::from_millis(250);

/// The audio and MIDI devices of an app. Clones belong to the same devices.
#[derive(Clone, Debug)]
pub struct Devices(Rc<State>);

#[derive(Debug)]
struct State {
    audio: RefCell<AudioDeviceManager>,
    midi: RefCell<MidiManager>,
    error: RefCell<Option<String>>,
    /// Goes up whenever a list or a setting is different.
    version: Cell<u64>,
    last_poll: Cell<Option<Instant>>,
}

impl Devices {
    /// Audio starts with [`Devices::start`].
    pub fn new(audio: AudioSettings, midi: MidiSettings) -> Self {
        Self(Rc::new(State {
            audio: RefCell::new(AudioDeviceManager::new(audio)),
            midi: RefCell::new(MidiManager::new(midi)),
            error: RefCell::new(None),
            version: Cell::new(0),
            last_poll: Cell::new(None),
        }))
    }

    fn changed(&self, error: Option<String>) {
        *self.0.error.borrow_mut() = error;
        self.0.version.set(self.0.version.get() + 1);
    }

    /// Changes what makes the sound, and starts the devices.
    pub fn start(&self, callback: impl AudioCallback + 'static) -> Result<(), DeviceError> {
        let mut audio = self.0.audio.borrow_mut();
        audio.set_callback(Some(Box::new(callback)));
        let result = audio.start().map(|_| ());
        self.changed(result.as_ref().err().map(ToString::to_string));
        result
    }

    pub fn stop(&self) {
        self.0.audio.borrow_mut().stop();
        self.changed(None);
    }

    pub fn audio(&self) -> Ref<'_, AudioDeviceManager> {
        self.0.audio.borrow()
    }

    pub fn midi(&self) -> Ref<'_, MidiManager> {
        self.0.midi.borrow()
    }

    /// Gives the notes of all MIDI inputs to the audio thread.
    pub fn notes(&self) -> MidiReceiver {
        self.0.midi.borrow().receiver()
    }

    /// Changes the audio settings. The old ones stay when the new ones do not work.
    pub fn change_audio(&self, settings: AudioSettings) -> Result<(), DeviceError> {
        let result = self.0.audio.borrow_mut().change(settings);
        self.changed(result.as_ref().err().map(ToString::to_string));
        result
    }

    pub fn change_midi(&self, settings: MidiSettings) {
        self.0.midi.borrow_mut().change(settings);
        self.0.version.set(self.0.version.get() + 1);
    }

    /// Why no audio runs, or why the last settings did not work.
    pub fn error(&self) -> Option<String> {
        self.0.error.borrow().clone()
    }

    /// Follows devices that come and go. An [`AudioApp`] and a [`DeviceSelector`] do this already.
    /// Other apps call it from a timer. Calls that come too often do nothing.
    pub fn poll(&self) {
        let now = Instant::now();
        let last = self.0.last_poll.get();
        if last.is_some_and(|last| now - last < POLL) {
            return;
        }
        self.0.last_poll.set(Some(now));
        let events = self.0.audio.borrow_mut().poll();
        if self.0.midi.borrow_mut().poll() {
            self.0.version.set(self.0.version.get() + 1);
        }
        if let Some(last) = events.last() {
            let error = match last {
                DeviceEvent::Stopped(error) => Some(error.clone()),
                _ => None,
            };
            self.changed(error);
        }
    }
}

/// The root of an app that makes sound. It starts the devices when its window opens and stops them
/// when it closes.
#[derive(Debug)]
pub struct AudioApp<C, T> {
    devices: Devices,
    parts: Option<(C, T)>,
    content: Option<ComponentId>,
}

impl<C: AudioCallback + 'static, T: Component> AudioApp<C, T> {
    /// `callback` makes the sound and `content` fills the window.
    pub fn new(devices: Devices, callback: C, content: T) -> Self {
        Self {
            devices,
            parts: Some((callback, content)),
            content: None,
        }
    }
}

impl<C: AudioCallback + 'static, T: Component> Component for AudioApp<C, T> {
    fn attached(&mut self, context: &mut Context<'_>) {
        if let Some((callback, content)) = self.parts.take() {
            self.content = Some(context.add(content).id());
            let _ = self.devices.start(callback);
        }
        context.set_animated(true);
    }

    fn content(&self) -> Option<ComponentId> {
        self.content
    }

    fn event(&mut self, event: &Event, _context: &mut Context<'_>) -> bool {
        if matches!(event, Event::Frame(_)) {
            self.devices.poll();
        }
        false
    }
}

impl<C, T> Drop for AudioApp<C, T> {
    fn drop(&mut self) {
        self.devices.stop();
    }
}

/// Everything that the selector offers.
#[derive(Clone, Debug, PartialEq)]
struct Offer {
    systems: Vec<String>,
    outputs: Vec<DeviceInfo>,
    inputs: Vec<DeviceInfo>,
    midi_inputs: Vec<MidiPort>,
    midi_outputs: Vec<MidiPort>,
    audio: AudioSettings,
    midi: MidiSettings,
}

impl Offer {
    fn new(devices: &Devices) -> Self {
        let audio = devices.audio().settings().clone();
        let system = audio.system.as_deref();
        Self {
            systems: systems(),
            outputs: outputs(system).unwrap_or_default(),
            inputs: inputs(system).unwrap_or_default(),
            midi_inputs: midi_inputs().unwrap_or_default(),
            midi_outputs: midi_outputs().unwrap_or_default(),
            midi: devices.midi().settings().clone(),
            audio,
        }
    }

    /// The device that sets the sample rates and the sizes of a block.
    fn main(&self) -> Option<&DeviceInfo> {
        let (list, choice) = if self.audio.output == DeviceChoice::Off {
            (&self.inputs, &self.audio.input)
        } else {
            (&self.outputs, &self.audio.output)
        };
        let chosen = list
            .iter()
            .find(|device| matches!(choice, DeviceChoice::Device { id, .. } if *id == device.id));
        chosen.or_else(|| list.iter().find(|device| device.is_default))
    }
}

type Changed = Rc<dyn Fn(&Devices)>;

/// Lets the user choose the audio and MIDI devices.
pub struct DeviceSelector {
    devices: Devices,
    has_input: bool,
    changed: Option<Changed>,
    version: Option<u64>,
    offer: Option<Offer>,
    rows: Option<ComponentId>,
    status: Option<Handle<Label>>,
    since_status: Duration,
}

impl std::fmt::Debug for DeviceSelector {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DeviceSelector")
            .field("offer", &self.offer)
            .finish_non_exhaustive()
    }
}

/// The choices for one kind of audio device: off, the default, all others, and the chosen one
/// when it is not plugged in.
fn device_choices(list: &[DeviceInfo], chosen: &DeviceChoice) -> Vec<(String, DeviceChoice)> {
    let default = list.iter().find(|device| device.is_default);
    let default = default.map_or_else(
        || "System default".to_owned(),
        |device| format!("System default ({})", device.name),
    );
    let mut choices = vec![
        ("Off".to_owned(), DeviceChoice::Off),
        (default, DeviceChoice::Default),
    ];
    choices.extend(list.iter().map(|device| {
        let choice = DeviceChoice::Device {
            id: device.id.clone(),
            name: device.name.clone(),
        };
        (device.name.clone(), choice)
    }));
    if let DeviceChoice::Device { id, name } = chosen
        && !list.iter().any(|device| device.id == *id)
    {
        choices.push((format!("{name} (not connected)"), chosen.clone()));
    }
    choices
}

/// Numbers with the device's own preference in front.
fn number_choices(
    numbers: impl Iterator<Item = u32>,
    chosen: Option<u32>,
    text: impl Fn(u32) -> String,
) -> Vec<(String, Option<u32>)> {
    let mut numbers: Vec<_> = numbers.chain(chosen).collect();
    numbers.sort_unstable();
    numbers.dedup();
    let numbers = numbers.into_iter();
    let first = ("Automatic".to_owned(), None);
    std::iter::once(first)
        .chain(numbers.map(|number| (text(number), Some(number))))
        .collect()
}

impl DeviceSelector {
    pub fn new(devices: Devices) -> Self {
        Self {
            devices,
            has_input: false,
            changed: None,
            version: None,
            offer: None,
            rows: None,
            status: None,
            since_status: Duration::ZERO,
        }
    }

    /// Also offers audio inputs.
    pub fn with_input(mut self) -> Self {
        self.has_input = true;
        self
    }

    /// Runs after the user changed something, for example to save the settings.
    pub fn on_change(mut self, changed: impl Fn(&Devices) + 'static) -> Self {
        self.changed = Some(Rc::new(changed));
        self
    }

    fn row<T: Component>(panel: Panel, name: &str, control: T) -> Panel {
        let label = Label::new(name).weak();
        panel
            .with(label, Item::new().height(28.0).align(Align::Start))
            .with(control, Item::new().min_size(0.0, 28.0))
    }

    /// A row with a menu of settings.
    fn choices<T: Clone + PartialEq + 'static>(
        &self,
        panel: Panel,
        name: &str,
        choices: Vec<(String, T)>,
        chosen: &T,
        change: impl Fn(&Devices, T) + 'static,
    ) -> Panel {
        let place = choices.iter().position(|(_, choice)| choice == chosen);
        let (names, choices): (Vec<_>, Vec<_>) = choices.into_iter().unzip();
        let (devices, changed) = (self.devices.clone(), self.changed.clone());
        let combo_box = ComboBox::new(Choice::new(names, place.unwrap_or(0)).named(name));
        let combo_box = combo_box.on_change(move |index, _| {
            if let Some(choice) = choices.get(index) {
                change(&devices, choice.clone());
                if let Some(changed) = &changed {
                    changed(&devices);
                }
            }
        });
        Self::row(panel, name, combo_box)
    }

    fn audio_rows(&self, mut panel: Panel, offer: &Offer) -> Panel {
        let audio = &offer.audio;
        if offer.systems.len() > 1 {
            let systems = offer.systems.iter().enumerate();
            let systems =
                systems.map(|(index, name)| (name.clone(), (index > 0).then(|| name.clone())));
            panel = self.choices(
                panel,
                "System",
                systems.collect(),
                &audio.system,
                |devices, system| {
                    let _ = devices.change_audio(AudioSettings {
                        system,
                        ..AudioSettings::default()
                    });
                },
            );
        }
        let outputs = device_choices(&offer.outputs, &audio.output);
        panel = self.choices(
            panel,
            "Output",
            outputs,
            &audio.output,
            |devices, output| {
                let before = devices.audio().settings().clone();
                let _ = devices.change_audio(AudioSettings {
                    output,
                    output_channels: None,
                    ..before
                });
            },
        );
        if self.has_input {
            let inputs = device_choices(&offer.inputs, &audio.input);
            panel = self.choices(panel, "Input", inputs, &audio.input, |devices, input| {
                let before = devices.audio().settings().clone();
                let _ = devices.change_audio(AudioSettings {
                    input,
                    input_channels: None,
                    ..before
                });
            });
        }
        let main = offer.main();
        let rates = main.map_or(&[][..], |device| &device.sample_rates);
        let rates = number_choices(rates.iter().copied(), audio.sample_rate, |rate| {
            format!("{} kHz", f64::from(rate) / 1000.0)
        });
        panel = self.choices(
            panel,
            "Sample rate",
            rates,
            &audio.sample_rate,
            |devices, sample_rate| {
                let before = devices.audio().settings().clone();
                let _ = devices.change_audio(AudioSettings {
                    sample_rate,
                    ..before
                });
            },
        );
        let sizes = main.and_then(|device| device.buffer_frames.clone());
        let usual = (4..=13).map(|power| 1 << power);
        let usual = usual.filter(|size| sizes.as_ref().is_some_and(|sizes| sizes.contains(size)));
        let sizes = number_choices(usual, audio.buffer_frames, |size| format!("{size} samples"));
        self.choices(
            panel,
            "Buffer size",
            sizes,
            &audio.buffer_frames,
            |devices, buffer_frames| {
                let before = devices.audio().settings().clone();
                let _ = devices.change_audio(AudioSettings {
                    buffer_frames,
                    ..before
                });
            },
        )
    }

    fn midi_toggle(
        &self,
        name: String,
        is_on: bool,
        change: impl Fn(&Devices, bool) + 'static,
    ) -> Toggle {
        let (devices, changed) = (self.devices.clone(), self.changed.clone());
        let value = Number::new(0.0, 1.0, f64::from(u8::from(is_on))).step(1.0);
        Toggle::new(name, value).on_change(move |is_on, _| {
            change(&devices, is_on);
            if let Some(changed) = &changed {
                changed(&devices);
            }
        })
    }

    fn midi_rows(&self, panel: Panel, offer: &Offer) -> Panel {
        let midi = &offer.midi;
        let mut inputs = Panel::column().gap(6.0);
        let all: Vec<_> = offer.midi_inputs.clone();
        let listed = all.clone();
        let every = self.midi_toggle(
            "All, also new ones".to_owned(),
            midi.inputs.is_none(),
            move |devices, is_on| {
                let before = devices.midi().settings().clone();
                devices.change_midi(MidiSettings {
                    inputs: (!is_on).then(|| listed.clone()),
                    ..before
                });
            },
        );
        inputs = inputs.with(every, Item::new());
        if let Some(chosen) = &midi.inputs {
            let missing = chosen.iter().filter(|port| !all.contains(port));
            for port in all.iter().chain(missing) {
                let port = port.clone();
                let toggle = self.midi_toggle(
                    port.name.clone(),
                    chosen.contains(&port),
                    move |devices, is_on| {
                        let mut settings = devices.midi().settings().clone();
                        let inputs = settings.inputs.get_or_insert_default();
                        inputs.retain(|other| *other != port);
                        if is_on {
                            inputs.push(port.clone());
                        }
                        devices.change_midi(settings);
                    },
                );
                inputs = inputs.with(toggle, Item::new());
            }
        }
        let panel = Self::row(panel, "MIDI inputs", inputs);
        let ports = offer.midi_outputs.iter();
        let mut outputs: Vec<_> = std::iter::once(("Off".to_owned(), None))
            .chain(ports.map(|port| (port.name.clone(), Some(port.clone()))))
            .collect();
        if let Some(port) = &midi.output
            && !offer.midi_outputs.contains(port)
        {
            let name = format!("{} (not connected)", port.name);
            outputs.push((name, Some(port.clone())));
        }
        self.choices(
            panel,
            "MIDI output",
            outputs,
            &midi.output,
            |devices, output| {
                let before = devices.midi().settings().clone();
                devices.change_midi(MidiSettings { output, ..before });
            },
        )
    }

    fn status(&self) -> String {
        if let Some(error) = self.devices.error() {
            return error;
        }
        let audio = self.devices.audio();
        let Some(info) = audio.info() else {
            return "Audio is off.".to_owned();
        };
        let load = (audio.load() * 100.0).round();
        let dropouts = match audio.dropouts() {
            0 => String::new(),
            1 => ", 1 dropout".to_owned(),
            count => format!(", {count} dropouts"),
        };
        let rate = info.sample_rate / 1000.0;
        format!("Running at {rate} kHz, {load} % load{dropouts}")
    }

    /// Makes the rows again when the devices or the settings are different.
    fn refresh(&mut self, context: &mut Context<'_>) {
        let version = self.devices.0.version.get();
        if self.version == Some(version) {
            return;
        }
        self.version = Some(version);
        let offer = Offer::new(&self.devices);
        if self.offer.as_ref() == Some(&offer) {
            return;
        }
        let focus = self.focused_row(context);
        if let Some(rows) = self.rows.take() {
            context.tree.remove(rows);
        }
        let columns = [Track::Points(110.0), Track::Share(1.0)];
        let rows = Panel::grid(&columns).gaps(12.0, 8.0);
        let rows = self.midi_rows(self.audio_rows(rows, &offer), &offer);
        let status = Label::new(self.status()).weak();
        let panel = Panel::column().gap(12.0).with(rows, Item::new());
        let panel = context.add(panel.with(status, Item::new()));
        self.rows = Some(panel.id());
        if let [rows, status] = *context.tree.children(panel) {
            self.status = Some(Handle::new(status));
            let target = focus.and_then(|index| context.tree.children(rows).get(index).copied());
            if target.is_some() {
                context.tree.set_focus(target);
            }
        }
        self.offer = Some(offer);
        context.tree.place(context.id());
        context.size_changed();
    }

    /// Which control has the keyboard, so that it stays there when the rows are made again.
    fn focused_row(&self, context: &Context<'_>) -> Option<usize> {
        let focus = context.tree.focus()?;
        let rows = *context.tree.children(self.rows?).first()?;
        let rows = context.tree.children(rows);
        rows.iter().position(|row| *row == focus)
    }
}

impl Component for DeviceSelector {
    fn attached(&mut self, context: &mut Context<'_>) {
        self.refresh(context);
        context.set_animated(true);
    }

    fn content(&self) -> Option<ComponentId> {
        self.rows
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        if let Event::Frame(elapsed) = event {
            self.devices.poll();
            self.refresh(context);
            self.since_status += *elapsed;
            if self.since_status >= POLL * 2 {
                self.since_status = Duration::ZERO;
                let status = self.status();
                if let Some(label) = self.status {
                    context.tree.update(label, |label, context| {
                        if label.text() != status {
                            label.set_text(status, context);
                        }
                    });
                }
            }
        }
        false
    }
}
