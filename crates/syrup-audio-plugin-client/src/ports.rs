use std::slice;

use syrup_audio_basics::{Channels, ChannelsMut, Sample};

/// A range of frames in one of the host's audio buses.
pub(crate) struct PortChannels<S = f32> {
    pointers: *const *mut S,
    channels: usize,
    start: usize,
    frames: usize,
}

impl<S: Sample> PortChannels<S> {
    /// Returns `None` when a channel is missing.
    ///
    /// # Safety
    ///
    /// `pointers` must be null or list `channels` channels, each null or valid for `frames`
    /// samples that nothing else uses while the result or any range of it exists.
    pub(crate) unsafe fn new(
        pointers: *const *mut S,
        channels: usize,
        frames: usize,
    ) -> Option<Self> {
        if channels > 0 {
            if pointers.is_null() {
                return None;
            }
            // SAFETY: the caller promises `channels` pointers.
            let list = unsafe { slice::from_raw_parts(pointers, channels) };
            if list.iter().any(|channel| channel.is_null()) {
                return None;
            }
        }
        Some(Self {
            pointers,
            channels,
            start: 0,
            frames,
        })
    }

    pub(crate) fn empty(frames: usize) -> Self {
        Self {
            pointers: std::ptr::null(),
            channels: 0,
            start: 0,
            frames,
        }
    }

    /// The same port without its first frames.
    #[cfg(feature = "format-lv2")]
    pub(crate) fn after(mut self, frames: usize) -> Self {
        assert!(frames <= self.frames);
        self.start += frames;
        self.frames -= frames;
        self
    }

    #[cfg(feature = "format-vst3")]
    pub(crate) fn count(&self) -> usize {
        self.channels
    }

    pub(crate) fn range(&mut self, start: usize, end: usize) -> PortRange<'_, S> {
        assert!(start <= end && end <= self.frames);
        PortRange(
            Self {
                pointers: self.pointers,
                channels: self.channels,
                start: self.start + start,
                frames: end - start,
            },
            std::marker::PhantomData,
        )
    }

    fn pointer(&self, index: usize) -> *mut S {
        assert!(index < self.channels);
        // SAFETY: the index is in bounds, and `range` keeps `start` within the channel.
        unsafe { (*self.pointers.add(index)).add(self.start) }
    }

    /// Fills this port from another, silencing channels the source does not have.
    /// The two ports may share memory, as they do when the host processes in place.
    pub(crate) fn load(&mut self, source: Option<&Self>) {
        for index in 0..self.channels {
            let target = self.pointer(index);
            match source {
                Some(source) if index < source.channels => {
                    let from = source.pointer(index);
                    let frames = self.frames.min(source.frames);
                    // SAFETY: both channels hold `frames` samples and `copy` allows overlap.
                    unsafe { std::ptr::copy(from, target, frames) };
                }
                // SAFETY: the channel holds `frames` samples.
                _ => unsafe { std::ptr::write_bytes(target, 0, self.frames) },
            }
        }
    }
}

pub(crate) struct PortRange<'a, S>(PortChannels<S>, std::marker::PhantomData<&'a mut S>);

impl<S: Sample> Channels<S> for PortRange<'_, S> {
    fn channel_count(&self) -> usize {
        self.0.channels
    }

    fn frames(&self) -> usize {
        self.0.frames
    }

    fn channel(&self, index: usize) -> &[S] {
        // SAFETY: the channel holds `frames` samples from this pointer, borrowed through `self`.
        unsafe { slice::from_raw_parts(self.0.pointer(index), self.0.frames) }
    }
}

impl<S: Sample> ChannelsMut<S> for PortRange<'_, S> {
    fn channel_mut(&mut self, index: usize) -> &mut [S] {
        // SAFETY: as in `channel`, and `&mut self` makes the borrow exclusive.
        unsafe { slice::from_raw_parts_mut(self.0.pointer(index), self.0.frames) }
    }
}
