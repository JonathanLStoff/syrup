//! MIDI Capability Inquiry (MIDI-CI) 1.2, for both sides of a connection.
//!
//! A [`Device`] neither opens ports nor starts threads. Give it the system exclusive messages that
//! arrive, send what [`Device::next_output`] returns, and read [`Device::next_event`]. Use one
//! `Device` for each MIDI port or UMP group.
//!
//! ```
//! use std::time::Instant;
//! use syrup_midi_ci::{Device, Event, Output, Settings};
//!
//! let mut host = Device::new(Settings::default());
//! let mut synth = Device::new(Settings::default());
//! host.discover();
//! while let Some(Output::Sysex(message)) = host.next_output() {
//!     synth.receive(&message, Instant::now());
//! }
//! while let Some(Output::Sysex(message)) = synth.next_output() {
//!     host.receive(&message, Instant::now());
//! }
//! assert!(matches!(host.next_event(), Some(Event::Found(peer)) if peer == synth.muid()));
//! ```
#![forbid(unsafe_code)]

mod device;
mod exchange;
mod message;
mod muid;
mod property;
mod wire;

pub use device::{
    Device, Event, Output, Peer, Profile, ProfileDelegate, PropertyDelegate, ReportDelegate,
    Settings,
};
pub use exchange::{RequestError, RequestId};
pub use message::{
    Categories, CiError, Header, Identity, Message, Packet, ProfileId, PropertyChunk, PropertyKind,
    Report, Response, Target,
};
pub use muid::Muid;
pub use property::{Encoding, Property};
