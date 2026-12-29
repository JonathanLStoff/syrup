#![no_main]

use libfuzzer_sys::fuzz_target;
use syrup_osc::{Packet, decode, encode, matches, time_from};

fn visit(packet: &Packet) {
    match packet {
        Packet::Message(message) => {
            let _ = matches(&message.addr, "/syrup/gain/1");
            let _ = matches("/{a,b}*/[!a-c]?", &message.addr);
        }
        Packet::Bundle(bundle) => {
            let _ = time_from(bundle.timetag);
            bundle.content.iter().for_each(visit);
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(packet) = decode(data) else {
        return;
    };
    visit(&packet);
    if let Ok(bytes) = encode(&packet) {
        assert!(decode(&bytes).is_ok(), "SYRUP reads its own packets");
    }
});
