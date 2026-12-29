#![allow(unsafe_code)]

use std::ffi::{c_int, c_uint, c_void};
use std::ptr::NonNull;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::ComplexNumber;

type Complex = ComplexNumber<f32>;

unsafe extern "C" {
    fn fftwf_plan_dft_r2c_1d(
        size: c_int,
        input: *mut f32,
        output: *mut Complex,
        flags: c_uint,
    ) -> *mut c_void;
    fn fftwf_plan_dft_c2r_1d(
        size: c_int,
        input: *mut Complex,
        output: *mut f32,
        flags: c_uint,
    ) -> *mut c_void;
    fn fftwf_plan_dft_1d(
        size: c_int,
        input: *mut Complex,
        output: *mut Complex,
        sign: c_int,
        flags: c_uint,
    ) -> *mut c_void;
    fn fftwf_execute_dft_r2c(plan: *mut c_void, input: *mut f32, output: *mut Complex);
    fn fftwf_execute_dft_c2r(plan: *mut c_void, input: *mut Complex, output: *mut f32);
    fn fftwf_execute_dft(plan: *mut c_void, input: *mut Complex, output: *mut Complex);
    fn fftwf_destroy_plan(plan: *mut c_void);
}

#[cfg(feature = "fft-intel-mkl")]
fn use_one_thread() {
    unsafe extern "C" {
        fn MKL_Set_Threading_Layer(layer: c_int) -> c_int;
    }
    const SEQUENTIAL: c_int = 1;
    // SAFETY: the function takes a number and may be called at any time.
    unsafe { MKL_Set_Threading_Layer(SEQUENTIAL) };
}

#[cfg(not(feature = "fft-intel-mkl"))]
fn use_one_thread() {}

const FORWARD: c_int = -1;
const BACKWARD: c_int = 1;
const DESTROY_INPUT: c_uint = 1;
const ESTIMATE: c_uint = 1 << 6;
const FLAGS: c_uint = DESTROY_INPUT | ESTIMATE;

static PLANNER: Mutex<()> = Mutex::new(());

fn planner() -> MutexGuard<'static, ()> {
    PLANNER.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Plan(NonNull<c_void>);

// SAFETY: a finished plan is read-only, and `PLANNER` guards its creation and destruction.
unsafe impl Send for Plan {}
// SAFETY: as above. FFTW documents its execute functions as safe to call from many threads.
unsafe impl Sync for Plan {}

impl Drop for Plan {
    fn drop(&mut self) {
        let _planner = planner();
        // SAFETY: the plan came from FFTW and nothing else owns it.
        unsafe { fftwf_destroy_plan(self.0.as_ptr()) };
    }
}

fn plan(create: impl FnOnce() -> *mut c_void) -> Option<Plan> {
    let _planner = planner();
    use_one_thread();
    NonNull::new(create()).map(Plan)
}

struct Pair {
    forward: Plan,
    inverse: Plan,
}

#[repr(align(64))]
#[derive(Clone, Copy)]
struct Line(#[expect(dead_code)] [Complex; 8]);

/// Memory aligned for vector instructions, which FFTW only uses on aligned data.
#[derive(Clone)]
struct Buffer {
    lines: Vec<Line>,
    length: usize,
}

impl Buffer {
    fn new(length: usize) -> Self {
        Self {
            lines: vec![Line([Complex::new(0.0, 0.0); 8]); length.div_ceil(8)],
            length,
        }
    }

    fn complex(&mut self) -> &mut [Complex] {
        // SAFETY: a `Line` is eight complex numbers without padding, and `length` never exceeds
        // the number of values in `lines`.
        unsafe { std::slice::from_raw_parts_mut(self.lines.as_mut_ptr().cast(), self.length) }
    }

    fn real(&mut self) -> &mut [f32] {
        let values = self.complex();
        // SAFETY: a complex number is two samples without padding.
        unsafe { std::slice::from_raw_parts_mut(values.as_mut_ptr().cast(), values.len() * 2) }
    }
}

#[derive(Clone)]
pub(super) struct RealPlan {
    plans: Arc<Pair>,
    signal: Buffer,
    spectrum: Buffer,
}

impl RealPlan {
    pub(super) fn new(size: usize) -> Option<Self> {
        let length = c_int::try_from(size).ok()?;
        let mut signal = Buffer::new(size / 2);
        let mut spectrum = Buffer::new(size / 2 + 1);
        let time = signal.real().as_mut_ptr();
        let bins = spectrum.complex().as_mut_ptr();
        // SAFETY: both buffers have the length that FFTW expects for a transform of this size.
        let forward = plan(|| unsafe { fftwf_plan_dft_r2c_1d(length, time, bins, FLAGS) })?;
        // SAFETY: as above.
        let inverse = plan(|| unsafe { fftwf_plan_dft_c2r_1d(length, bins, time, FLAGS) })?;
        Some(Self {
            plans: Arc::new(Pair { forward, inverse }),
            signal,
            spectrum,
        })
    }

    pub(super) fn forward(&mut self, signal: &mut [f32], spectrum: &mut [Complex]) {
        let (time, bins) = (self.signal.real(), self.spectrum.complex());
        time.copy_from_slice(signal);
        let plan = self.plans.forward.0.as_ptr();
        // SAFETY: the plan was made for buffers with this length and alignment.
        unsafe { fftwf_execute_dft_r2c(plan, time.as_mut_ptr(), bins.as_mut_ptr()) };
        spectrum.copy_from_slice(bins);
    }

    pub(super) fn inverse(&mut self, spectrum: &mut [Complex], signal: &mut [f32]) {
        let (time, bins) = (self.signal.real(), self.spectrum.complex());
        bins.copy_from_slice(spectrum);
        let plan = self.plans.inverse.0.as_ptr();
        // SAFETY: the plan was made for buffers with this length and alignment.
        unsafe { fftwf_execute_dft_c2r(plan, bins.as_mut_ptr(), time.as_mut_ptr()) };
        signal.copy_from_slice(time);
    }
}

#[derive(Clone)]
pub(super) struct ComplexPlan {
    plans: Arc<Pair>,
    values: Buffer,
}

fn run(plan: &Plan, buffer: &mut Buffer, values: &mut [Complex]) {
    let inside = buffer.complex();
    inside.copy_from_slice(values);
    let start = inside.as_mut_ptr();
    // SAFETY: the plan was made for a buffer with this length and alignment, used in place.
    unsafe { fftwf_execute_dft(plan.0.as_ptr(), start, start) };
    values.copy_from_slice(inside);
}

impl ComplexPlan {
    pub(super) fn new(size: usize) -> Option<Self> {
        let length = c_int::try_from(size).ok()?;
        let mut values = Buffer::new(size);
        let start = values.complex().as_mut_ptr();
        // SAFETY: the buffer holds `size` values, and FFTW allows a transform in place.
        let forward = plan(|| unsafe { fftwf_plan_dft_1d(length, start, start, FORWARD, FLAGS) })?;
        // SAFETY: as above.
        let inverse = plan(|| unsafe { fftwf_plan_dft_1d(length, start, start, BACKWARD, FLAGS) })?;
        Some(Self {
            plans: Arc::new(Pair { forward, inverse }),
            values,
        })
    }

    pub(super) fn forward(&mut self, values: &mut [Complex]) {
        run(&self.plans.forward, &mut self.values, values);
    }

    pub(super) fn inverse(&mut self, values: &mut [Complex]) {
        run(&self.plans.inverse, &mut self.values, values);
    }
}
