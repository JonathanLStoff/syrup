use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static WATCHING: Cell<bool> = const { Cell::new(false) };
    static VIOLATIONS: Cell<usize> = const { Cell::new(0) };
}

/// A global allocator that notices allocations made inside [`assert_no_rt_allocs`].
///
/// ```
/// #[global_allocator]
/// static ALLOCATOR: syrup_rt::GuardedAllocator = syrup_rt::GuardedAllocator::system();
/// ```
#[derive(Debug)]
pub struct GuardedAllocator<A = System>(A);

impl GuardedAllocator<System> {
    pub const fn system() -> Self {
        Self(System)
    }
}

impl<A> GuardedAllocator<A> {
    pub const fn new(inner: A) -> Self {
        Self(inner)
    }
}

fn record() {
    if WATCHING.try_with(Cell::get).unwrap_or(false) {
        let _ = VIOLATIONS.try_with(|count| count.set(count.get() + 1));
    }
}

// SAFETY: every call is passed unchanged to the inner allocator, and `record` never allocates.
unsafe impl<A: GlobalAlloc> GlobalAlloc for GuardedAllocator<A> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record();
        // SAFETY: the caller upholds the contract of `alloc`.
        unsafe { self.0.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        record();
        // SAFETY: the caller upholds the contract of `dealloc`.
        unsafe { self.0.dealloc(pointer, layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record();
        // SAFETY: the caller upholds the contract of `alloc_zeroed`.
        unsafe { self.0.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        record();
        // SAFETY: the caller upholds the contract of `realloc`.
        unsafe { self.0.realloc(pointer, layout, new_size) }
    }
}

struct Restore(bool);

impl Drop for Restore {
    fn drop(&mut self) {
        #[cfg(feature = "sanitizer")]
        if WATCHING.get() {
            rtsan_standalone::realtime_exit();
        } else {
            rtsan_standalone::enable();
        }
        WATCHING.set(self.0);
    }
}

fn with_watching<R>(watching: bool, run: impl FnOnce() -> R) -> R {
    let _restore = Restore(WATCHING.replace(watching));
    #[cfg(feature = "sanitizer")]
    if watching {
        rtsan_standalone::realtime_enter();
    } else {
        rtsan_standalone::disable();
    }
    run()
}

/// Runs a closure and returns how many times it allocated or freed memory.
/// The count is always zero unless [`GuardedAllocator`] is the global allocator.
pub fn count_rt_allocs<R>(run: impl FnOnce() -> R) -> (R, usize) {
    let before = VIOLATIONS.with(Cell::get);
    let result = with_watching(true, run);
    (result, VIOLATIONS.with(Cell::get) - before)
}

/// Runs a closure and panics afterwards if it allocated or freed memory.
#[track_caller]
pub fn assert_no_rt_allocs<R>(run: impl FnOnce() -> R) -> R {
    let (result, count) = count_rt_allocs(run);
    assert!(count == 0, "{count} heap operations on the audio thread");
    result
}

/// Allows memory use inside a watched closure, for code such as error reporting.
pub fn permit_rt_allocs<R>(run: impl FnOnce() -> R) -> R {
    with_watching(false, run)
}

/// Whether this thread is currently inside audio processing that SYRUP started.
pub fn is_rt_section() -> bool {
    WATCHING.get()
}
