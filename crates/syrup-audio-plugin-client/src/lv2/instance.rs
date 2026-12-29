use std::cell::{Cell, UnsafeCell};
use std::ffi::{CStr, c_char, c_void};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use syrup_audio_processors_headless::{
    AudioProcessor, BusLayout, ParamStore, Plugin, ProcessSetup, Transport, load_state, save_state,
};

use super::abi::*;
use super::describe::plugin_uri;
use super::events::{Events, Writer, advanced, read};
use super::ports::{Port, PortMap, from_port};
use crate::ports::PortChannels;
use crate::render::{Incoming, Ports, Renderer, contain};

/// The longest part of a block when the host does not name its longest block. Longer blocks are
/// processed in parts.
const USUAL_FRAMES: usize = 4096;

pub(super) struct Instance<P: Plugin> {
    name: String,
    layout: BusLayout,
    pub(super) ports: PortMap,
    pub(super) params: ParamStore,
    main: UnsafeCell<P>,
    renderer: UnsafeCell<Renderer<P::Processor>>,
    connected: UnsafeCell<Connected>,
    urids: Urids,
    sample_rate: f64,
    max_frames: usize,
    latency: AtomicU32,
    schedule: Option<*const Schedule>,
    /// Keeps threads other than the audio thread from preparing at the same time.
    preparing: Mutex<()>,
    /// While this is set, the renderer belongs to a thread of the host that prepares it again.
    is_preparing: AtomicBool,
    wants_restart: Cell<bool>,
    pub(super) state_changed: Arc<AtomicBool>,
}

/// Where the host keeps the data of each port.
struct Connected {
    input: Vec<*mut f32>,
    sidechain: Vec<*mut f32>,
    output: Vec<*mut f32>,
    events_in: *const Sequence,
    events_out: *mut Sequence,
    latency: *mut f32,
    params: Vec<*const f32>,
    /// The last value of each parameter port. The interface can change a parameter before the host
    /// changes its port, so only ports that move count.
    seen: Vec<Option<f32>>,
    /// Holds the input while the output overwrites it.
    _copy: Vec<f32>,
    /// Where each channel of the copy starts.
    copied: Vec<*mut f32>,
    transport: Transport,
}

pub(super) unsafe extern "C" fn instantiate<P: Plugin>(
    descriptor: *const Descriptor,
    sample_rate: f64,
    _bundle: *const c_char,
    features: *const *const Feature,
) -> *mut c_void {
    contain(ptr::null_mut(), || {
        // SAFETY: the host passes our descriptor and a list of features, as LV2 requires.
        let (uri, map, options, schedule) = unsafe {
            (
                CStr::from_ptr((*descriptor).uri),
                feature::<Map>(features, URID_MAP),
                feature::<Setting>(features, OPTIONS),
                feature::<Schedule>(features, SCHEDULE),
            )
        };
        let Some(map) = map else {
            eprintln!("SYRUP cannot create the plugin: the host has no urid:map");
            return ptr::null_mut();
        };
        // SAFETY: features stay valid as long as the plugin.
        let urids = unsafe { Urids::new(&*map) };
        let plugin_descriptor = P::descriptor();
        let mut layouts = plugin_descriptor.layouts();
        let layout = layouts
            .find(|layout| uri.to_bytes() == plugin_uri(&plugin_descriptor, *layout).as_bytes());
        drop(layouts);
        let Some(layout) = layout else {
            return ptr::null_mut();
        };
        let params = match ParamStore::new(P::params()) {
            Ok(params) => params,
            Err(error) => {
                eprintln!("SYRUP cannot create the plugin: {error}");
                return ptr::null_mut();
            }
        };
        // SAFETY: the host passes a list that ends with a zero key, and `int` stands for `i32`.
        let max_frames = options
            .and_then(|options| unsafe { setting::<i32>(options, urids.max_block, urids.int) });
        let max_frames = max_frames.and_then(|frames| usize::try_from(frames).ok());
        let max_frames = max_frames.filter(|frames| *frames > 0);
        let max_frames = max_frames.unwrap_or(USUAL_FRAMES);
        let mut plugin = P::new(&params);
        let processor = plugin.processor(&params);
        let copies = layout.input.channels() + layout.sidechain.channels();
        let mut copy = vec![0.0; copies * max_frames];
        let channels = |count: usize| vec![ptr::null_mut(); count];
        let instance = Instance::<P> {
            ports: PortMap::new(layout),
            connected: UnsafeCell::new(Connected {
                input: channels(layout.input.channels()),
                sidechain: channels(layout.sidechain.channels()),
                output: channels(layout.output.channels()),
                events_in: ptr::null(),
                events_out: ptr::null_mut(),
                latency: ptr::null_mut(),
                params: vec![ptr::null(); params.len()],
                seen: vec![None; params.len()],
                copied: copy
                    .chunks_mut(max_frames)
                    .map(<[f32]>::as_mut_ptr)
                    .collect(),
                _copy: copy,
                transport: Transport::default(),
            }),
            renderer: UnsafeCell::new(Renderer::new(processor, &plugin_descriptor, &params)),
            main: UnsafeCell::new(plugin),
            name: plugin_descriptor.name,
            layout,
            params,
            urids,
            sample_rate,
            max_frames,
            latency: AtomicU32::new(0),
            schedule,
            preparing: Mutex::new(()),
            is_preparing: AtomicBool::new(false),
            wants_restart: Cell::new(false),
            state_changed: Arc::default(),
        };
        Box::into_raw(Box::new(instance)).cast()
    })
}

