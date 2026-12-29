/// Temporary memory reserved up front and handed out in slices while processing.
#[derive(Clone, Debug)]
pub struct Scratch<T> {
    memory: Vec<T>,
}

impl<T: Copy + Default> Scratch<T> {
    pub fn new(capacity: usize) -> Self {
        Self {
            memory: vec![T::default(); capacity],
        }
    }

    /// Starts handing out memory from the beginning again.
    pub fn frame(&mut self) -> ScratchFrame<'_, T> {
        ScratchFrame {
            free: &mut self.memory,
        }
    }
}

/// Memory for one block. All of it returns to the [`Scratch`] when this is dropped.
#[derive(Debug)]
pub struct ScratchFrame<'a, T> {
    free: &'a mut [T],
}

impl<'a, T: Copy + Default> ScratchFrame<'a, T> {
    /// A cleared slice, or `None` when too little memory is left.
    pub fn take(&mut self, length: usize) -> Option<&'a mut [T]> {
        if length > self.free.len() {
            return None;
        }
        let (taken, rest) = std::mem::take(&mut self.free).split_at_mut(length);
        self.free = rest;
        taken.fill(T::default());
        Some(taken)
    }

    pub fn remaining(&self) -> usize {
        self.free.len()
    }
}
