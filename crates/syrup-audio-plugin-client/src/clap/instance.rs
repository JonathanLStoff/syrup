use std::cell::{Cell, RefCell, UnsafeCell};
use std::ffi::{CStr, c_char, c_void};
use std::ptr;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::ext::latency::{CLAP_EXT_LATENCY, clap_host_latency};
use clap_sys::ext::note_ports::{
    CLAP_EXT_NOTE_PORTS, CLAP_NOTE_DIALECT_MIDI2, clap_host_note_ports,
};
use clap_sys::ext::params::{CLAP_EXT_PARAMS, CLAP_PARAM_RESCAN_VALUES, clap_host_params};
use clap_sys::ext::thread_pool::{CLAP_EXT_THREAD_POOL, clap_host_thread_pool};
use clap_sys::host::clap_host;
use clap_sys::plugin::{clap_plugin, clap_plugin_descriptor};
use clap_sys::process::*;
use syrup_audio_basics::ScopedNoDenormals;
use syrup_audio_processors_headless::{
    AudioProcessor, BusLayout, ParamStore, Plugin, PluginDescriptor, ProcessSetup, Tail, Workers,
};

use super::{events, extensions};
use crate::editor::Session;
use crate::ports::PortChannels;
use crate::render::{HostSample, Ports, Renderer, contain};

type Work = dyn Fn(u32) + Sync;

pub(super) struct Instance<P: Plugin> {
    raw: clap_plugin,
    pub(super) host: *const clap_host,
    pub(super) descriptor: PluginDescriptor,
    /// The number of the chosen layout.
    pub(super) layout: Cell<usize>,
    pub(super) params: ParamStore,
    main: UnsafeCell<P>,
    renderer: UnsafeCell<Renderer<P::Processor>>,
    /// The work that threads of the host share during [`Workers::run`].
    work: UnsafeCell<Option<*const Work>>,
    has_failed_work: AtomicBool,
    takes_midi2: Cell<bool>,
    pub(super) has_double: bool,
    pub(super) is_active: Cell<bool>,
    pub(super) latency: AtomicU32,
    pub(super) tail: AtomicU32,
    pub(super) editor: RefCell<Option<Rc<Session>>>,
    #[cfg(not(any(windows, target_vendor = "apple")))]
    pub(super) timer: Cell<Option<clap_sys::id::clap_id>>,
}

pub(super) unsafe fn create<P: Plugin>(
    host: *const clap_host,
    descriptor: *const clap_plugin_descriptor,
) -> *const clap_plugin {
    contain(ptr::null(), || {
        let params = match ParamStore::new(P::params()) {
            Ok(params) => params,
            Err(error) => {
                eprintln!("SYRUP cannot create the plugin: {error}");
                return ptr::null();
            }
        };
        let mut plugin = P::new(&params);
        let mut processor = plugin.processor(&params);
        let plugin_descriptor = P::descriptor();
        let instance = Box::into_raw(Box::new(Instance::<P> {
            raw: clap_plugin {
                desc: descriptor,
                plugin_data: ptr::null_mut(),
                init: Some(init::<P>),
                destroy: Some(destroy::<P>),
                activate: Some(activate::<P>),
                deactivate: Some(deactivate::<P>),
                start_processing: Some(start_processing),
                stop_processing: Some(stop_processing),
                reset: Some(reset::<P>),
                process: Some(process::<P>),
                get_extension: Some(get_extension::<P>),
                on_main_thread: Some(on_main_thread),
            },
            host,
            has_double: processor.double().is_some(),
            renderer: UnsafeCell::new(Renderer::new(processor, &plugin_descriptor, &params)),
            descriptor: plugin_descriptor,
            layout: Cell::new(0),
            work: UnsafeCell::new(None),
            has_failed_work: AtomicBool::new(false),
            takes_midi2: Cell::new(false),
            params,
            main: UnsafeCell::new(plugin),
            is_active: Cell::new(false),
            latency: AtomicU32::new(0),
            tail: AtomicU32::new(0),
            editor: RefCell::new(None),
            #[cfg(not(any(windows, target_vendor = "apple")))]
            timer: Cell::new(None),
        }));
        // SAFETY: the instance was just allocated and nothing else refers to it.
        unsafe {
            (*instance).raw.plugin_data = instance.cast();
            &raw const (*instance).raw
        }
    })
}

/// # Safety
///
/// `plugin` must come from [`create`] with the same `P` and not have been destroyed.
pub(super) unsafe fn instance<'a, P: Plugin>(plugin: *const clap_plugin) -> &'a Instance<P> {
    // SAFETY: `create` stored the instance here, and only `destroy` frees it.
    unsafe { &*(*plugin).plugin_data.cast::<Instance<P>>() }
}

