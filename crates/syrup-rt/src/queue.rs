use std::sync::Arc;

use crossbeam_queue::ArrayQueue;
use ringbuf::traits::{Consumer as _, Observer as _, Producer as _, Split as _};
use ringbuf::{HeapCons, HeapProd, HeapRb};

/// The writing end of a single-producer, single-consumer queue.
pub struct Producer<T>(HeapProd<T>);

/// The reading end of a single-producer, single-consumer queue.
pub struct Consumer<T>(HeapCons<T>);

/// Creates a bounded queue between exactly two threads.
///
/// # Panics
///
/// Panics if `capacity` is zero.
pub fn spsc<T>(capacity: usize) -> (Producer<T>, Consumer<T>) {
    assert!(capacity > 0, "a queue needs room for at least one item");
    let (producer, consumer) = HeapRb::new(capacity).split();
    (Producer(producer), Consumer(consumer))
}

impl<T> Producer<T> {
    /// Adds an item, or hands it back if the queue is full.
    pub fn push(&mut self, item: T) -> Result<(), T> {
        self.0.try_push(item)
    }

    pub fn free(&self) -> usize {
        self.0.vacant_len()
    }
}

impl<T: Copy> Producer<T> {
    /// Adds the whole slice, or nothing if it does not fit.
    pub fn push_all(&mut self, items: &[T]) -> bool {
        if self.0.vacant_len() < items.len() {
            return false;
        }
        self.0.push_slice(items);
        true
    }
}

impl<T> Consumer<T> {
    pub fn pop(&mut self) -> Option<T> {
        self.0.try_pop()
    }

    pub fn len(&self) -> usize {
        self.0.occupied_len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<T: Copy> Consumer<T> {
    /// Moves as many items as are ready into `destination` and returns how many.
    pub fn pop_into(&mut self, destination: &mut [T]) -> usize {
        self.0.pop_slice(destination)
    }
}

impl<T> core::fmt::Debug for Producer<T> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("Producer")
            .field("free", &self.free())
            .finish()
    }
}

impl<T> core::fmt::Debug for Consumer<T> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("Consumer")
            .field("len", &self.len())
            .finish()
    }
}

/// A bounded lock-free queue any number of threads can push to and pop from.
#[derive(Debug)]
pub struct SharedQueue<T>(Arc<ArrayQueue<T>>);

impl<T> Clone for SharedQueue<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> SharedQueue<T> {
    /// # Panics
    ///
    /// Panics if `capacity` is zero.
    pub fn new(capacity: usize) -> Self {
        Self(Arc::new(ArrayQueue::new(capacity)))
    }

    /// Adds an item, or hands it back if the queue is full.
    pub fn push(&self, item: T) -> Result<(), T> {
        self.0.push(item)
    }

    pub fn pop(&self) -> Option<T> {
        self.0.pop()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
