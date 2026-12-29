#![no_main]

use std::time::{Duration, Instant};

use libfuzzer_sys::fuzz_target;
use syrup_midi_ci::{Device, Muid, Output, Packet, Property, Settings, Target};

fn drain(device: &mut Device) {
    while let Some(output) = device.next_output() {
        if let Output::Sysex(bytes) = output {
            assert!(Packet::read(&bytes).is_ok(), "SYRUP reads its own messages");
        }
    }
    while device.next_event().is_some() {}
}

fuzz_target!(|data: &[u8]| {
    let mut now = Instant::now();
    let mut device = Device::new(Settings::default());
    let mut other = Device::new(Settings::default());
    other.discover();
    while let Some(Output::Sysex(bytes)) = other.next_output() {
        device.receive(&bytes, now);
    }
    device.subscribe(other.muid(), Property::of("X"));
    for part in data.split(|byte| *byte == 0xF7) {
        if let Ok(mut packet) = Packet::read(part) {
            packet.source = other.muid();
            if packet.destination != Muid::BROADCAST {
                packet.destination = device.muid();
            }
            device.receive(&packet.to_bytes(), now);
        } else {
            device.receive(part, now);
        }
        device.publish("X", None, None);
        device.ask_profiles(other.muid(), Target::FunctionBlock);
        now += Duration::from_millis(part.len() as u64);
        device.tick(now);
        drain(&mut device);
    }
});
