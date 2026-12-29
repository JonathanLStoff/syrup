#![no_main]

use libfuzzer_sys::fuzz_target;
use syrup_audio_basics::midi::{MidiMessage, StreamParser, SysexCollector, Ump};

const MOST_SYSEX: usize = 64;

fuzz_target!(|data: &[u8]| {
    let _ = MidiMessage::from_bytes(data);

    let mut whole = Vec::new();
    let mut parser = StreamParser::new(MOST_SYSEX);
    parser.feed(data, |message| whole.push(message), |_| {});
    let mut parts = Vec::new();
    let mut parser = StreamParser::new(MOST_SYSEX);
    for part in data.chunks(3) {
        parser.feed(part, |message| parts.push(message), |_| {});
    }
    assert_eq!(whole, parts);

    let words: Vec<u32> = data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_be_bytes(*word))
        .collect();
    let mut sysex = SysexCollector::with_capacity(MOST_SYSEX);
    let mut words = words.as_slice();
    while let Some(packet) = Ump::first_of(words) {
        words = &words[packet.words().len()..];
        if let Some(message) = sysex.push(&packet) {
            assert!(message.starts_with(&[0xF0]) && message.ends_with(&[0xF7]));
            assert!(message.len() <= MOST_SYSEX);
        }
        if packet.group() % 2 == 0 {
            sysex.clear();
        }
        let _ = (packet.to_midi1(), packet.upscaled().to_midi1());
    }
});
