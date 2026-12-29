//! The algorithmic reverb: diffused input into eight delays that feed each other.

use std::f64::consts::TAU;

use syrup::audio_basics::Interpolation;
use syrup::dsp::DelayLine;

const LINES: usize = 8;
/// The delays in seconds at full size. Their ratios keep echoes from falling together.
const LENGTHS: [f64; LINES] = [
    0.0421, 0.0497, 0.0567, 0.0631, 0.0713, 0.0797, 0.0883, 0.0971,
];
const SMALLEST: f64 = 0.2;
/// The deepest movement in seconds.
const SWING: f64 = 0.0006;
const SPEEDS: [f64; LINES] = [0.31, 0.43, 0.53, 0.61, 0.71, 0.83, 0.97, 1.09];
/// The diffusers of one input channel: seconds and strength.
const DIFFUSERS: [(f64, f32); 4] = [(0.0036, 0.7), (0.0047, 0.7), (0.0093, 0.6), (0.0127, 0.6)];
/// Measured with noise, so that the network and the convolution are equally loud.
const LOUDNESS: f32 = 2.8;
/// How often the feedback follows the controls, in samples.
const STEP: usize = 16;

struct Diffuser {
    line: DelayLine<f32>,
    delay: f64,
    strength: f32,
}

impl Diffuser {
    fn tick(&mut self, input: f32) -> f32 {
        let late = self.line.read(self.delay - 1.0);
        let inside = input + late * self.strength;
        self.line.push(inside);
        late - inside * self.strength
    }
}

struct Line {
    memory: DelayLine<f32>,
    length: f64,
    gain: f32,
    low: f32,
    /// A turning pointer, which moves the delay like a slow sine.
    pointer: (f64, f64),
    turn: (f64, f64),
}

pub(crate) struct Settings {
    pub(crate) size: f64,
    pub(crate) decay: f64,
    pub(crate) damping: f64,
    pub(crate) movement: f64,
}

pub(crate) struct Network {
    sample_rate: f64,
    diffusers: [Vec<Diffuser>; 2],
    lines: Vec<Line>,
    count: usize,
    level: f32,
    damping: f32,
}

impl Network {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let diffusers = [1.0, 1.13].map(|stretch| {
            DIFFUSERS
                .iter()
                .map(|&(seconds, strength)| {
                    let delay = (seconds * stretch * sample_rate).round();
                    Diffuser {
                        line: DelayLine::new(delay as usize, Interpolation::ZeroOrderHold),
                        delay,
                        strength,
                    }
                })
                .collect()
        });
        let lines = LENGTHS
            .iter()
            .zip(SPEEDS)
            .enumerate()
            .map(|(index, (&length, speed))| {
                let longest = (length + SWING * 2.0) * sample_rate;
                let start = TAU * index as f64 / LINES as f64;
                let step = TAU * speed / sample_rate;
                Line {
                    memory: DelayLine::new(longest.ceil() as usize, Interpolation::Lagrange),
                    length: length * sample_rate,
                    gain: 0.0,
                    low: 0.0,
                    pointer: start.sin_cos(),
                    turn: step.sin_cos(),
                }
            })
            .collect();
        Self {
            sample_rate,
            diffusers,
            lines,
            count: 0,
            level: 0.0,
            damping: 1.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        for diffuser in self.diffusers.iter_mut().flatten() {
            diffuser.line.reset();
        }
        for line in &mut self.lines {
            line.memory.reset();
            line.low = 0.0;
        }
        self.count = 0;
    }

    fn follow(&mut self, settings: &Settings, scale: f64) {
        let mut kept = 0.0;
        for line in &mut self.lines {
            let trips = settings.decay * self.sample_rate / (line.length * scale);
            line.gain = 10f64.powf(-3.0 / trips) as f32;
            kept += line.gain * line.gain;
            let (sine, cosine) = line.pointer;
            let drift = 1.5 - 0.5 * (sine * sine + cosine * cosine);
            line.pointer = (sine * drift, cosine * drift);
        }
        // This keeps the reverb about as loud as the input at every decay time.
        self.level = LOUDNESS * (1.0 - kept / LINES as f32).sqrt();
        let cut = settings.damping.min(self.sample_rate * 0.45);
        self.damping = 1.0 - (-TAU * cut / self.sample_rate).exp() as f32;
    }

    pub(crate) fn tick(&mut self, input: [f32; 2], settings: &Settings) -> [f32; 2] {
        let scale = SMALLEST + (1.0 - SMALLEST) * settings.size;
        if self.count == 0 {
            self.follow(settings, scale);
        }
        self.count = (self.count + 1) % STEP;
        let swing = settings.movement * SWING * self.sample_rate;
        let mut input = input;
        for (sample, diffusers) in input.iter_mut().zip(&mut self.diffusers) {
            for diffuser in diffusers {
                *sample = diffuser.tick(*sample);
            }
        }
        let mut late = [0.0; LINES];
        for (line, late) in self.lines.iter_mut().zip(&mut late) {
            let (sine, cosine) = line.pointer;
            let (turn_sine, turn_cosine) = line.turn;
            line.pointer = (
                sine * turn_cosine + cosine * turn_sine,
                cosine * turn_cosine - sine * turn_sine,
            );
            let heard = line
                .memory
                .read(line.length * scale + swing * (1.0 + sine) - 1.0);
            line.low += (heard - line.low) * self.damping;
            *late = line.low * line.gain;
        }
        let shared = late.iter().sum::<f32>() * (2.0 / LINES as f32);
        let mut output = [0.0; 2];
        for (index, (line, late)) in self.lines.iter_mut().zip(late).enumerate() {
            let side = index % 2;
            let sign = if index % 4 < 2 { 1.0 } else { -1.0 };
            line.memory.push(input[side] * sign * 0.5 + late - shared);
            output[side] += late * sign;
        }
        output.map(|sample| sample * self.level)
    }
}
