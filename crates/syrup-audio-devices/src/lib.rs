//! Audio and MIDI hardware.
//!
//! [`AudioDeviceManager`] plays an [`AudioCallback`] on the devices that the user chose, and
//! [`MidiManager`] collects notes from keyboards.

mod bridge;
mod callback;
mod engine;
mod list;
mod manager;
mod midi;
mod settings;
pub mod volume;
mod workgroup;

pub use callback::{AudioCallback, StreamInfo};
pub use list::{DeviceInfo, inputs, outputs, systems};
pub use manager::{AudioDeviceManager, DeviceEvent};
pub use midi::{
    MidiManager, MidiPort, MidiReceiver, MidiSender, MidiSettings, midi_inputs, midi_outputs,
};
pub use settings::{AudioSettings, DeviceChoice};

#[derive(Debug, thiserror::Error)]
pub enum DeviceError {
    #[error("this computer has no audio system called {0:?}")]
    System(String),
    #[error("no {0} device was found")]
    Missing(&'static str),
    #[error("{0:?} offers no format that SYRUP can use")]
    Format(String),
    #[error("choose an input or an output device first")]
    NothingChosen,
    #[error("virtual MIDI ports are not available on this system")]
    NoVirtualPorts,
    #[error(transparent)]
    Audio(#[from] cpal::Error),
    #[error("MIDI: {0}")]
    Midi(String),
}
