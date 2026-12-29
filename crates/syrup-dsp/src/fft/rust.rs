use std::sync::Arc;

use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};
use rustfft::{Fft, FftPlanner};

use super::ComplexNumber;

#[derive(Clone)]
pub(super) struct RealPlan {
    forward: Arc<dyn RealToComplex<f32>>,
    inverse: Arc<dyn ComplexToReal<f32>>,
    scratch: Vec<ComplexNumber<f32>>,
}

impl RealPlan {
    pub(super) fn new(size: usize) -> Option<Self> {
        let mut planner = RealFftPlanner::new();
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        let scratch = forward.get_scratch_len().max(inverse.get_scratch_len());
        Some(Self {
            forward,
            inverse,
            scratch: vec![ComplexNumber::default(); scratch],
        })
    }

    pub(super) fn forward(&mut self, signal: &mut [f32], spectrum: &mut [ComplexNumber<f32>]) {
        self.forward
            .process_with_scratch(signal, spectrum, &mut self.scratch)
            .expect("slice lengths match the transform size");
    }

    pub(super) fn inverse(&mut self, spectrum: &mut [ComplexNumber<f32>], signal: &mut [f32]) {
        self.inverse
            .process_with_scratch(spectrum, signal, &mut self.scratch)
            .expect("slice lengths match the transform size");
    }
}

#[derive(Clone)]
pub(super) struct ComplexPlan {
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    scratch: Vec<ComplexNumber<f32>>,
}

impl ComplexPlan {
    pub(super) fn new(size: usize) -> Option<Self> {
        let mut planner = FftPlanner::new();
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        let scratch = forward
            .get_inplace_scratch_len()
            .max(inverse.get_inplace_scratch_len());
        Some(Self {
            forward,
            inverse,
            scratch: vec![ComplexNumber::default(); scratch],
        })
    }

    pub(super) fn forward(&mut self, values: &mut [ComplexNumber<f32>]) {
        self.forward.process_with_scratch(values, &mut self.scratch);
    }

    pub(super) fn inverse(&mut self, values: &mut [ComplexNumber<f32>]) {
        self.inverse.process_with_scratch(values, &mut self.scratch);
    }
}
