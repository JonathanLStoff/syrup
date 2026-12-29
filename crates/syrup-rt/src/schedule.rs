use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::ops::Range;

#[derive(Clone, Debug)]
struct Scheduled<T> {
    time: u64,
    order: u64,
    event: T,
}

impl<T> Ord for Scheduled<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        (other.time, other.order).cmp(&(self.time, self.order))
    }
}

impl<T> PartialOrd for Scheduled<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> PartialEq for Scheduled<T> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl<T> Eq for Scheduled<T> {}

/// Holds events until their time comes, such as the note-offs of an arpeggiator.
///
/// Times count samples from any fixed start. The memory is reserved up front.
#[derive(Clone, Debug)]
pub struct ScheduledEventQueue<T> {
    events: BinaryHeap<Scheduled<T>>,
    limit: usize,
    order: u64,
}

impl<T> ScheduledEventQueue<T> {
    pub fn with_capacity(events: usize) -> Self {
        Self {
            events: BinaryHeap::with_capacity(events),
            limit: events,
            order: 0,
        }
    }

    /// Adds an event, after any others at the same time. It comes back when the queue is full.
    pub fn push(&mut self, time: u64, event: T) -> Result<(), T> {
        if self.events.len() >= self.limit {
            return Err(event);
        }
        let order = self.order;
        self.order += 1;
        self.events.push(Scheduled { time, order, event });
        Ok(())
    }

    /// Takes the next event of a block that covers these times, with its frame in the block. An
    /// event that is late gets frame 0. Call it until it returns `None`.
    pub fn pop_in(&mut self, block: &Range<u64>) -> Option<(usize, T)> {
        if self.next_time()? >= block.end {
            return None;
        }
        let Scheduled { time, event, .. } = self.events.pop()?;
        Some((time.saturating_sub(block.start) as usize, event))
    }

    pub fn next_time(&self) -> Option<u64> {
        self.events.peek().map(|event| event.time)
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn clear(&mut self) {
        self.events.clear();
    }
}
