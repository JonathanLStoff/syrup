//! Primitives that are safe to use on the audio thread.

mod function;
mod guard;
mod load;
mod pool;
mod queue;
mod schedule;
mod scratch;
mod triple_buffer;
mod workgroup;

pub use function::FixedSizeFunction;
pub use guard::{
    GuardedAllocator, assert_no_rt_allocs, count_rt_allocs, is_rt_section, permit_rt_allocs,
};
pub use load::{LoadMeasurer, LoadTimer};
pub use pool::{Pool, Pooled};
pub use queue::{Consumer, Producer, SharedQueue, spsc};
pub use schedule::ScheduledEventQueue;
pub use scratch::{Scratch, ScratchFrame};
pub use triple_buffer::{TripleBufferReader, TripleBufferWriter, triple_buffer};
pub use workgroup::{JoinedWorkgroup, Workgroup};
