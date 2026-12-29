use std::cell::UnsafeCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

const INDEX: u8 = 0b011;
const FRESH: u8 = 0b100;

struct Shared<T> {
    slots: [UnsafeCell<T>; 3],
    middle: AtomicU8,
}

// SAFETY: the writer, the reader and `middle` always hold three different slot indices, and
// indices only change hands through atomic swaps, so no slot is ever reached from two threads.
unsafe impl<T: Send> Sync for Shared<T> {}

/// The writing end of a triple buffer.
pub struct TripleBufferWriter<T> {
    shared: Arc<Shared<T>>,
    slot: u8,
}

/// The reading end of a triple buffer.
pub struct TripleBufferReader<T> {
    shared: Arc<Shared<T>>,
    slot: u8,
}

/// Shares the latest value between two threads without either one ever waiting.
pub fn triple_buffer<T: Clone + Send>(
    initial: T,
) -> (TripleBufferWriter<T>, TripleBufferReader<T>) {
    let shared = Arc::new(Shared {
        slots: [
            UnsafeCell::new(initial.clone()),
            UnsafeCell::new(initial.clone()),
            UnsafeCell::new(initial),
        ],
        middle: AtomicU8::new(1),
    });
    (
        TripleBufferWriter {
            shared: Arc::clone(&shared),
            slot: 0,
        },
        TripleBufferReader { shared, slot: 2 },
    )
}

impl<T> TripleBufferWriter<T> {
    /// Edits the hidden slot in place and publishes it.
    /// The slot holds an older value, so `edit` must set everything it cares about.
    pub fn write_with(&mut self, edit: impl FnOnce(&mut T)) {
        // SAFETY: `slot` belongs to this writer alone until the swap below, and `&mut self`
        // rules out a second writer call.
        edit(unsafe { &mut *self.shared.slots[usize::from(self.slot)].get() });
        self.slot = self.shared.middle.swap(self.slot | FRESH, Ordering::AcqRel) & INDEX;
    }

    pub fn write(&mut self, value: T) {
        self.write_with(|slot| *slot = value);
    }
}

impl<T> TripleBufferReader<T> {
    /// The newest published value.
    pub fn read(&mut self) -> &T {
        self.update();
        // SAFETY: `slot` belongs to this reader alone, and the returned borrow keeps
        // `&mut self` busy so the slot cannot be handed back while it is in use.
        unsafe { &*self.shared.slots[usize::from(self.slot)].get() }
    }

    /// Moves to the newest value and reports whether there was one.
    pub fn update(&mut self) -> bool {
        if self.shared.middle.load(Ordering::Relaxed) & FRESH == 0 {
            return false;
        }
        self.slot = self.shared.middle.swap(self.slot, Ordering::AcqRel) & INDEX;
        true
    }
}

impl<T> core::fmt::Debug for TripleBufferWriter<T> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("TripleBufferWriter")
            .finish_non_exhaustive()
    }
}

impl<T> core::fmt::Debug for TripleBufferReader<T> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("TripleBufferReader")
            .finish_non_exhaustive()
    }
}
