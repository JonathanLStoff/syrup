use std::ffi::c_void;
use std::ptr;

use syrup_audio_processors_headless::{AudioProcessor, BusLayout, ParamStore};
use syrup_rt::Workgroup;

use super::abi::*;
use super::events::{EventList, EventOutput, MIDI_1, Packets, Queue, transport};
use crate::ports::PortChannels;
use crate::render::{Ports, Renderer};

pub(super) const MAX_NOTIFIED: usize = 64;

const EMPTY: Buffer = Buffer {
    channels: 1,
    bytes: 0,
    data: ptr::null_mut(),
};

/// Memory for the channels of one bus, for when the host brings none.
struct Buffers {
    samples: Vec<f32>,
    frames: usize,
    list: Box<BufferList>,
    pointers: Vec<*mut f32>,
}

impl Buffers {
    fn new() -> Self {
        Self {
            samples: Vec::new(),
            frames: 0,
            list: Box::new(BufferList {
                count: 0,
                buffers: [EMPTY; MAX_CHANNELS],
            }),
            pointers: Vec::with_capacity(MAX_CHANNELS),
        }
    }

    fn prepare(&mut self, channels: usize, frames: usize) {
        self.samples = vec![0.0; channels * frames];
        self.frames = frames;
        self.list.count = channels as u32;
    }

    fn own(&mut self, channel: usize) -> *mut f32 {
        self.samples[channel * self.frames..].as_mut_ptr()
    }

