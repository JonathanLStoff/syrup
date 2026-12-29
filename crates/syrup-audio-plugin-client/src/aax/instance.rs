use std::cell::{RefCell, UnsafeCell};
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use syrup_audio_basics::ChannelSet;
use syrup_audio_basics::midi::{MidiMessage, Ump};
use syrup_audio_processors_headless::{
    AudioProcessor, BusLayout, EditorHost, ParamEdit, ParamStore, Plugin, PluginDescriptor,
    ProcessSetup, Transport, load_state, save_state,
};
use syrup_rt::SharedQueue;

use super::effect::{Block, EditKind, HostWindow, Midi, SendMidi, TransportState};
use super::offline::Offline;
use super::stems::Order;
use crate::editor::Session;
use crate::ports::PortChannels;
use crate::render::{Incoming, Outgoing, Ports, Renderer};

/// AAX never asks for more samples at once.
const MAX_FRAMES: usize = 1024;
const LEAST_UPDATES: usize = 4096;

#[derive(Clone, Copy, Debug)]
struct Update {
    state: i64,
    index: usize,
    value: f64,
}

struct Audio<A> {
    renderer: Renderer<A>,
    next: Option<Update>,
    sidechain: Vec<*mut f32>,
    is_sysex_open: bool,
    inputs: Bus,
    outputs: Bus,
}

/// The host's channels in SYRUP's order.
struct Bus {
    order: Order,
    pointers: Vec<*mut f32>,
}

impl Bus {
    fn new(channels: ChannelSet) -> Self {
        Self {
            order: Order::new(channels),
            pointers: vec![std::ptr::null_mut(); channels.channels()],
        }
    }

    /// # Safety
    ///
    /// `host` must be null or list one channel for each of this bus, each null or valid for
    /// `frames` samples that nothing else uses while the result exists.
    unsafe fn port(&mut self, host: *const *mut f32, frames: usize) -> Option<PortChannels> {
        if host.is_null() {
            return None;
        }
        for (index, pointer) in self.pointers.iter_mut().enumerate() {
            // SAFETY: the caller promises this many channels, and the order only swaps them.
            *pointer = unsafe { *host.add(self.order.get(index)) };
        }
        // SAFETY: as above.
        unsafe { PortChannels::new(self.pointers.as_ptr(), self.pointers.len(), frames) }
    }
}

/// A plugin instance in Pro Tools.
///
/// The host numbers its parameter changes and tells the audio thread which number a block has
/// reached. So there are two sets of values: `shown` follows the host and the editor at once, and
/// `params` belongs to the audio thread, which catches up at the right block.
pub(super) struct Instance<P: Plugin> {
    pub(super) descriptor: PluginDescriptor,
    pub(super) shown: ParamStore,
    params: ParamStore,
    compared: ParamStore,
    main: UnsafeCell<P>,
    audio: UnsafeCell<Audio<P::Processor>>,
    /// Held by the thread that uses `audio`.
    is_audio_used: AtomicBool,
    output_channels: usize,
    staged: Mutex<Vec<(usize, f64)>>,
    updates: SharedQueue<Update>,
    is_behind: AtomicBool,
    is_reset_wanted: AtomicBool,
    saved: RefCell<Vec<u8>>,
    editor: RefCell<Option<Rc<Session>>>,
    pub(super) offline: Offline,
}

fn known(value: f64) -> Option<f64> {
    value.is_finite().then_some(value)
}

fn flag(value: i8) -> Option<bool> {
    (value >= 0).then_some(value > 0)
}

fn read_transport(state: &TransportState, sample_rate: f64) -> Transport {
    let meter = u16::try_from(state.meter_top)
        .ok()
        .zip(u16::try_from(state.meter_bottom).ok());
    Transport {
        playing: flag(state.is_playing),
        recording: flag(state.is_recording),
        tempo: known(state.tempo),
        time_signature: meter.filter(|(top, bottom)| *top > 0 && *bottom > 0),
        beats: known(state.beats),
        seconds: state
            .has_samples
            .then_some(state.samples as f64 / sample_rate),
        bar_start: known(state.bar_start),
        loop_beats: known(state.loop_start).zip(known(state.loop_end)),
    }
}