/// # Safety
///
/// `handle` must come from [`instantiate`] with the same `P` and not have been cleaned up.
pub(super) unsafe fn instance<'a, P: Plugin>(handle: *mut c_void) -> &'a Instance<P> {
    // SAFETY: `instantiate` made the instance, and only `cleanup` frees it.
    unsafe { &*handle.cast::<Instance<P>>() }
}

impl<P: Plugin> Instance<P> {
    /// # Safety
    ///
    /// Call this on the main thread only, and never while another result of it is alive.
    #[allow(clippy::mut_from_ref)]
    pub(super) unsafe fn main(&self) -> &mut P {
        // SAFETY: the caller guarantees exclusive use on the main thread.
        unsafe { &mut *self.main.get() }
    }

    fn prepare(&self) {
        let _guard = self
            .preparing
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // SAFETY: the guard keeps other threads out, and the audio thread leaves the renderer alone
        // while the plugin is inactive or `is_preparing` is set.
        let renderer = unsafe { &mut *self.renderer.get() };
        let setup = ProcessSetup {
            sample_rate: self.sample_rate,
            max_frames: self.max_frames,
            layout: self.layout,
        };
        let result = contain(Err("it panicked".into()), || {
            renderer.prepare(&setup, false)
        });
        match result {
            Ok(()) => {
                let latency = renderer.processor().latency();
                self.latency.store(latency, Ordering::Relaxed);
            }
            Err(error) => {
                renderer.fail();
                eprintln!("SYRUP plugin could not start: {error}");
            }
        }
    }

    /// Asks the host to prepare the processor on another thread, if a parameter needs that.
    fn follow_restart(&self) {
        let Some(schedule) = self.schedule else {
            return;
        };
        if self.params.take_restart() {
            self.wants_restart.set(true);
        }
        if self.wants_restart.get() && !self.is_preparing.load(Ordering::Acquire) {
            self.is_preparing.store(true, Ordering::Release);
            // SAFETY: the feature lives as long as the plugin, and the host copies the byte.
            let result = unsafe {
                ((*schedule).schedule_work)((*schedule).handle, 1, ptr::from_ref(&0_u8).cast())
            };
            let is_accepted = result == SUCCESS;
            self.wants_restart.set(!is_accepted);
            if !is_accepted {
                self.is_preparing.store(false, Ordering::Release);
            }
        }
    }

    fn run(&self, frames: usize) {
        // SAFETY: LV2 calls `run` and `connect_port` on one audio thread at a time.
        let connected = unsafe { &mut *self.connected.get() };
        for (index, port) in connected.params.iter().enumerate() {
            // SAFETY: the host connects parameter ports to one number each, or leaves them null.
            let Some(value) = (unsafe { port.as_ref() }).copied() else {
                continue;
            };
            if connected.seen[index].replace(value) == Some(value) || !value.is_finite() {
                continue;
            }
            let value = from_port(&self.params, index, value);
            if self.params.get(index) as f32 != value as f32 {
                self.params.set(index, value);
            }
        }
        self.follow_restart();
        // SAFETY: the host connects this port to a sequence with room for events, or leaves it
        // null.
        let mut writer = unsafe { Writer::new(connected.events_out, self.urids) };
        if self.state_changed.swap(false, Ordering::Relaxed) {
            writer.state_changed();
        }
        if self.is_preparing.load(Ordering::Acquire) {
            for channel in connected.output.iter().filter(|channel| !channel.is_null()) {
                // SAFETY: the host connects audio ports to `frames` samples each.
                unsafe { ptr::write_bytes(*channel, 0, frames) };
            }
        } else {
            // SAFETY: the audio thread owns the renderer while the plugin is active and nothing
            // prepares it.
            let renderer = unsafe { &mut *self.renderer.get() };
            let mut start = 0;
            while start < frames {
                let end = frames.min(start + self.max_frames);
                self.part(renderer, connected, &mut writer, (start, end), frames);
                start = end;
            }
        }
        // SAFETY: the host connects this port to one number, or leaves it null.
        if let Some(latency) = unsafe { connected.latency.as_mut() } {
            *latency = self.latency.load(Ordering::Relaxed) as f32;
        }
    }

