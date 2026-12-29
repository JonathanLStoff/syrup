mod register;

use core::marker::PhantomData;

pub use register::{Kernel, Level, Register};

#[cfg(target_arch = "x86_64")]
mod control {
    use core::arch::asm;

    pub const SUPPORTED: bool = true;
    const FLUSH_TO_ZERO: usize = 1 << 15;
    const DENORMALS_ARE_ZERO: usize = 1 << 6;
    pub const MASK: usize = FLUSH_TO_ZERO | DENORMALS_ARE_ZERO;

    pub fn read() -> usize {
        let mut value = 0u32;
        // SAFETY: SSE is part of the x86_64 baseline and the pointer is a live, aligned u32.
        unsafe { asm!("stmxcsr [{}]", in(reg) &mut value, options(nostack, preserves_flags)) };
        value as usize
    }

    pub fn write(value: usize) {
        let value = value as u32;
        // SAFETY: the value comes from `read` with only the FTZ and DAZ bits changed, so no reserved bit is set.
        unsafe { asm!("ldmxcsr [{}]", in(reg) &value, options(nostack, preserves_flags)) };
    }
}

#[cfg(target_arch = "aarch64")]
mod control {
    use core::arch::asm;

    pub const SUPPORTED: bool = true;
    pub const MASK: usize = 1 << 24;

    pub fn read() -> usize {
        let value: u64;
        // SAFETY: FPCR is readable from user mode on every aarch64 target.
        unsafe { asm!("mrs {}, fpcr", out(reg) value, options(nomem, nostack, preserves_flags)) };
        value as usize
    }

    pub fn write(value: usize) {
        // SAFETY: the value comes from `read` with only the FZ bit changed.
        unsafe { asm!("msr fpcr, {}", in(reg) value as u64, options(nostack, preserves_flags)) };
    }
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
mod control {
    pub const SUPPORTED: bool = false;
    pub const MASK: usize = 0;

    pub fn read() -> usize {
        0
    }

    pub fn write(_value: usize) {}
}

/// Flushes denormal numbers to zero on the current thread until dropped.
#[derive(Debug)]
#[must_use = "denormals are flushed only while the guard is alive"]
pub struct ScopedNoDenormals {
    previous: usize,
    thread_bound: PhantomData<*const ()>,
}

impl ScopedNoDenormals {
    /// Whether this CPU architecture supports flushing denormals.
    pub const SUPPORTED: bool = control::SUPPORTED;

    pub fn new() -> Self {
        let current = control::read();
        control::write(current | control::MASK);
        Self {
            previous: current & control::MASK,
            thread_bound: PhantomData,
        }
    }
}

impl Default for ScopedNoDenormals {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ScopedNoDenormals {
    fn drop(&mut self) {
        control::write((control::read() & !control::MASK) | self.previous);
    }
}