/// # Safety
///
/// `host` must be live, and `T` must be the type CLAP gives this extension.
pub(super) unsafe fn host_extension<'a, T>(host: *const clap_host, id: &CStr) -> Option<&'a T> {
    // SAFETY: the caller promises a live host, and its extensions live as long as it does.
    unsafe {
        (*host).get_extension?(host, id.as_ptr())
            .cast::<T>()
            .as_ref()
    }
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

    pub(super) fn layout(&self) -> BusLayout {
        let others = &self.descriptor.other_layouts;
        let other = self.layout.get().checked_sub(1);
        let other = other.and_then(|index| others.get(index));
        other.copied().unwrap_or(self.descriptor.layout)
    }

    pub(super) fn announce_values(&self) {
        // SAFETY: the host outlives the plugin, and its extensions live as long as it does.
        unsafe {
            let params = host_extension::<clap_host_params>(self.host, CLAP_EXT_PARAMS);
            if let Some(rescan) = params.and_then(|params| params.rescan) {
                rescan(self.host, CLAP_PARAM_RESCAN_VALUES);
            }
        }
    }

    pub(super) fn follow_restart(&self) {
        if self.params.take_restart() {
            // SAFETY: the host outlives the plugin, and any thread may call this.
            unsafe {
                if let Some(request) = (*self.host).request_restart {
                    request(self.host);
                }
            }
        }
    }

    fn announce_latency(&self) {
        // SAFETY: the host outlives the plugin, and its extensions live as long as it does.
        unsafe {
            let latency = host_extension::<clap_host_latency>(self.host, CLAP_EXT_LATENCY);
            if let Some(changed) = latency.and_then(|latency| latency.changed) {
                changed(self.host);
            }
        }
    }
}

impl<P: Plugin> Workers for Instance<P> {
    fn run(&self, tasks: u32, work: &(dyn Fn(u32) + Sync)) -> bool {
        // SAFETY: the host outlives the plugin, and its extensions live as long as it does.
        let pool =
            unsafe { host_extension::<clap_host_thread_pool>(self.host, CLAP_EXT_THREAD_POOL) };
        let Some(request) = pool.and_then(|pool| pool.request_exec) else {
            return false;
        };
        // SAFETY: only the audio thread writes this, and only while no worker runs. Workers use
        // the reference during `request` alone, and `work` lives longer than that.
        let is_done = unsafe {
            *self.work.get() = Some(std::mem::transmute::<
                *const (dyn Fn(u32) + Sync),
                *const Work,
            >(work));
            let is_done = request(self.host, tasks);
            *self.work.get() = None;
            is_done
        };
        assert!(
            !self.has_failed_work.swap(false, Ordering::AcqRel),
            "a task on a thread of the host panicked"
        );
        is_done
    }
}

pub(super) unsafe extern "C" fn run_task<P: Plugin>(plugin: *const clap_plugin, task: u32) {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(plugin) };
    let is_done = contain(false, || {
        let _denormals = ScopedNoDenormals::new();
        // SAFETY: the host calls this only while the audio thread waits in `Workers::run`, which
        // keeps the work alive.
        unsafe {
            if let Some(work) = *instance.work.get() {
                (*work)(task);
            }
        }
        true
    });
    if !is_done {
        instance.has_failed_work.store(true, Ordering::Release);
    }
}

unsafe extern "C" fn init<P: Plugin>(plugin: *const clap_plugin) -> bool {
    // SAFETY: the host passes our live plugin, outlives it, and allows questions from here on.
    unsafe {
        let instance = instance::<P>(plugin);
        if !instance.descriptor.midi_output {
            return true;
        }
        let ports = host_extension::<clap_host_note_ports>(instance.host, CLAP_EXT_NOTE_PORTS);
        let dialects = ports.and_then(|ports| ports.supported_dialects);
        let dialects = dialects.map_or(0, |dialects| dialects(instance.host));
        instance
            .takes_midi2
            .set(dialects & CLAP_NOTE_DIALECT_MIDI2 != 0);
    }
    true
}

unsafe extern "C" fn destroy<P: Plugin>(plugin: *const clap_plugin) {
    // SAFETY: the host calls this once, last, on the main thread, for our plugin.
    let instance = unsafe { Box::from_raw((*plugin).plugin_data.cast::<Instance<P>>()) };
    contain((), move || {
        instance.close_editor();
        drop(instance);
    });
}