/// Long messages come in pieces of up to four bytes. `is_open` says that one has started.
fn read_midi(packet: &Midi, is_open: &mut bool) -> Option<(u32, Incoming<'static>)> {
    let bytes = packet.bytes.get(..packet.length as usize)?;
    let frame = if packet.is_immediate == 0 {
        packet.frame
    } else {
        0
    };
    let is_first = bytes.first() == Some(&0xF0);
    let packet = if is_first || *is_open {
        let is_last = bytes.last() == Some(&0xF7);
        let data = bytes.strip_prefix(&[0xF0]).unwrap_or(bytes);
        let data = data.strip_suffix(&[0xF7]).unwrap_or(data);
        *is_open = !is_last;
        Ump::sysex_part(0, is_first, is_last, data)
    } else {
        Ump::from_midi1(0, MidiMessage::from_bytes(bytes)?)
    };
    Some((frame, Incoming::Midi(packet)))
}

fn write_midi(node: *mut std::ffi::c_void, send: SendMidi, outgoing: Outgoing<'_>) {
    for event in outgoing.midi.events() {
        let time = outgoing.start + event.frame;
        for part in outgoing
            .sysex
            .push(&event.packet)
            .unwrap_or_default()
            .chunks(4)
        {
            // SAFETY: the bridge passes a node that is valid for the whole block.
            unsafe { send(node, time, part.as_ptr(), part.len() as u32) };
        }
        if let Some(message) = event.midi1() {
            let (bytes, length) = message.to_bytes();
            // SAFETY: the bridge passes a node that is valid for the whole block.
            unsafe { send(node, time, bytes.as_ptr(), length as u32) };
        }
    }
}

impl<P: Plugin> Instance<P> {
    pub(super) fn new(layout: usize) -> Option<Self> {
        let create = || match ParamStore::new(P::params()) {
            Ok(params) => Some(params),
            Err(error) => {
                eprintln!("SYRUP cannot create the plugin: {error}");
                None
            }
        };
        let params = create()?;
        let mut plugin = P::new(&params);
        let processor = plugin.processor(&params);
        let mut descriptor = P::descriptor();
        let offline = Offline::new(descriptor.layouts());
        let layout = descriptor.layouts().nth(layout)?;
        descriptor.layout = layout;
        let output = match (layout.output, layout.input) {
            (ChannelSet::Disabled, ChannelSet::Disabled) => ChannelSet::Stereo,
            (ChannelSet::Disabled, input) => input,
            (output, _) => output,
        };
        Some(Self {
            shown: create()?,
            compared: create()?,
            audio: UnsafeCell::new(Audio {
                renderer: Renderer::new(processor, &descriptor, &params),
                next: None,
                is_sysex_open: false,
                sidechain: vec![std::ptr::null_mut(); descriptor.layout.sidechain.channels()],
                inputs: Bus::new(descriptor.layout.input),
                outputs: Bus::new(output),
            }),
            is_audio_used: AtomicBool::new(false),
            output_channels: output.channels(),
            staged: Mutex::new(Vec::with_capacity(params.len())),
            updates: SharedQueue::new(LEAST_UPDATES.max(params.len() * 4)),
            params,
            main: UnsafeCell::new(plugin),
            is_behind: AtomicBool::new(false),
            is_reset_wanted: AtomicBool::new(false),
            saved: RefCell::default(),
            editor: RefCell::default(),
            offline,
            descriptor,
        })
    }

    /// Returns the latency in samples. Blocks that come meanwhile are silent.
    pub(super) fn prepare(&self, sample_rate: f64) -> Option<u32> {
        while self.is_audio_used.swap(true, Ordering::Acquire) {
            std::thread::yield_now();
        }
        for index in (0..self.shown.len()).filter(|index| self.shown.spec(*index).restarts) {
            self.params.set(index, self.shown.get(index));
        }
        self.shown.set_prepared(true);
        // SAFETY: the flag keeps the audio thread away.
        let renderer = unsafe { &mut (*self.audio.get()).renderer };
        let latency = Self::prepare_renderer(renderer, sample_rate, self.descriptor.layout);
        self.is_audio_used.store(false, Ordering::Release);
        latency
    }

    fn prepare_renderer(
        renderer: &mut Renderer<P::Processor>,
        sample_rate: f64,
        layout: BusLayout,
    ) -> Option<u32> {
        let setup = ProcessSetup {
            sample_rate,
            max_frames: MAX_FRAMES,
            layout,
        };
        match renderer.prepare(&setup, false) {
            Ok(()) => Some(renderer.processor().latency()),
            Err(error) => {
                eprintln!("SYRUP plugin could not start: {error}");
                None
            }
        }
    }

    pub(super) fn reset(&self) {
        self.is_reset_wanted.store(true, Ordering::Release);
    }