    /// Fills the list with this memory for a block of so many frames.
    fn offer(&mut self, frames: u32) {
        for channel in 0..self.list.count as usize {
            self.list.buffers[channel] = Buffer {
                channels: 1,
                bytes: frames * 4,
                data: self.own(channel).cast(),
            };
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Source {
    Nothing,
    Callback(RenderCallbackInfo),
    Unit(Connection),
}

/// One input bus and where its audio comes from.
pub(super) struct Input {
    pub(super) source: Source,
    buffers: Buffers,
}

impl Input {
    fn new() -> Self {
        Self {
            source: Source::Nothing,
            buffers: Buffers::new(),
        }
    }

    /// Gets a block from the host. The pointers to it are then in `buffers.pointers`, one for each
    /// of `channels`. A bus with fewer channels repeats its last one.
    ///
    /// # Safety
    ///
    /// `time` must be what the host passed for this block.
    unsafe fn pull(
        &mut self,
        time: *const c_void,
        bus: u32,
        frames: u32,
        channels: usize,
    ) -> Status {
        let buffers = &mut self.buffers;
        buffers.pointers.clear();
        buffers.offer(frames);
        let list = &raw mut *buffers.list;
        let mut flags = 0;
        // SAFETY: the host set this source for blocks of up to the longest length, and the list
        // has a buffer of that length for each channel of the bus.
        let status = unsafe {
            match self.source {
                Source::Nothing => return NO_CONNECTION,
                Source::Callback(RenderCallbackInfo { callback, user }) => match callback {
                    Some(callback) => callback(user, &mut flags, time, bus, frames, list),
                    None => return NO_CONNECTION,
                },
                Source::Unit(Connection { unit, output, .. }) => {
                    render_unit(unit, &mut flags, time, output, frames, list)
                }
            }
        };
        if status != OK {
            return status;
        }
        let Some(last) = (buffers.samples.len() / buffers.frames.max(1)).checked_sub(1) else {
            return OK;
        };
        for channel in 0..channels {
            let channel = channel.min(last);
            let given = buffers.list.buffers[channel].data.cast::<f32>();
            let pointer = if given.is_null() {
                buffers.own(channel)
            } else {
                given
            };
            buffers.pointers.push(pointer);
        }
        OK
    }

    /// # Safety
    ///
    /// The last [`Input::pull`] must be for this block and have succeeded.
    unsafe fn port(&self, frames: usize) -> Option<PortChannels> {
        let pointers = &self.buffers.pointers;
        // SAFETY: the host filled each of these with `frames` samples.
        unsafe { PortChannels::new(pointers.as_ptr(), pointers.len(), frames) }
    }
}

pub(super) type Notified = (RenderCallback, *mut c_void);

/// Everything that the audio thread uses.
pub(super) struct Audio<A> {
    pub(super) renderer: Renderer<A>,
    pub(super) inputs: [Input; 2],
    pub(super) callbacks: Option<HostCallbacks>,
    pub(super) midi_output: Option<MidiOutput>,
    /// Used instead of `midi_output` if the host sets both.
    pub(super) event_output: Option<EventOutput>,
    /// The version of MIDI that the host wants from the plugin.
    pub(super) host_protocol: i32,
    pub(super) queue: Queue,
    pub(super) notified: Vec<Notified>,
    pub(super) layout: BusLayout,
    pub(super) sample_rate: f64,
    output: Buffers,
    packets: Packets,
    events: EventList,
}

/// One call of the host for audio.
#[derive(Clone, Copy)]
pub(super) struct Block {
    pub(super) flags: *mut u32,
    pub(super) time: *const c_void,
    pub(super) frames: u32,
    pub(super) data: *mut BufferList,
}

impl Block {
    /// # Safety
    ///
    /// The host must have passed this block, with memory for its audio in every buffer.
    pub(super) unsafe fn silence(self) {
        // SAFETY: the host allocated `count` buffers with the size that each one names.
        unsafe {
            for index in 0..(*self.data).count as usize {
                let buffer = &*(&raw const (*self.data).buffers)
                    .cast::<Buffer>()
                    .add(index);
                if !buffer.data.is_null() {
                    ptr::write_bytes(buffer.data.cast::<u8>(), 0, buffer.bytes as usize);
                }
            }
        }
    }
}

impl<A: AudioProcessor> Audio<A> {
    pub(super) fn new(renderer: Renderer<A>, layout: BusLayout) -> Self {
        Self {
            renderer,
            inputs: [Input::new(), Input::new()],
            callbacks: None,
            midi_output: None,
            event_output: None,
            host_protocol: MIDI_1,
            queue: Queue::new(),
            notified: Vec::with_capacity(MAX_NOTIFIED),
            layout,
            sample_rate: 0.0,
            output: Buffers::new(),
            packets: Packets::new(),
            events: EventList::new(),
        }
    }

    /// Gets memory for buses with this many channels.
    pub(super) fn allocate(&mut self, inputs: [usize; 2], output: usize, frames: usize) {
        for (input, channels) in self.inputs.iter_mut().zip(inputs) {
            input.buffers.prepare(channels, frames);
        }
        self.output.prepare(output, frames);
    }

    fn notify(&self, block: Block, phase: u32) {
        // SAFETY: the host passed the flags with the block, and gave these functions with their
        // arguments for such blocks.
        unsafe {
            let flags = *block.flags;
            for (callback, user) in &self.notified {
                let mut flags = flags | phase;
                callback(*user, &mut flags, block.time, 0, block.frames, block.data);
            }
        }
    }

    pub(super) fn workgroup(&mut self) -> &mut Option<Workgroup> {
        &mut self.renderer.workgroup
    }

    /// # Safety
    ///
    /// The host must have passed this block, with at most as many frames as were allocated.
    pub(super) unsafe fn render(
        &mut self,
        name: &str,
        params: &ParamStore,
        block: Block,
    ) -> Status {
        self.notify(block, PRE_RENDER);
        // SAFETY: the caller promises the same.
        let status = unsafe { self.process(name, params, block) };
        self.queue.clear();
        let error = if status == OK { 0 } else { POST_RENDER_ERROR };
        self.notify(block, POST_RENDER | error);
        status
    }

    /// # Safety
    ///
    /// As for [`Audio::render`].
    unsafe fn process(&mut self, name: &str, params: &ParamStore, block: Block) -> Status {
        let frames = block.frames as usize;
        // SAFETY: the host allocated `count` buffers.
        unsafe {
            if (*block.data).count != self.output.list.count {
                return BAD_PARAMETER;
            }
            let buffers = (&raw mut (*block.data).buffers).cast::<Buffer>();
            self.output.pointers.clear();
            for index in 0..self.output.list.count as usize {
                let buffer = &mut *buffers.add(index);
                if buffer.data.is_null() {
                    buffer.data = self.output.own(index).cast();
                } else if buffer.channels != 1 || buffer.bytes < block.frames * 4 {
                    return BAD_PARAMETER;
                }
                buffer.bytes = block.frames * 4;
                self.output.pointers.push(buffer.data.cast());
            }
        }
        let has_input = self.layout.input.channels() > 0;
        let has_sidechain = self.layout.sidechain.channels() > 0;
        let [main, side] = &mut self.inputs;
        let input = if has_input {
            // SAFETY: the time came with this block.
            let status =
                unsafe { main.pull(block.time, 0, block.frames, self.layout.input.channels()) };
            if status != OK {
                return status;
            }
            // SAFETY: this block was just pulled.
            unsafe { main.port(frames) }
        } else {
            None
        };
        let sidechain = if has_sidechain {
            let channels = self.layout.sidechain.channels();
            let bus = u32::from(has_input);
            // SAFETY: the time came with this block, and the port is used only if it was pulled.
            unsafe {
                (side.pull(block.time, bus, block.frames, channels) == OK)
                    .then(|| side.port(frames))
                    .flatten()
            }
        } else {
            None
        };
        let mut output = if self.layout.output.channels() == 0 {
            // SAFETY: all buffers were checked above.
            unsafe { block.silence() };
            PortChannels::empty(frames)
        } else {
            let pointers = &self.output.pointers;
            // SAFETY: each buffer has room for `frames` samples, as checked above.
            match unsafe { PortChannels::new(pointers.as_ptr(), pointers.len(), frames) } {
                Some(output) => output,
                None => return BAD_PARAMETER,
            }
        };
        output.load(input.as_ref());
        let transport = self
            .callbacks
            .as_ref()
            .map(|callbacks| transport(callbacks, self.sample_rate))
            .unwrap_or_default();
        self.packets.clear();
        let protocol = self.host_protocol;
        self.events.clear(protocol);
        let (packets, events) = (&mut self.packets, &mut self.events);
        let has_event_output = self.event_output.is_some();
        self.renderer.render(
            name,
            params,
            frames,
            Ports { output, sidechain },
            transport,
            None,
            self.queue.sorted(params, block.frames),
            |outgoing| {
                if has_event_output {
                    events.add_all(&outgoing, protocol);
                } else {
                    packets.add_all(outgoing);
                }
            },
        );
        if let Some(output) = &self.event_output {
            self.events.send(output, block.time);
        } else if let Some(output) = self.midi_output {
            self.packets.send(output, block.time);
        }
        // SAFETY: the host passed the flags with the block.
        unsafe { *block.flags &= !IS_SILENCE };
        OK
    }
}
