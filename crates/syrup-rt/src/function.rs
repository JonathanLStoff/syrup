use core::mem::{MaybeUninit, align_of, size_of};

#[repr(C, align(16))]
struct Storage<const BYTES: usize>(MaybeUninit<[u8; BYTES]>);

/// A `Send` closure stored in place, so it can be created and dropped without allocating.
///
/// A closure larger than `BYTES` is rejected when the program is compiled.
pub struct FixedSizeFunction<const BYTES: usize, Input, Output = ()> {
    storage: Storage<BYTES>,
    call: unsafe fn(*mut u8, Input) -> Output,
    drop: unsafe fn(*mut u8),
}

// SAFETY: `new` accepts only `Send` closures, and the storage holds nothing else.
unsafe impl<const BYTES: usize, Input, Output> Send for FixedSizeFunction<BYTES, Input, Output> {}

unsafe fn call_closure<F: FnMut(Input) -> Output, Input, Output>(
    closure: *mut u8,
    input: Input,
) -> Output {
    // SAFETY: the caller passes storage that holds a live `F` and that nothing else borrows.
    unsafe { (*closure.cast::<F>())(input) }
}

unsafe fn drop_closure<F>(closure: *mut u8) {
    // SAFETY: the caller passes storage that holds a live `F` and never uses it again.
    unsafe { closure.cast::<F>().drop_in_place() }
}

impl<const BYTES: usize, Input, Output> FixedSizeFunction<BYTES, Input, Output> {
    pub fn new<F: FnMut(Input) -> Output + Send + 'static>(closure: F) -> Self {
        const {
            assert!(
                size_of::<F>() <= BYTES,
                "closure is larger than its storage"
            );
            assert!(
                align_of::<F>() <= 16,
                "closure needs more than 16-byte alignment"
            );
        }
        let mut storage = Storage(MaybeUninit::uninit());
        // SAFETY: the assertions above prove that `F` fits and is aligned.
        unsafe { storage.0.as_mut_ptr().cast::<F>().write(closure) };
        Self {
            storage,
            call: call_closure::<F, Input, Output>,
            drop: drop_closure::<F>,
        }
    }

    pub fn call(&mut self, input: Input) -> Output {
        // SAFETY: the storage holds the closure `call` was made for, borrowed uniquely here.
        unsafe { (self.call)(self.storage.0.as_mut_ptr().cast(), input) }
    }
}

impl<const BYTES: usize, Input, Output> Drop for FixedSizeFunction<BYTES, Input, Output> {
    fn drop(&mut self) {
        // SAFETY: the closure is live until this point and is not used afterwards.
        unsafe { (self.drop)(self.storage.0.as_mut_ptr().cast()) }
    }
}

impl<const BYTES: usize, Input, Output> core::fmt::Debug
    for FixedSizeFunction<BYTES, Input, Output>
{
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("FixedSizeFunction")
            .finish_non_exhaustive()
    }
}