    /// Notes a value from the host, which [`Self::commit`] numbers.
    pub(super) fn stage(&self, index: usize, normalized: f64) {
        let value = self.shown.spec(index).from_normalized(normalized);
        self.shown.set(index, value);
        let mut staged = self.staged.lock().unwrap_or_else(PoisonError::into_inner);
        match staged.iter_mut().find(|(other, _)| *other == index) {
            Some((_, old)) => *old = value,
            None => staged.push((index, value)),
        }
    }

    pub(super) fn commit(&self, state: i64) {
        let mut staged = self.staged.lock().unwrap_or_else(PoisonError::into_inner);
        for (index, value) in staged.drain(..) {
            let update = Update {
                state,
                index,
                value,
            };
            if self.updates.push(update).is_err() {
                self.is_behind.store(true, Ordering::Release);
            }
        }
    }

    fn catch_up(&self, next: &mut Option<Update>, state: i64) {
        while let Some(update) = next.take().or_else(|| self.updates.pop()) {
            if update.state > state {
                *next = Some(update);
                break;
            }
            self.params.set(update.index, update.value);
        }
        if self.is_behind.swap(false, Ordering::AcqRel) {
            for index in 0..self.params.len() {
                self.params.set(index, self.shown.get(index));
            }
        }
    }

    /// # Safety
    ///
    /// The block must describe memory that is valid for this call, and calls must not overlap.
    ///
    /// Returns how much quieter the plugin made the sound: 0 for not at all, 1 for silent.
    pub(super) unsafe fn render(&self, block: &Block) -> f32 {
        if self.is_audio_used.swap(true, Ordering::Acquire) {
            for channel in 0..self.output_channels {
                // SAFETY: the bridge passes one pointer to `frames` samples for each channel.
                unsafe { (*block.outputs.add(channel)).write_bytes(0, block.frames as usize) };
            }
            return 0.0;
        }
        // SAFETY: the caller promises that calls do not overlap, and the flag keeps
        // `Self::prepare` away.
        let audio = unsafe { &mut *self.audio.get() };
        // SAFETY: as promised by the caller.
        let reduction = unsafe { self.render_with(audio, block) };
        self.is_audio_used.store(false, Ordering::Release);
        reduction
    }

    /// # Safety
    ///
    /// The block must describe memory that is valid for this call.
    unsafe fn render_with(&self, audio: &mut Audio<P::Processor>, block: &Block) -> f32 {
        self.catch_up(&mut audio.next, block.state);
        if self.is_reset_wanted.swap(false, Ordering::AcqRel) {
            audio.renderer.reset();
        }
        let frames = block.frames as usize;
        let layout = self.descriptor.layout;
        // SAFETY: the bridge passes one pointer for each channel of the layout, and the host gives
        // each of them `frames` samples.
        let (input, output) = unsafe {
            (
                audio.inputs.port(block.inputs, frames),
                audio.outputs.port(block.outputs, frames),
            )
        };
        let input = input.filter(|_| layout.input.channels() > 0);
        let Some(mut output) = output else {
            return 0.0;
        };
        output.load(input.as_ref());
        if frames > MAX_FRAMES {
            return 0.0;
        }
        let sidechain = if block.sidechain.is_null() || audio.sidechain.is_empty() {
            None
        } else {
            audio.sidechain.fill(block.sidechain);
            // SAFETY: every pointer is the host's one sidechain channel of `frames` samples.
            unsafe { PortChannels::new(audio.sidechain.as_ptr(), audio.sidechain.len(), frames) }
        };
        let midi: &[Midi] = if block.midi.is_null() {
            &[]
        } else {
            // SAFETY: the bridge passes this many packets.
            unsafe { std::slice::from_raw_parts(block.midi, block.midi_count as usize) }
        };
        let (node, send) = (block.midi_output, block.send_midi);
        audio.renderer.render(
            &self.descriptor.name,
            &self.params,
            frames,
            Ports {
                output: if layout.output.channels() > 0 {
                    output
                } else {
                    PortChannels::empty(frames)
                },
                sidechain,
            },
            read_transport(&block.transport, audio.renderer.sample_rate()),
            None,
            midi.iter()
                .filter_map(|packet| read_midi(packet, &mut audio.is_sysex_open)),
            |outgoing| {
                if let Some(send) = send {
                    write_midi(node, send, outgoing);
                }
            },
        );
        let reduction = audio.renderer.gain_reduction().max(0.0);
        1.0 - 10f64.powf(-reduction / 20.0) as f32
    }

    /// # Safety
    ///
    /// Only the main thread may call this.
    pub(super) unsafe fn save(&self) -> usize {
        // SAFETY: the caller promises that this is the main thread.
        let extra = unsafe { &*self.main.get() }.save_extra();
        let state = save_state(&self.shown, &extra);
        let length = state.len();
        self.saved.replace(state);
        length
    }

