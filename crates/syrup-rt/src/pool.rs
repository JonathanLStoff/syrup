use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use crossbeam_queue::ArrayQueue;

/// A fixed set of reusable values created up front.
#[derive(Debug)]
pub struct Pool<T>(Arc<ArrayQueue<Box<T>>>);

impl<T> Clone for Pool<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> Pool<T> {
    /// # Panics
    ///
    /// Panics if `capacity` is zero.
    pub fn new(capacity: usize, mut create: impl FnMut() -> T) -> Self {
        let queue = ArrayQueue::new(capacity);
        for _ in 0..capacity {
            if queue.push(Box::new(create())).is_err() {
                unreachable!("the queue has room for every value");
            }
        }
        Self(Arc::new(queue))
    }

    /// Takes a value without allocating, or `None` when all are in use.
    /// The value keeps whatever state its last user left in it.
    pub fn take(&self) -> Option<Pooled<T>> {
        self.0.pop().map(|value| Pooled {
            value: Some(value),
            home: Arc::clone(&self.0),
        })
    }

    pub fn available(&self) -> usize {
        self.0.len()
    }
}

/// A value on loan from a [`Pool`], returned when dropped.
#[derive(Debug)]
pub struct Pooled<T> {
    value: Option<Box<T>>,
    home: Arc<ArrayQueue<Box<T>>>,
}

impl<T> Deref for Pooled<T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.value.as_deref().expect("present until dropped")
    }
}

impl<T> DerefMut for Pooled<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.value.as_deref_mut().expect("present until dropped")
    }
}

impl<T> Drop for Pooled<T> {
    fn drop(&mut self) {
        if let Some(value) = self.value.take() {
            let _ = self.home.push(value);
        }
    }
}
