#[cfg(has_fftw_api)]
mod fftw;
#[cfg(not(has_fftw_api))]
mod rust;

#[cfg(has_fftw_api)]
use fftw as backend;
#[cfg(not(has_fftw_api))]
use rust as backend;

use realfft::num_complex::Complex;

pub use realfft::num_complex::Complex as ComplexNumber;

use crate::DspError;

/// A real-input Fourier transform of a fixed size, which allocates only when created.
#[derive(Clone)]
pub struct RealFft {
    size: usize,
    plan: backend::RealPlan,
}

impl std::fmt::Debug for RealFft {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RealFft")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl RealFft {
    /// `size` must be even and above zero.
    pub fn new(size: usize) -> Result<Self, DspError> {
        let plan = (size > 0 && size % 2 == 0).then(|| backend::RealPlan::new(size));
        let plan = plan.flatten().ok_or(DspError::Parameter {
            name: "size",
            value: size as f64,
        })?;
        Ok(Self { size, plan })
    }

    pub fn size(&self) -> usize {
        self.size
    }

    /// The number of frequency bins, from 0 Hz to half the sample rate.
    pub fn bins(&self) -> usize {
        self.size / 2 + 1
    }

    /// Transforms `signal` into `spectrum`, using `signal` as working space.
    ///
    /// # Panics
    ///
    /// Panics if the slices are not [`RealFft::size`] and [`RealFft::bins`] long.
    pub fn forward(&mut self, signal: &mut [f32], spectrum: &mut [Complex<f32>]) {
        self.plan.forward(signal, spectrum);
    }

    /// Transforms back, using `spectrum` as working space.
    /// The result is scaled, so a forward and inverse pair returns the original signal.
    ///
    /// # Panics
    ///
    /// Panics if the slices are not [`RealFft::bins`] and [`RealFft::size`] long.
    pub fn inverse(&mut self, spectrum: &mut [Complex<f32>], signal: &mut [f32]) {
        let last = self.bins() - 1;
        spectrum[0].im = 0.0;
        spectrum[last].im = 0.0;
        self.plan.inverse(spectrum, signal);
        let scale = 1.0 / self.size as f32;
        for sample in signal {
            *sample *= scale;
        }
    }
}

/// A complex Fourier transform of a fixed size, which allocates only when created.
#[derive(Clone)]
pub struct ComplexFft {
    size: usize,
    plan: backend::ComplexPlan,
}

impl std::fmt::Debug for ComplexFft {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ComplexFft")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl ComplexFft {
    /// `size` must be above zero.
    pub fn new(size: usize) -> Result<Self, DspError> {
        let plan = (size > 0).then(|| backend::ComplexPlan::new(size));
        let plan = plan.flatten().ok_or(DspError::Parameter {
            name: "size",
            value: size as f64,
        })?;
        Ok(Self { size, plan })
    }

    pub fn size(&self) -> usize {
        self.size
    }

    /// Transforms `values` in place.
    ///
    /// # Panics
    ///
    /// Panics if the slice is not [`ComplexFft::size`] long.
    pub fn forward(&mut self, values: &mut [Complex<f32>]) {
        assert_eq!(values.len(), self.size);
        self.plan.forward(values);
    }

    /// Transforms back in place, scaled so that a forward and inverse pair changes nothing.
    ///
    /// # Panics
    ///
    /// Panics if the slice is not [`ComplexFft::size`] long.
    pub fn inverse(&mut self, values: &mut [Complex<f32>]) {
        assert_eq!(values.len(), self.size);
        self.plan.inverse(values);
        let scale = 1.0 / self.size as f32;
        for value in values {
            *value *= scale;
        }
    }
}