    fn part(
        &self,
        renderer: &mut Renderer<P::Processor>,
        connected: &mut Connected,
        writer: &mut Writer,
        (start, end): (usize, usize),
        frames: usize,
    ) {
        let length = end - start;
        let is_copied = connected.keep_input(start, length);
        let port = |list: &[*mut f32], first: usize| {
            let is_complete = !list.is_empty() && list.iter().all(|channel| !channel.is_null());
            if !is_complete {
                return None;
            }
            // SAFETY: the host connects audio ports to `frames` samples each, and the copies hold
            // `length` samples.
            unsafe {
                if is_copied {
                    PortChannels::new(connected.copied[first..].as_ptr(), list.len(), length)
                } else {
                    Some(PortChannels::new(list.as_ptr(), list.len(), frames)?.after(start))
                }
            }
        };
        let input = port(&connected.input, 0);
        let sidechain = port(&connected.sidechain, connected.input.len());
        let count = connected.output.len();
        // SAFETY: the host connects audio ports to `frames` samples each.
        let output = unsafe { PortChannels::new(connected.output.as_ptr(), count, frames) };
        let Some(mut output) = output.map(|output| output.after(start)) else {
            return;
        };
        output.load(input.as_ref());
        // SAFETY: the host connects this port to a sequence that stays valid for the whole call.
        let events = unsafe { Events::new(connected.events_in, &self.urids) };
        let last = Cell::new((connected.transport, 0));
        let incoming = events.filter_map(|(frame, kind, body)| {
            let frame = usize::try_from(frame).unwrap_or(0).min(frames - 1);
            if !(start..end).contains(&frame) {
                return None;
            }
            let incoming = read(kind, body, &self.urids, self.sample_rate)?;
            if let Incoming::Transport(transport) = incoming {
                last.set((transport, frame - start));
            }
            Some(((frame - start) as u32, incoming))
        });
        renderer.render(
            &self.name,
            &self.params,
            length,
            Ports { output, sidechain },
            connected.transport,
            None,
            incoming,
            |outgoing| writer.add_all(start as u32, outgoing),
        );
        let (transport, frame) = last.get();
        connected.transport = advanced(transport, length - frame, self.sample_rate);
    }
}

impl Connected {
    /// Copies the input if the host uses memory of one channel for the output of another, because
    /// the output would overwrite it. Returns whether it did.
    fn keep_input(&mut self, start: usize, frames: usize) -> bool {
        let inputs = self.input.iter().chain(&self.sidechain).enumerate();
        let is_shared = inputs.clone().any(|(index, input)| {
            let mut outputs = self.output.iter().enumerate();
            !input.is_null()
                && outputs.any(|(other, output)| {
                    output == input && (other != index || index >= self.input.len())
                })
        });
        if !is_shared {
            return false;
        }
        for (index, input) in inputs.filter(|(_, input)| !input.is_null()) {
            // SAFETY: the host connects audio ports to at least `start + frames` samples, and each
            // copy holds the longest part of a block.
            unsafe { ptr::copy_nonoverlapping(input.add(start), self.copied[index], frames) };
        }
        true
    }
}

pub(super) unsafe extern "C" fn connect_port<P: Plugin>(
    handle: *mut c_void,
    port: u32,
    data: *mut c_void,
) {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(handle) };
    // SAFETY: LV2 calls `run` and `connect_port` on one audio thread at a time.
    let connected = unsafe { &mut *instance.connected.get() };
    match instance.ports.find(port as usize) {
        Port::Input(index) => connected.input[index] = data.cast(),
        Port::Sidechain(index) => connected.sidechain[index] = data.cast(),
        Port::Output(index) => connected.output[index] = data.cast(),
        Port::EventsIn => connected.events_in = data.cast(),
        Port::EventsOut => connected.events_out = data.cast(),
        Port::Latency => connected.latency = data.cast(),
        Port::Param(index) => {
            if let Some(param) = connected.params.get_mut(index) {
                *param = data.cast();
            }
        }
    }
}

