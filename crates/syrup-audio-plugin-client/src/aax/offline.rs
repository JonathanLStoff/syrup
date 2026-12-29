use std::ffi::c_void;
use std::sync::{Mutex, MutexGuard, PoisonError};

use syrup_audio_basics::{AudioBuffer, Channels, ChannelsMut};
use syrup_audio_processors_headless::{
    BusLayout, OfflineAudioProcessor, OfflineSetup, OfflineSource, PluginError,
};

use super::stems::Order;

#[repr(C)]
#[derive(Debug)]
pub struct ClipSetup {
    sample_rate: f64,
    frames: u64,
    channels: u32,
    max_frames: u32,
}

/// One step through a clip. Channels that the host does not use are null.
#[repr(C)]
#[derive(Debug)]
pub struct Clip {
    inputs: *const *const f32,
    outputs: *const *mut f32,
    host: *mut c_void,
    /// Replaces the contents of `inputs` and returns how many frames it found.
    read: Option<unsafe extern "C" fn(clip: *const Clip, position: u64, frames: u32) -> u32>,
    input_count: u32,
    output_count: u32,
    frames: u32,
}

impl Clip {
    /// Copies input channels, silencing those that the host does not use.
    ///
    /// # Safety
    ///
    /// Each input channel must be null or hold `frames` samples.
    unsafe fn copy_inputs(
        &self,
        order: &Order,
        target: &mut dyn ChannelsMut<f32>,
        start: usize,
        frames: usize,
    ) {
        for index in 0..target.channel_count() {
            let from = order.get(index);
            if from >= self.input_count as usize {
                continue;
            }
            // SAFETY: the bridge passes `input_count` channels.
            let input = unsafe { *self.inputs.add(from) };
            if !input.is_null() {
                // SAFETY: the caller promises this many samples.
                let input = unsafe { std::slice::from_raw_parts(input, frames) };
                target.channel_mut(index)[start..start + frames].copy_from_slice(input);
            }
        }
    }
}

struct Source<'a>(&'a Clip, &'a Order);

impl OfflineSource for Source<'_> {
    fn read(&mut self, position: u64, target: &mut dyn ChannelsMut<f32>) -> usize {
        target.clear();
        let Some(read) = self.0.read else {
            return 0;
        };
        let mut done = 0;
        while done < target.frames() {
            let wanted = (target.frames() - done).min(self.0.frames as usize);
            // SAFETY: the bridge fills the inputs, which have room for one step.
            let found = unsafe { read(self.0, position + done as u64, wanted as u32) } as usize;
            let found = found.min(wanted);
            if found == 0 {
                break;
            }
            // SAFETY: the bridge just filled this many samples.
            unsafe { self.0.copy_inputs(self.1, target, done, found) };
            done += found;
        }
        done
    }
}

struct State {
    processor: Option<Box<dyn OfflineAudioProcessor>>,
    buffer: AudioBuffer<f32>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            processor: None,
            buffer: AudioBuffer::new(0, 0),
        }
    }
}

/// The half of a plugin that processes whole clips for AudioSuite.
pub(super) struct Offline {
    state: Mutex<State>,
    /// The input and output channel orders of each layout.
    orders: Vec<(Order, Order)>,
    straight: Order,
}

fn succeeded(result: Result<(), PluginError>) -> bool {
    if let Err(error) = &result {
        eprintln!("SYRUP could not process the clip: {error}");
    }
    result.is_ok()
}

impl Offline {
    pub(super) fn new(layouts: impl Iterator<Item = BusLayout>) -> Self {
        let order = |layout: BusLayout| (Order::new(layout.input), Order::new(layout.output));
        Self {
            state: Mutex::default(),
            orders: layouts.map(order).collect(),
            straight: Order::default(),
        }
    }

    /// The order for this many host channels. AudioSuite does not say which layout they have.
    fn order(&self, channels: u32, which: impl Fn(&(Order, Order)) -> &Order) -> &Order {
        let mut orders = self.orders.iter().map(which);
        let found = orders.find(|order| order.channels() == channels as usize);
        found.unwrap_or(&self.straight)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn open(&self, processor: Option<Box<dyn OfflineAudioProcessor>>) -> bool {
        let is_open = processor.is_some();
        self.state().processor = processor;
        is_open
    }

    pub(super) fn close(&self) {
        self.state().processor = None;
    }

    pub(super) fn output_frames(&self, frames: u64, sample_rate: f64) -> u64 {
        match &self.state().processor {
            Some(processor) => processor.output_frames(frames, sample_rate),
            None => frames,
        }
    }

    pub(super) fn prepare(&self, setup: &ClipSetup, is_analysis: bool) -> bool {
        let setup = OfflineSetup {
            sample_rate: setup.sample_rate,
            channels: setup.channels as usize,
            frames: setup.frames,
            max_frames: setup.max_frames as usize,
        };
        let mut state = self.state();
        let Some(processor) = &mut state.processor else {
            return false;
        };
        succeeded(if is_analysis {
            processor.prepare_analysis(&setup)
        } else {
            processor.prepare(&setup)
        })
    }

    /// # Safety
    ///
    /// The clip must describe memory that is valid for this call.
    pub(super) unsafe fn analyze(&self, position: u64, clip: &Clip) -> bool {
        let State { processor, buffer } = &mut *self.state();
        let Some(processor) = processor else {
            return false;
        };
        let frames = clip.frames as usize;
        buffer.resize(clip.input_count as usize, frames);
        // SAFETY: the caller promises valid inputs of this length.
        unsafe {
            clip.copy_inputs(
                self.order(clip.input_count, |order| &order.0),
                buffer,
                0,
                frames,
            )
        };
        processor.analyze(position, buffer);
        true
    }

    pub(super) fn analyzed(&self) -> bool {
        let mut state = self.state();
        let processor = state.processor.as_mut();
        processor.is_some_and(|processor| succeeded(processor.finish_analysis()))
    }

    /// # Safety
    ///
    /// The clip must describe memory that is valid for this call.
    pub(super) unsafe fn render(&self, position: u64, clip: &Clip) -> bool {
        let State { processor, buffer } = &mut *self.state();
        let Some(processor) = processor else {
            return false;
        };
        let frames = clip.frames as usize;
        buffer.resize(clip.output_count as usize, frames);
        let inputs = self.order(clip.input_count, |order| &order.0);
        let outputs = self.order(clip.output_count, |order| &order.1);
        if !succeeded(processor.render(position, &mut Source(clip, inputs), buffer)) {
            return false;
        }
        for index in 0..buffer.channel_count() {
            let to = outputs.get(index);
            if to >= buffer.channel_count() {
                continue;
            }
            // SAFETY: the bridge passes `output_count` channels.
            let output = unsafe { *clip.outputs.add(to) };
            if !output.is_null() {
                // SAFETY: the caller promises that the channel has room for `frames` samples.
                let output = unsafe { std::slice::from_raw_parts_mut(output, frames) };
                output.copy_from_slice(buffer.channel(index));
            }
        }
        true
    }
}
