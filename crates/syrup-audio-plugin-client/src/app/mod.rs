//! What every shell of an app shares: the plugin, its state and the devices it plays through.

mod devices;
#[cfg(target_os = "ios")]
mod session;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use syrup_audio_processors_headless::{
    Editor, ParamStore, Plugin, PluginDescriptor, PluginError, load_state, save_state,
};
use syrup_core::files::write_atomic;
use syrup_events::Attachment;
use syrup_gui_extra::WebEditor;

use crate::ProcessorPlayer;
use devices::Devices;

const SETTINGS: &[(&str, &[u8])] = &[("index.html", include_bytes!("settings.html"))];

/// A plugin that plays through the devices of this computer. A shell such as
/// [`standalone`](crate::standalone) gives it windows. It belongs to the interface thread.
pub struct App<P> {
    plugin: P,
    descriptor: PluginDescriptor,
    params: ParamStore,
    state_file: PathBuf,
    saved: RefCell<Vec<u8>>,
    devices: Rc<RefCell<Devices>>,
    needs_settings: bool,
    _messages: Attachment,
}

impl<P> std::fmt::Debug for App<P> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("App")
            .field("name", &self.descriptor.name)
            .finish_non_exhaustive()
    }
}

impl<P: Plugin> App<P> {
    /// Starts the plugin with the devices and the state that `folder` keeps from the last time.
    pub fn open(folder: &Path) -> Result<Self, PluginError> {
        let descriptor = P::descriptor();
        let messages = syrup_events::attach()?;
        let params = ParamStore::new(P::params())?;
        let mut plugin = P::new(&params);
        let processor = plugin.processor(&params);
        let state_file = folder.join("state.bin");
        let saved = std::fs::read(&state_file).unwrap_or_default();
        if !saved.is_empty() {
            let result = load_state(&params, &saved)
                .map_err(Into::into)
                .and_then(|extra| plugin.load_extra(extra));
            if let Err(error) = result {
                eprintln!("SYRUP could not load the last state: {error}");
            }
        }
        let wants_input = descriptor.layout.input.channels() > 0;
        let file = folder.join("devices.json");
        let (mut devices, is_first) = Devices::load(file, wants_input);
        let notes = (devices.midi.receiver(), devices.midi.sender());
        let player = ProcessorPlayer::new(processor, &descriptor, &params, notes);
        devices.problem = player.problem();
        devices.audio.set_callback(Some(Box::new(player)));
        devices.start();
        Ok(Self {
            needs_settings: devices.error.is_some() || (is_first && wants_input),
            devices: Rc::new(RefCell::new(devices)),
            saved: RefCell::new(saved),
            _messages: messages,
            state_file,
            plugin,
            descriptor,
            params,
        })
    }

    pub fn descriptor(&self) -> &PluginDescriptor {
        &self.descriptor
    }

    pub fn params(&self) -> &ParamStore {
        &self.params
    }

    /// The plugin's own editor, or one with a control for every parameter.
    pub fn editor(&mut self) -> Option<Box<dyn Editor>> {
        crate::editor::create_editor(&mut self.plugin)
    }

    /// Whether the user should see the settings first, because the devices did not open or the
    /// audio input is still off.
    pub fn needs_settings(&self) -> bool {
        self.needs_settings
    }

    /// The audio and MIDI settings.
    pub fn settings(&self) -> WebEditor {
        let devices = Rc::clone(&self.devices);
        WebEditor::new("SYRUP", "Settings", SETTINGS)
            .size(460, 520)
            .resizable((360, 320), (900, 1200))
            .phone((280, 200))
            .on_message(move |name, data, events| {
                let mut devices = devices.borrow_mut();
                if name == "change" {
                    devices.change(data);
                }
                events.emit("state", devices.describe());
            })
    }

    /// Follows devices that come and go. Call this about twice a second. `settings` is the
    /// settings editor while it is open.
    pub fn poll(&self, settings: Option<&syrup_gui_extra::WebEvents>) {
        let mut devices = self.devices.borrow_mut();
        if self.params.take_restart() {
            devices.start();
        }
        if devices.poll() {
            if let Some(events) = settings {
                events.emit("state", devices.describe());
            }
        }
    }

    /// Keeps the state and the devices for the next time.
    pub fn save(&self) {
        let state = save_state(&self.params, &self.plugin.save_extra());
        if state != *self.saved.borrow() {
            match write_atomic(&self.state_file, &state) {
                Ok(()) => *self.saved.borrow_mut() = state,
                Err(error) => eprintln!("SYRUP could not save the state: {error}"),
            }
        }
        self.devices.borrow().save();
    }
}

impl<P> Drop for App<P> {
    fn drop(&mut self) {
        let mut devices = self.devices.borrow_mut();
        devices.audio.stop();
        devices.audio.set_callback(None);
    }
}
