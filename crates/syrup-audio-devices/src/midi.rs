use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use midir::{Ignore, MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use syrup_audio_basics::midi::{EventBuffer, MidiMessage, SysexCollector, Ump};
use syrup_core::json::{Value, json};
use syrup_events::HighResolutionTimer;
use syrup_rt::SharedQueue;

use crate::DeviceError;

const CLIENT: &str = "SYRUP";
const QUEUE: usize = 4096;
const MOST_SYSEX: usize = 1 << 16;
const WATCH_INTERVAL: Duration = Duration::from_secs(2);

/// A keyboard, a sound module or another program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MidiPort {
    pub id: String,
    pub name: String,
}

fn failed(error: impl std::fmt::Display) -> DeviceError {
    DeviceError::Midi(error.to_string())
}

fn client_in() -> Result<MidiInput, DeviceError> {
    let mut client = MidiInput::new(CLIENT).map_err(failed)?;
    client.ignore(Ignore::ActiveSense);
    Ok(client)
}

fn client_out() -> Result<MidiOutput, DeviceError> {
    MidiOutput::new(CLIENT).map_err(failed)
}

/// The ports that notes can come from.
pub fn midi_inputs() -> Result<Vec<MidiPort>, DeviceError> {
    let client = client_in()?;
    let port = |port: &midir::MidiInputPort| {
        Some(MidiPort {
            id: port.id(),
            name: client.port_name(port).ok()?,
        })
    };
    Ok(client.ports().iter().filter_map(port).collect())
}

/// The ports that notes can go to.
pub fn midi_outputs() -> Result<Vec<MidiPort>, DeviceError> {
    let client = client_out()?;
    let port = |port: &midir::MidiOutputPort| {
        Some(MidiPort {
            id: port.id(),
            name: client.port_name(port).ok()?,
        })
    };
    Ok(client.ports().iter().filter_map(port).collect())
}

/// The ports that the user chose.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MidiSettings {
    /// `None` listens to every port, also those that are plugged in later.
    pub inputs: Option<Vec<MidiPort>>,
    pub output: Option<MidiPort>,
}

impl MidiPort {
    fn to_json(&self) -> Value {
        json!({ "id": self.id, "name": self.name })
    }

    fn from_json(value: &Value) -> Option<Self> {
        let text = |name: &str| Some(value.get(name)?.as_str()?.to_owned());
        Some(Self {
            id: text("id")?,
            name: text("name")?,
        })
    }

    /// The same port in a list. Some systems give a port a new id when it returns, so the name
    /// counts too.
    fn find<'a>(&self, list: &'a [Self]) -> Option<&'a Self> {
        let by_id = list.iter().find(|port| port.id == self.id);
        by_id.or_else(|| list.iter().find(|port| port.name == self.name))
    }
}

impl MidiSettings {
    pub fn to_json(&self) -> Value {
        let inputs = self.inputs.as_ref();
        json!({
            "inputs": inputs.map(|all| all.iter().map(MidiPort::to_json).collect::<Vec<_>>()),
            "output": self.output.as_ref().map(MidiPort::to_json),
        })
    }

    /// Reads saved settings. Parts that are missing or damaged get their defaults.
    pub fn from_json(value: &Value) -> Self {
        let inputs = value.get("inputs").and_then(Value::as_array);
        Self {
            inputs: inputs.map(|all| all.iter().filter_map(MidiPort::from_json).collect()),
            output: value.get("output").and_then(MidiPort::from_json),
        }
    }
}

type Timed = (Instant, Ump);

/// Gives the notes of all open ports to the audio thread.
#[derive(Clone)]
pub struct MidiReceiver(SharedQueue<Timed>);

impl std::fmt::Debug for MidiReceiver {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_tuple("MidiReceiver").finish()
    }
}

impl MidiReceiver {
    /// Adds the notes that came since the last block. Each keeps its distance to the others, so
    /// the timing does not depend on the block size. Call this on the audio thread.
    pub fn collect(&self, events: &mut EventBuffer, frames: usize, sample_rate: f64) {
        let now = Instant::now();
        let last = frames.saturating_sub(1);
        for _ in 0..self.0.len() {
            let Some((time, packet)) = self.0.pop() else {
                return;
            };
            let age = now.saturating_duration_since(time).as_secs_f64() * sample_rate;
            let frame = (frames as f64 - age).max(0.0) as usize;
            events.push(frame.min(last) as u32, packet);
        }
    }