pub(super) unsafe extern "C" fn activate<P: Plugin>(handle: *mut c_void) {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(handle) };
    instance.prepare();
    // SAFETY: the audio thread does not run while the host activates the plugin.
    unsafe { &mut *instance.connected.get() }.transport = Transport::default();
    let guard = instance.preparing.lock();
    // SAFETY: as above, and the guard keeps other threads out.
    unsafe { &mut *instance.renderer.get() }.reset();
    drop(guard);
}

pub(super) unsafe extern "C" fn run<P: Plugin>(handle: *mut c_void, frames: u32) {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(handle) };
    contain((), || instance.run(frames as usize));
}

pub(super) unsafe extern "C" fn deactivate<P: Plugin>(handle: *mut c_void) {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(handle) };
    let _guard = instance.preparing.lock();
    // SAFETY: the audio thread no longer runs, and the guard keeps other threads out.
    unsafe { &mut *instance.renderer.get() }.release();
}

pub(super) unsafe extern "C" fn cleanup<P: Plugin>(handle: *mut c_void) {
    // SAFETY: the host calls this once, last, for our plugin.
    let instance = unsafe { Box::from_raw(handle.cast::<Instance<P>>()) };
    contain((), move || drop(instance));
}

struct Tables<P>(std::marker::PhantomData<P>);

impl<P: Plugin> Tables<P> {
    const STATE: State = State {
        save: save::<P>,
        restore: restore::<P>,
    };
    const WORKER: Worker = Worker {
        work: work::<P>,
        work_response,
        end_run: None,
    };
}

pub(super) unsafe extern "C" fn extension_data<P: Plugin>(uri: *const c_char) -> *const c_void {
    // SAFETY: the host passes a valid string.
    let uri = unsafe { CStr::from_ptr(uri) };
    if uri == STATE {
        ptr::from_ref(const { &Tables::<P>::STATE }).cast()
    } else if uri == WORKER {
        ptr::from_ref(const { &Tables::<P>::WORKER }).cast()
    } else {
        ptr::null()
    }
}

unsafe extern "C" fn work<P: Plugin>(
    handle: *mut c_void,
    _respond: Respond,
    _respond_handle: *mut c_void,
    _size: u32,
    _data: *const c_void,
) -> u32 {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(handle) };
    instance.prepare();
    instance.is_preparing.store(false, Ordering::Release);
    SUCCESS
}

unsafe extern "C" fn work_response(_handle: *mut c_void, _size: u32, _data: *const c_void) -> u32 {
    SUCCESS
}

unsafe extern "C" fn save<P: Plugin>(
    handle: *mut c_void,
    store: Store,
    store_handle: *mut c_void,
    _flags: u32,
    _features: *const *const Feature,
) -> u32 {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(handle) };
    contain(ERROR_UNKNOWN, || {
        // SAFETY: hosts save state on the main thread only.
        let extra = unsafe { instance.main() }.save_extra();
        let bytes = save_state(&instance.params, &extra);
        // SAFETY: the host copies the bytes before it returns.
        unsafe {
            store(
                store_handle,
                instance.urids.plugin_state,
                bytes.as_ptr().cast(),
                bytes.len(),
                instance.urids.chunk,
                PORTABLE_BYTES,
            )
        }
    })
}

unsafe extern "C" fn restore<P: Plugin>(
    handle: *mut c_void,
    retrieve: Retrieve,
    retrieve_handle: *mut c_void,
    _flags: u32,
    _features: *const *const Feature,
) -> u32 {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(handle) };
    contain(ERROR_UNKNOWN, || {
        let (mut size, mut kind, mut flags) = (0, 0, 0);
        // SAFETY: the host fills the numbers, and its bytes stay valid until `restore` returns.
        let bytes = unsafe {
            let key = instance.urids.plugin_state;
            let bytes = retrieve(retrieve_handle, key, &mut size, &mut kind, &mut flags);
            if bytes.is_null() {
                return ERROR_NO_PROPERTY;
            }
            std::slice::from_raw_parts(bytes.cast::<u8>(), size)
        };
        if kind != instance.urids.chunk {
            return ERROR_BAD_TYPE;
        }
        let result = load_state(&instance.params, bytes)
            .map_err(Into::into)
            // SAFETY: hosts load state on the main thread only.
            .and_then(|extra| unsafe { instance.main() }.load_extra(extra));
        match result {
            Ok(()) => SUCCESS,
            Err(error) => {
                eprintln!("SYRUP could not load plugin state: {error}");
                ERROR_UNKNOWN
            }
        }
    })
}