    pub(super) fn saved(&self) -> Vec<u8> {
        self.saved.take()
    }

    fn bypass(&self) -> Option<usize> {
        (0..self.shown.len()).find(|index| self.shown.spec(*index).bypass)
    }

    /// Restores everything but the bypass switch, which the host keeps itself.
    ///
    /// # Safety
    ///
    /// Only the main thread may call this.
    pub(super) unsafe fn load(&self, bytes: &[u8]) -> bool {
        let bypass = self.bypass().map(|index| (index, self.shown.get(index)));
        let result = load_state(&self.shown, bytes)
            .map_err(Into::into)
            // SAFETY: the caller promises that this is the main thread.
            .and_then(|extra| unsafe { &mut *self.main.get() }.load_extra(extra));
        if let Some((index, value)) = bypass {
            self.shown.set(index, value);
        }
        if let Err(error) = &result {
            eprintln!("SYRUP could not load plugin state: {error}");
        }
        result.is_ok()
    }

    /// Whether saved state equals the current one, apart from the bypass switch.
    ///
    /// # Safety
    ///
    /// Only the main thread may call this.
    pub(super) unsafe fn matches(&self, bytes: &[u8]) -> bool {
        let Ok(extra) = load_state(&self.compared, bytes) else {
            return false;
        };
        let bypass = self.bypass();
        let mut others = (0..self.shown.len()).filter(|index| Some(*index) != bypass);
        others.all(|index| {
            let normalized = |params: &ParamStore| {
                params.spec(index).to_normalized(params.get(index))
            };
            (normalized(&self.shown) - normalized(&self.compared)).abs() < 1e-9
        })
            // SAFETY: the caller promises that this is the main thread.
            && unsafe { &*self.main.get() }.save_extra() == extra
    }

    /// # Safety
    ///
    /// Only the main thread may call this.
    pub(super) unsafe fn create_editor(&self) -> bool {
        self.close_editor();
        // SAFETY: the caller promises that this is the main thread.
        let session = Session::new(unsafe { &mut *self.main.get() });
        let exists = session.is_some();
        self.editor.replace(session);
        exists
    }

    /// # Safety
    ///
    /// Only the main thread may call this.
    pub(super) unsafe fn open_offline(&self) -> bool {
        // SAFETY: the caller promises that this is the main thread.
        let processor = unsafe { &mut *self.main.get() }.offline(&self.shown);
        if processor.is_none() {
            eprintln!(
                "SYRUP: \"{}\" says that it works offline but has no offline processor",
                self.descriptor.name
            );
        }
        self.offline.open(processor)
    }

    pub(super) fn session(&self) -> Option<Rc<Session>> {
        self.editor.borrow().clone()
    }

    pub(super) fn open_editor(&self, parent: *mut std::ffi::c_void, window: HostWindow) -> bool {
        let Some(session) = self.session() else {
            return false;
        };
        let Some(parent) = crate::editor::window_from_pointer(parent) else {
            return false;
        };
        let host = Rc::new(Host {
            shown: self.shown.clone(),
            window,
            session: Rc::downgrade(&session),
        });
        let result = session.open(parent, host);
        if let Err(error) = &result {
            eprintln!("SYRUP could not open the editor: {error}");
        }
        result.is_ok()
    }

    pub(super) fn close_editor(&self) {
        if let Some(session) = self.session() {
            session.close();
        }
    }
}

struct Host {
    shown: ParamStore,
    window: HostWindow,
    session: Weak<Session>,
}

impl EditorHost for Host {
    fn params(&self) -> &ParamStore {
        &self.shown
    }

    fn edit(&self, edit: ParamEdit) {
        let (index, kind, normalized) = EditKind::of(edit, &self.shown);
        if let ParamEdit::Change { index, value } = edit {
            self.shown.set(index, value);
        }
        // SAFETY: the bridge closes the editor before its objects go away.
        unsafe { (self.window.edit)(self.window.params, index as u32, kind, normalized) };
    }

    fn state_changed(&self) {
        // SAFETY: the bridge closes the editor before its objects go away.
        unsafe { (self.window.edit)(self.window.params, 0, EditKind::STATE, 0.0) };
    }

    fn request_size(&self, width: u32, height: u32) -> bool {
        let Some(session) = self.session.upgrade() else {
            return false;
        };
        let size = session.to_host((width, height));
        // SAFETY: the bridge closes the editor before its objects go away.
        let accepted = unsafe { (self.window.resize)(self.window.window, size.0, size.1) };
        if accepted {
            session.set_size(size);
        }
        accepted
    }
}