    /// Adds a note as if it came from a keyboard, for example from keys on the screen.
    pub fn play(&self, packet: Ump) -> bool {
        self.0.push((Instant::now(), packet)).is_ok()
    }

    fn receive(&self, bytes: &[u8]) {
        let now = Instant::now();
        if bytes.first() == Some(&0xF0) {
            for packet in Ump::sysex(0, bytes) {
                let _ = self.0.push((now, packet));
            }
        } else if let Some(message) = MidiMessage::from_bytes(bytes) {
            let _ = self.0.push((now, Ump::from_midi1(0, message)));
        }
    }
}

/// Sends notes from the audio thread to the chosen port.
#[derive(Clone)]
pub struct MidiSender(SharedQueue<Timed>);

impl std::fmt::Debug for MidiSender {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_tuple("MidiSender").finish()
    }
}

impl MidiSender {
    /// Sends the notes of a part of the block that starts now, `start` frames into it. Call this on
    /// the audio thread.
    pub fn send(&self, events: &EventBuffer, start: u32, sample_rate: f64) {
        let now = Instant::now();
        for event in events.events() {
            let delay = Duration::from_secs_f64(f64::from(start + event.frame) / sample_rate);
            let _ = self.0.push((now + delay, event.packet));
        }
    }
}

/// Opens the ports that the user chose, and opens them again after they were unplugged.
///
/// Call [`MidiManager::poll`] a few times each second from a timer.
pub struct MidiManager {
    settings: MidiSettings,
    receiver: MidiReceiver,
    sender: MidiSender,
    inputs: Vec<(MidiPort, MidiInputConnection<()>)>,
    output: Option<(MidiPort, Outlet)>,
    #[cfg(not(windows))]
    virtual_ports: Vec<(MidiInputConnection<()>, Outlet)>,
    watcher: Option<Watcher>,
}

