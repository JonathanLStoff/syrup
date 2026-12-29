//! Embeds the window, the presets and three rooms that are calculated here from noise.

use std::f64::consts::TAU;
use std::path::PathBuf;
use std::{env, fs, io};

const RATE: u32 = 48_000;

struct Room {
    name: &'static str,
    /// The time to fall by 60 dB.
    decay: f64,
    /// The time until the sound is at its densest.
    build_up: f64,
    /// The highest frequency at the start and at the end, in Hz.
    brightness: (f64, f64),
    /// How many separate echoes come first, and the time they cover.
    echoes: (usize, f64),
}

const ROOMS: [Room; 3] = [
    Room {
        name: "Room.wav",
        decay: 0.45,
        build_up: 0.004,
        brightness: (14_000.0, 2_500.0),
        echoes: (14, 0.03),
    },
    Room {
        name: "Hall.wav",
        decay: 2.2,
        build_up: 0.045,
        brightness: (9_000.0, 1_200.0),
        echoes: (24, 0.09),
    },
    Room {
        name: "Plate.wav",
        decay: 1.6,
        build_up: 0.001,
        brightness: (18_000.0, 4_000.0),
        echoes: (0, 0.0),
    },
];

struct Noise(u64);

impl Noise {
    /// The next number between -1 and 1.
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }
}

fn channel(room: &Room, seed: u64) -> Vec<f64> {
    let rate = f64::from(RATE);
    let mut noise = Noise(seed);
    let length = (room.decay * 1.1 * rate) as usize;
    let mut lows = [0.0; 2];
    let mut sound: Vec<f64> = (0..length)
        .map(|frame| {
            let time = frame as f64 / rate;
            let place = time / room.decay;
            let (first, last) = room.brightness;
            let cut = first * (last / first).powf(place.min(1.0));
            let step = 1.0 - (-TAU * cut / rate).exp();
            let mut value = noise.next();
            for low in &mut lows {
                *low += (value - *low) * step;
                value = *low;
            }
            let level = (1.0 - (-time / room.build_up).exp()) * 10f64.powf(-3.0 * place);
            value * level * step.recip().sqrt()
        })
        .collect();
    let (echoes, span) = room.echoes;
    for echo in 0..echoes {
        let place = (echo as f64 + 0.5 + noise.next() * 0.4) / echoes as f64;
        let frame = ((0.004 + place * span) * rate) as usize;
        let level = 1.2 * 10f64.powf(-0.6 * place);
        sound[frame] += level * noise.next().signum();
    }
    sound
}

fn wave(channels: [Vec<f64>; 2]) -> Vec<u8> {
    let peak = channels
        .iter()
        .flatten()
        .fold(0.0, |peak: f64, value| peak.max(value.abs()));
    let bytes = channels[0].len() as u32 * 4;
    let mut file = Vec::with_capacity(bytes as usize + 44);
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(bytes + 36).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    file.extend_from_slice(&RATE.to_le_bytes());
    file.extend_from_slice(&(RATE * 4).to_le_bytes());
    file.extend_from_slice(b"\x04\0\x10\0data");
    file.extend_from_slice(&bytes.to_le_bytes());
    for (left, right) in channels[0].iter().zip(&channels[1]) {
        for value in [left, right] {
            file.extend_from_slice(&((value / peak * 32_000.0) as i16).to_le_bytes());
        }
    }
    file
}

fn main() -> io::Result<()> {
    let folder = PathBuf::from(env::var_os("OUT_DIR").unwrap_or_default()).join("rooms");
    fs::create_dir_all(&folder)?;
    for (index, room) in ROOMS.iter().enumerate() {
        let seed = 0x5bd1_e995 + index as u64 * 2;
        let channels = [seed, seed + 1].map(|seed| channel(room, seed * 0x9e37_79b9));
        fs::write(folder.join(room.name), wave(channels))?;
    }
    println!("cargo::rerun-if-changed=build.rs");
    syrup_build::embed_folder(&folder, "rooms")?;
    syrup_build::embed_folder("ui", "ui")?;
    syrup_build::embed_folder("presets", "presets")
}
