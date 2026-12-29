#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use syrup_audio_basics::AudioBuffer;
use syrup_audio_formats::{AudioFormatManager, MAX_CHANNELS};

const MOST_SAMPLES: usize = 1 << 20;
const STEP: usize = 1000;

fuzz_target!(
    init: std::panic::set_hook(Box::new(|_| {})),
    |data: &[u8]| {
        let source = Cursor::new(data.to_vec());
        let Ok(mut reader) = AudioFormatManager::new().read(source, "") else {
            return;
        };
        let info = reader.info().clone();
        let channels = info.channels.channels();
        assert!(info.sample_rate > 0 && channels > 0 && channels <= MAX_CHANNELS);
        let mut block = AudioBuffer::new(channels, STEP);
        for _ in 0..MOST_SAMPLES / (STEP * channels) + 1 {
            match reader.read(&mut block) {
                Ok(frames) if frames == STEP => {}
                Ok(frames) => {
                    assert!(frames < STEP);
                    break;
                }
                Err(_) => return,
            }
        }
        for frame in [u64::MAX, info.frames.unwrap_or(0) / 2, 0] {
            if reader.seek(frame).is_err() || reader.read(&mut block).is_err() {
                return;
            }
        }
    }
);