impl std::fmt::Debug for MidiManager {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MidiManager")
            .field("settings", &self.settings)
            .field("inputs", &self.open_inputs().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl MidiManager {
    /// Opens the chosen ports that are there now.
    pub fn new(settings: MidiSettings) -> Self {
        let mut manager = Self {
            settings,
            receiver: MidiReceiver(SharedQueue::new(QUEUE)),
            sender: MidiSender(SharedQueue::new(QUEUE)),
            inputs: Vec::new(),
            output: None,
            #[cfg(not(windows))]
            virtual_ports: Vec::new(),
            watcher: Watcher::start(),
        };
        manager.refresh(&Ports::now());
        manager
    }

    pub fn settings(&self) -> &MidiSettings {
        &self.settings
    }

    pub fn change(&mut self, settings: MidiSettings) {
        self.settings = settings;
        self.refresh(&Ports::now());
    }

    pub fn receiver(&self) -> MidiReceiver {
        self.receiver.clone()
    }

    pub fn sender(&self) -> MidiSender {
        self.sender.clone()
    }

    pub fn open_inputs(&self) -> impl Iterator<Item = &MidiPort> {
        self.inputs.iter().map(|(port, _)| port)
    }

    pub fn open_output(&self) -> Option<&MidiPort> {
        self.output.as_ref().map(|(port, _)| port)
    }

    /// Opens ports that were plugged in. Returns `true` when the list of ports changed.
    pub fn poll(&mut self) -> bool {
        let found = self.watcher.as_ref().and_then(|watcher| watcher.latest());
        if let Some(ports) = &found {
            self.refresh(ports);
        }
        found.is_some()
    }

    /// Makes ports that other programs can connect to, one in each direction. Windows has none.
    pub fn create_virtual_ports(&mut self, name: &str) -> Result<(), DeviceError> {
        #[cfg(windows)]
        {
            let _ = name;
            Err(DeviceError::NoVirtualPorts)
        }
        #[cfg(not(windows))]
        {
            use midir::ext::{VirtualInput, VirtualOutput};
            let receiver = self.receiver.clone();
            let input = client_in()?
                .create_virtual(name, move |_, bytes, ()| receiver.receive(bytes), ())
                .map_err(failed)?;
            let output = client_out()?.create_virtual(name).map_err(failed)?;
            let output = Outlet::new(output, self.sender.clone())?;
            self.virtual_ports.push((input, output));
            Ok(())
        }
    }

    fn refresh(&mut self, ports: &Ports) {
        let wanted: Vec<MidiPort> = match &self.settings.inputs {
            None => ports.inputs.clone(),
            Some(chosen) => {
                let found = chosen.iter().filter_map(|port| port.find(&ports.inputs));
                found.cloned().collect()
            }
        };
        self.inputs.retain(|(port, _)| wanted.contains(port));
        for port in wanted {
            if self.open_inputs().any(|open| *open == port) {
                continue;
            }
            match self.listen(&port) {
                Ok(connection) => self.inputs.push((port, connection)),
                Err(error) => eprintln!("SYRUP cannot open {:?}: {error}", port.name),
            }
        }
        let output = self.settings.output.as_ref();
        let output = output.and_then(|port| port.find(&ports.outputs)).cloned();
        if self.open_output() != output.as_ref() {
            self.output = None;
            self.output = output.and_then(|port| match self.speak(&port) {
                Ok(outlet) => Some((port, outlet)),
                Err(error) => {
                    eprintln!("SYRUP cannot open {:?}: {error}", port.name);
                    None
                }
            });
        }
    }

    fn listen(&self, port: &MidiPort) -> Result<MidiInputConnection<()>, DeviceError> {
        let client = client_in()?;
        let found = client.find_port_by_id(&port.id);
        let found = found.ok_or(DeviceError::Missing("MIDI input"))?;
        let receiver = self.receiver.clone();
        client
            .connect(
                &found,
                CLIENT,
                move |_, bytes, ()| receiver.receive(bytes),
                (),
            )
            .map_err(failed)
    }

    fn speak(&self, port: &MidiPort) -> Result<Outlet, DeviceError> {
        let client = client_out()?;
        let found = client.find_port_by_id(&port.id);
        let found = found.ok_or(DeviceError::Missing("MIDI output"))?;
        let connection = client.connect(&found, CLIENT).map_err(failed)?;
        Outlet::new(connection, self.sender.clone())
    }
}

/// Sends queued notes at their times.
struct Outlet {
    _timer: HighResolutionTimer,
    connection: Arc<Mutex<MidiOutputConnection>>,
}

impl Outlet {
    fn new(connection: MidiOutputConnection, sender: MidiSender) -> Result<Self, DeviceError> {
        let connection = Arc::new(Mutex::new(connection));
        let shared = Arc::clone(&connection);
        let mut sysex = SysexCollector::with_capacity(MOST_SYSEX);
        let mut next: Option<Timed> = None;
        let timer = HighResolutionTimer::start(Duration::from_millis(1), move || {
            let mut connection = shared.lock().unwrap_or_else(PoisonError::into_inner);
            while let Some((time, packet)) = next.or_else(|| sender.0.pop()) {
                if time > Instant::now() {
                    next = Some((time, packet));
                    return;
                }
                next = None;
                if let Some(message) = packet.to_midi1() {
                    let (bytes, length) = message.to_bytes();
                    let _ = connection.send(&bytes[..length]);
                } else if let Some(bytes) = sysex.push(&packet) {
                    let _ = connection.send(bytes);
                    sysex.clear();
                }
            }
        })
        .map_err(failed)?;
        Ok(Self {
            _timer: timer,
            connection,
        })
    }
}

impl Drop for Outlet {
    fn drop(&mut self) {
        let mut connection = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for channel in 0..16 {
            let _ = connection.send(&[0xB0 | channel, 123, 0]);
        }
    }
}

#[derive(Clone, Default, PartialEq)]
struct Ports {
    inputs: Vec<MidiPort>,
    outputs: Vec<MidiPort>,
}

impl Ports {
    fn now() -> Self {
        Self {
            inputs: midi_inputs().unwrap_or_default(),
            outputs: midi_outputs().unwrap_or_default(),
        }
    }
}

struct Watcher {
    found: Receiver<Ports>,
    _stop: Sender<()>,
}

impl Watcher {
    fn start() -> Option<Self> {
        let (stop, stopped) = channel::<()>();
        let (send, found) = channel();
        thread::Builder::new()
            .name("MIDI port watcher".to_owned())
            .spawn(move || {
                let mut last = Ports::now();
                while stopped.recv_timeout(WATCH_INTERVAL) == Err(RecvTimeoutError::Timeout) {
                    let now = Ports::now();
                    if now != last {
                        if send.send(now.clone()).is_err() {
                            return;
                        }
                        last = now;
                    }
                }
            })
            .ok()?;
        Some(Self { found, _stop: stop })
    }

    fn latest(&self) -> Option<Ports> {
        self.found.try_iter().last()
    }
}
