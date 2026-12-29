//! Element-wise operations over slices, written so the compiler vectorizes them.
//! Slices of different lengths are processed up to the shorter one.

use core::ops::Add;

use crate::Sample;

const LANES: usize = 8;

pub fn fill<S: Sample>(destination: &mut [S], value: S) {
    destination.fill(value);
}

pub fn copy<S: Sample>(destination: &mut [S], source: &[S]) {
    let frames = destination.len().min(source.len());
    destination[..frames].copy_from_slice(&source[..frames]);
}

pub fn scale<S: Sample>(destination: &mut [S], gain: S) {
    for sample in destination {
        *sample *= gain;
    }
}

pub fn add<S: Sample>(destination: &mut [S], source: &[S]) {
    for (sample, &other) in destination.iter_mut().zip(source) {
        *sample += other;
    }
}

pub fn add_scaled<S: Sample>(destination: &mut [S], source: &[S], gain: S) {
    for (sample, &other) in destination.iter_mut().zip(source) {
        *sample += other * gain;
    }
}

pub fn subtract<S: Sample>(destination: &mut [S], source: &[S]) {
    for (sample, &other) in destination.iter_mut().zip(source) {
        *sample = *sample - other;
    }
}

pub fn multiply<S: Sample>(destination: &mut [S], source: &[S]) {
    for (sample, &other) in destination.iter_mut().zip(source) {
        *sample *= other;
    }
}

pub fn clamp<S: Sample>(destination: &mut [S], low: S, high: S) {
    for sample in destination {
        *sample = (*sample).max(low).min(high);
    }
}

/// Multiplies by a gain moving linearly from `start` towards `end`.
/// The value `end` is reached by the first sample after the slice, so ramps join up across blocks.
pub fn ramp<S: Sample>(destination: &mut [S], start: S, end: S) {
    if destination.is_empty() {
        return;
    }
    let step = (end.to_f64() - start.to_f64()) / destination.len() as f64;
    for (index, sample) in destination.iter_mut().enumerate() {
        *sample *= S::from_f64(start.to_f64() + step * index as f64);
    }
}

pub fn peak<S: Sample>(source: &[S]) -> S {
    let mut lanes = [S::ZERO; LANES];
    let mut chunks = source.chunks_exact(LANES);
    for chunk in &mut chunks {
        for (lane, sample) in lanes.iter_mut().zip(chunk) {
            *lane = lane.max(sample.abs());
        }
    }
    chunks
        .remainder()
        .iter()
        .map(|sample| sample.abs())
        .chain(lanes)
        .fold(S::ZERO, Sample::max)
}

pub fn dot<S: Sample>(left: &[S], right: &[S]) -> S {
    let frames = left.len().min(right.len());
    let (left, right) = (&left[..frames], &right[..frames]);
    let mut lanes = [S::ZERO; LANES];
    let mut left_chunks = left.chunks_exact(LANES);
    let mut right_chunks = right.chunks_exact(LANES);
    for (a, b) in (&mut left_chunks).zip(&mut right_chunks) {
        for index in 0..LANES {
            lanes[index] += a[index] * b[index];
        }
    }
    let mut total = lanes.into_iter().fold(S::ZERO, Add::add);
    for (&a, &b) in left_chunks.remainder().iter().zip(right_chunks.remainder()) {
        total += a * b;
    }
    total
}

pub fn rms<S: Sample>(source: &[S]) -> f64 {
    if source.is_empty() {
        return 0.0;
    }
    let energy: f64 = source.iter().map(|sample| sample.to_f64().powi(2)).sum();
    (energy / source.len() as f64).sqrt()
}
