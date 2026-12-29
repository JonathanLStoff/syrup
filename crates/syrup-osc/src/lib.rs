//! Open Sound Control messages over UDP and TCP.
#![forbid(unsafe_code)]

mod network;
mod packet;
mod pattern;

pub use network::{OscReceiver, OscSender, Received};
pub use packet::{MAX_DEPTH, MAX_PACKET, OscError, decode, encode, time_from, time_to};
pub use pattern::matches;
pub use rosc::{
    OscArray as Array, OscBundle as Bundle, OscColor as Color, OscMessage as Message,
    OscMidiMessage as MidiMessage, OscPacket as Packet, OscTime as Time, OscType as Value,
};