unsafe extern "C" fn activate<P: Plugin>(
    plugin: *const clap_plugin,
    sample_rate: f64,
    _min_frames: u32,
    max_frames: u32,
) -> bool {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(plugin) };
    contain(false, || {
        // SAFETY: the plugin is inactive here, so the audio thread does not use this.
        let renderer = unsafe { &mut *instance.renderer.get() };
        let setup = ProcessSetup {
            sample_rate,
            max_frames: max_frames as usize,
            layout: instance.layout(),
        };
        if let Err(error) = renderer.prepare(&setup, false) {
            eprintln!("SYRUP plugin could not start: {error}");
            return false;
        }
        let latency = renderer.processor().latency();
        if instance.latency.swap(latency, Ordering::Relaxed) != latency {
            instance.announce_latency();
        }
        let tail = match renderer.processor().tail() {
            Tail::None => 0,
            Tail::Frames(frames) => frames.min(i32::MAX as u32 - 1),
            Tail::Infinite => i32::MAX as u32,
        };
        instance.tail.store(tail, Ordering::Relaxed);
        instance.is_active.set(true);
        true
    })
}

unsafe extern "C" fn deactivate<P: Plugin>(plugin: *const clap_plugin) {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(plugin) };
    instance.is_active.set(false);
    // SAFETY: the plugin is no longer processing, so the audio thread does not use this.
    unsafe { &mut *instance.renderer.get() }.release();
}

unsafe extern "C" fn start_processing(_plugin: *const clap_plugin) -> bool {
    true
}

unsafe extern "C" fn stop_processing(_plugin: *const clap_plugin) {}

unsafe extern "C" fn on_main_thread(_plugin: *const clap_plugin) {}

unsafe extern "C" fn reset<P: Plugin>(plugin: *const clap_plugin) {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(plugin) };
    // SAFETY: CLAP calls this on the audio thread, never during `process`.
    let renderer = unsafe { &mut *instance.renderer.get() };
    renderer.reset();
}

unsafe extern "C" fn get_extension<P: Plugin>(
    plugin: *const clap_plugin,
    id: *const c_char,
) -> *const c_void {
    if id.is_null() {
        return ptr::null();
    }
    // SAFETY: the host passes our live plugin and a valid string.
    let (instance, id) = unsafe { (instance::<P>(plugin), CStr::from_ptr(id)) };
    extensions::find::<P>(instance, id)
}

unsafe extern "C" fn process<P: Plugin>(
    plugin: *const clap_plugin,
    process: *const clap_process,
) -> clap_process_status {
    if process.is_null() {
        return CLAP_PROCESS_ERROR;
    }
    // SAFETY: the host passes our live plugin and a valid block.
    let (instance, process) = unsafe { (instance::<P>(plugin), &*process) };
    let is_double = |list: *const clap_audio_buffer, count: u32| {
        // SAFETY: a list with a count above 0 has a first port.
        count > 0
            && !list.is_null()
            && unsafe { (*list).data32.is_null() && !(*list).data64.is_null() }
    };
    if instance.has_double
        && (is_double(process.audio_outputs, process.audio_outputs_count)
            || is_double(process.audio_inputs, process.audio_inputs_count))
    {
        process_as::<P, f64>(instance, process, |port| port.data64.cast())
    } else {
        process_as::<P, f32>(instance, process, |port| port.data32.cast())
    }
}

fn process_as<P: Plugin, S: HostSample>(
    instance: &Instance<P>,
    process: &clap_process,
    channels: impl Fn(&clap_audio_buffer) -> *const *mut S,
) -> clap_process_status {
    // SAFETY: CLAP calls `process` on one audio thread at a time, and never while inactive.
    let renderer = unsafe { &mut *instance.renderer.get() };
    let frames = process.frames_count as usize;
    let bus = |list: *const clap_audio_buffer, count: u32, index: u32| {
        if index >= count || list.is_null() {
            return None;
        }
        // SAFETY: the host lists `count` ports, each valid for `frames` samples in this call.
        unsafe {
            let port = &*list.add(index as usize);
            PortChannels::new(channels(port), port.channel_count as usize, frames)
        }
    };
    let input_bus = |index| bus(process.audio_inputs, process.audio_inputs_count, index);
    let layout = instance.layout();
    let has_input = layout.input.channels() > 0;
    let input = if has_input { input_bus(0) } else { None };
    let sidechain = if layout.sidechain.channels() > 0 {
        input_bus(u32::from(has_input))
    } else {
        None
    };
    let mut output = match bus(process.audio_outputs, process.audio_outputs_count, 0) {
        Some(output) => output,
        None if layout.output.channels() == 0 => PortChannels::empty(frames),
        None => return CLAP_PROCESS_ERROR,
    };
    output.load(input.as_ref());
    events::send_edits(process.out_events, &instance.params);
    let takes_midi2 = instance.takes_midi2.get();
    renderer.render(
        &instance.descriptor.name,
        &instance.params,
        frames,
        Ports { output, sidechain },
        events::transport(process.transport),
        Some(instance),
        (0..events::count(process.in_events))
            .filter_map(|index| events::read(process.in_events, index, &instance.params)),
        |outgoing| events::send_all(process.out_events, outgoing, takes_midi2),
    );
    instance.follow_restart();
    CLAP_PROCESS_CONTINUE
}
