use std::cell::{Cell, RefCell, UnsafeCell};
use std::ffi::c_void;
use std::ptr;
use std::rc::{Rc, Weak};
use std::slice;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

use objc2_core_foundation::{CFRetained, CFString};
use syrup_audio_processors_headless::{
    AudioProcessor, BusLayout, ParamStore, Plugin, PluginDescriptor, ProcessSetup, Tail,
};

use super::abi::*;
use super::events::Queue;
use super::extension::on_owner;
use super::properties::{LATENCY, Names};
use super::render::{Audio, Block, MAX_NOTIFIED, Notified, Source};
use super::workgroup::Context;
use crate::editor::Session;
use crate::render::{Renderer, contain};

const USUAL_RATE: f64 = 44_100.0;
const USUAL_FRAMES: u32 = 1156;
/// The host expects audio even from plugins that only send notes.
const SILENT_CHANNELS: u32 = 2;

thread_local! {
    static THREAD: u8 = const { 0 };
}

fn thread() -> usize {
    THREAD.with(|thread| ptr::from_ref(thread) as usize)
}

/// The buses in the order of [`Instance::formats`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Bus {
    Input,
    Sidechain,
    Output,
}

#[derive(Clone, Copy)]
pub(super) struct Observer {
    property: u32,
    listener: Listener,
    user: *mut c_void,
}

/// The host sees a pointer to this as a pointer to its first field.
#[repr(C)]
pub(super) struct Instance<P: Plugin> {
    interface: Interface,
    pub(super) unit: Rc<Cell<AudioUnit>>,
    pub(super) description: ComponentDescription,
    pub(super) descriptor: PluginDescriptor,
    pub(super) params: ParamStore,
    pub(super) names: Names,
    main: UnsafeCell<P>,
    formats: [Cell<StreamFormat>; 3],
    pub(super) max_frames: Cell<u32>,
    pub(super) is_initialized: AtomicBool,
    pub(super) is_offline: Cell<u32>,
    pub(super) latency: AtomicU32,
    pub(super) tail: Cell<Tail>,
    pub(super) last_error: AtomicI32,
    pub(super) preset: RefCell<CFRetained<CFString>>,
    pub(super) sessions: RefCell<Vec<Weak<Session>>>,
    observers: Mutex<Vec<Observer>>,
    notified: Mutex<Vec<Notified>>,
    queue: Mutex<Queue>,
    pub(super) context: Context,
    audio: Mutex<Audio<P::Processor>>,
    /// The thread that renders now, or 0.
    rendering: AtomicUsize,
    /// The audio thread changed a parameter that restarts the processor.
    wants_restart: AtomicBool,
}

pub(super) fn create<P: Plugin>(description: ComponentDescription) -> *mut c_void {
    contain(ptr::null_mut(), || {
        let params = match ParamStore::new(P::params()) {
            Ok(params) => params,
            Err(error) => {
                eprintln!("SYRUP cannot create the plugin: {error}");
                return ptr::null_mut();
            }
        };
        let descriptor = P::descriptor();
        let is_too_wide = |layout: BusLayout| {
            [layout.input, layout.output, layout.sidechain]
                .iter()
                .any(|bus| bus.channels() > MAX_CHANNELS)
        };
        if descriptor.layouts().any(is_too_wide) {
            eprintln!(
                "SYRUP cannot create the plugin: Audio Units have up to {MAX_CHANNELS} channels"
            );
            return ptr::null_mut();
        }
        let mut plugin = P::new(&params);
        let renderer = Renderer::new(plugin.processor(&params), &descriptor, &params);
        let layout = descriptor.layout;
        let format = |channels: usize| Cell::new(StreamFormat::new(USUAL_RATE, channels as u32));
        let output = match layout.output.channels() {
            0 => SILENT_CHANNELS as usize,
            channels => channels,
        };
        let instance = Instance::<P> {
            interface: Interface {
                open: open::<P>,
                close: close::<P>,
                lookup: lookup::<P>,
                reserved: ptr::null_mut(),
            },
            unit: Rc::new(Cell::new(ptr::null_mut())),
            description,
            names: Names::new(&params),
            params,
            main: UnsafeCell::new(plugin),
            formats: [
                format(layout.input.channels()),
                format(layout.sidechain.channels()),
                format(output),
            ],
            max_frames: Cell::new(USUAL_FRAMES),
            is_initialized: AtomicBool::new(false),
            is_offline: Cell::new(0),
            latency: AtomicU32::new(0),
            tail: Cell::new(Tail::None),
            last_error: AtomicI32::new(OK),
            preset: RefCell::new(CFString::from_str("Untitled")),
            sessions: RefCell::default(),
            observers: Mutex::default(),
            notified: Mutex::default(),
            queue: Mutex::new(Queue::new()),
            context: Context::default(),
            audio: Mutex::new(Audio::new(renderer, layout)),
            rendering: AtomicUsize::new(0),
            wants_restart: AtomicBool::new(false),
            descriptor,
        };
        Box::into_raw(Box::new(instance)).cast()
    })
}

/// # Safety
///
/// `this` must come from [`create`] with the same `P` and not have been closed.
pub(super) unsafe fn instance<'a, P: Plugin>(this: *mut c_void) -> &'a Instance<P> {
    // SAFETY: `create` made the instance, and only `close` frees it.
    unsafe { &*this.cast::<Instance<P>>() }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<P: Plugin> Instance<P> {
    /// Runs `work` with the plugin, on the main thread. Do not call this inside of `work`.
    pub(super) fn with_main<R>(&self, work: impl FnOnce(&mut P) -> R) -> R {
        // SAFETY: hosts of version 2 ask for state and views on the main thread, `on_owner` moves
        // everything else there, and `work` is the only user.
        on_owner(|| work(unsafe { &mut *self.main.get() }))
    }

    fn has_input(&self) -> bool {
        self.descriptor.layout.input.channels() > 0
    }

    fn has_sidechain(&self) -> bool {
        self.descriptor.layout.sidechain.channels() > 0
    }

    pub(super) fn input_count(&self) -> u32 {
        u32::from(self.has_input()) + u32::from(self.has_sidechain())
    }

    pub(super) fn bus(&self, scope: u32, element: u32) -> Result<Bus, Status> {
        match (scope, element) {
            (INPUT, 0) if self.has_input() => Ok(Bus::Input),
            (INPUT, _) if self.has_sidechain() && element + 1 == self.input_count() => {
                Ok(Bus::Sidechain)
            }
            (OUTPUT, 0) => Ok(Bus::Output),
            (INPUT | OUTPUT, _) => Err(INVALID_ELEMENT),
            _ => Err(INVALID_SCOPE),
        }
    }

    pub(super) fn format(&self, bus: Bus) -> StreamFormat {
        self.formats[bus as usize].get()
    }

    /// The channels that a bus has in a layout.
    fn channels(bus: Bus, layout: BusLayout) -> u32 {
        let set = match bus {
            Bus::Input => layout.input,
            Bus::Sidechain => layout.sidechain,
            Bus::Output => layout.output,
        };
        match (bus, set.channels()) {
            (Bus::Output, 0) => SILENT_CHANNELS,
            (_, channels) => channels as u32,
        }
    }

    pub(super) fn set_format(&self, bus: Bus, format: StreamFormat) -> Result<(), Status> {
        let old = self.format(bus);
        let mut layouts = self.descriptor.layouts();
        let expected = StreamFormat::new(format.sample_rate, format.channels);
        let is_supported = format.sample_rate > 0.0
            && StreamFormat {
                reserved: 0,
                ..format
            } == expected
            && layouts.any(|layout| Self::channels(bus, layout) == format.channels);
        drop(layouts);
        if !is_supported {
            return Err(FORMAT_NOT_SUPPORTED);
        }
        if expected == old {
            return Ok(());
        }
        if self.is_initialized.load(Ordering::Acquire) {
            return Err(INITIALIZED);
        }
        self.formats[bus as usize].set(expected);
        Ok(())
    }

    /// The layout that the formats of the buses ask for.
    fn layout(&self) -> Option<BusLayout> {
        let is_same = |bus, layout| Self::channels(bus, layout) == self.format(bus).channels;
        let fits =
            |layout: &BusLayout| is_same(Bus::Input, *layout) && is_same(Bus::Output, *layout);
        let mut exact = self.descriptor.layouts().filter(fits);
        exact
            .find(|layout| is_same(Bus::Sidechain, *layout))
            .or_else(|| self.descriptor.layouts().find(fits))
    }

    pub(super) fn is_rendering_here(&self) -> bool {
        self.rendering.load(Ordering::Relaxed) == thread()
    }

    /// Waits until the audio thread is done with its block. It fails inside of a callback from that
    /// block.
    pub(super) fn audio(&self) -> Result<MutexGuard<'_, Audio<P::Processor>>, Status> {
        if self.is_rendering_here() {
            return Err(WRONG_CONTEXT);
        }
        Ok(locked(&self.audio))
    }

    fn prepare(&self, audio: &mut Audio<P::Processor>) -> Result<(), Status> {
        let layout = self.layout().ok_or(FORMAT_NOT_SUPPORTED)?;
        let sample_rate = self.format(Bus::Output).sample_rate;
        let has_other_rate = |bus| self.format(bus).sample_rate != sample_rate;
        if (self.has_input() && has_other_rate(Bus::Input))
            || (!matches!(audio.inputs[1].source, Source::Nothing)
                && has_other_rate(Bus::Sidechain))
        {
            return Err(FAILED_INITIALIZATION);
        }
        let frames = self.max_frames.get() as usize;
        let count = |bus| self.format(bus).channels as usize;
        audio.allocate(
            [count(Bus::Input), count(Bus::Sidechain)],
            count(Bus::Output),
            frames,
        );
        audio.layout = layout;
        audio.sample_rate = sample_rate;
        let setup = ProcessSetup {
            sample_rate,
            max_frames: frames,
            layout,
        };
        let renderer = &mut audio.renderer;
        let result = contain(Err("it panicked".into()), || {
            renderer.prepare(&setup, false)
        });
        if let Err(error) = result {
            eprintln!("SYRUP plugin could not start: {error}");
            return Err(FAILED_INITIALIZATION);
        }
        self.tail.set(renderer.processor().tail());
        let latency = renderer.processor().latency();
        self.latency.store(latency, Ordering::Relaxed);
        Ok(())
    }

    fn initialize(&self) -> Result<(), Status> {
        if self.is_initialized.load(Ordering::Acquire) {
            return Ok(());
        }
        self.restart()
    }

    /// Prepares the processor again with the current settings.
    fn restart(&self) -> Result<(), Status> {
        let latency = self.latency.load(Ordering::Relaxed);
        let mut audio = self.audio()?;
        let result = self.prepare(&mut audio);
        self.is_initialized.store(result.is_ok(), Ordering::Release);
        drop(audio);
        result?;
        if self.latency.load(Ordering::Relaxed) != latency {
            self.changed(LATENCY, GLOBAL, 0);
        }
        Ok(())
    }

    /// Prepares the processor again if a parameter with a restart has changed.
    pub(super) fn follow_restart(&self) {
        if self.is_rendering_here() {
            self.wants_restart.store(true, Ordering::Relaxed);
        } else if self.is_initialized.load(Ordering::Acquire) && self.params.take_restart() {
            let _ = self.restart();
        }
    }

    pub(super) fn set_max_frames(&self, frames: u32) -> Result<(), Status> {
        if frames == 0 {
            return Err(INVALID_VALUE);
        }
        if self.max_frames.replace(frames) != frames && self.is_initialized.load(Ordering::Acquire)
        {
            self.restart()?;
        }
        Ok(())
    }

    fn uninitialize(&self) -> Result<(), Status> {
        let mut audio = self.audio()?;
        if self.is_initialized.swap(false, Ordering::AcqRel) {
            audio.renderer.release();
            audio.queue.clear();
            locked(&self.queue).clear();
        }
        Ok(())
    }

    /// Tells the host that a property has a new value.
    pub(super) fn changed(&self, property: u32, scope: u32, element: u32) {
        let observers = locked(&self.observers).clone();
        for observer in observers.iter().filter(|other| other.property == property) {
            // SAFETY: the host gave this function with its argument for this property.
            unsafe {
                (observer.listener)(observer.user, self.unit.get(), property, scope, element);
            }
        }
    }

    fn param(&self, id: u32, scope: u32, element: u32) -> Result<usize, Status> {
        if scope != GLOBAL {
            return Err(INVALID_SCOPE);
        }
        if element != 0 {
            return Err(INVALID_ELEMENT);
        }
        self.params.index_of_host_id(id).ok_or(INVALID_PARAMETER)
    }

    fn set_param(&self, index: usize, value: f32, frame: u32) -> Result<(), Status> {
        if !value.is_finite() {
            return Err(INVALID_VALUE);
        }
        let value = f64::from(value);
        let is_later = frame > 0 && self.is_initialized.load(Ordering::Acquire);
        if !is_later || !locked(&self.queue).param(frame, index, value) {
            self.params.set(index, value);
        }
        if self.params.spec(index).restarts {
            self.follow_restart();
        }
        Ok(())
    }

    fn render(&self, mut block: Block, bus: u32) -> Status {
        let mut flags = 0;
        if block.flags.is_null() {
            block.flags = &raw mut flags;
        }
        if !self.is_initialized.load(Ordering::Acquire) {
            return UNINITIALIZED;
        }
        if bus != 0 {
            return INVALID_ELEMENT;
        }
        if block.data.is_null() || self.is_rendering_here() {
            return BAD_PARAMETER;
        }
        if block.frames > self.max_frames.get() {
            return TOO_MANY_FRAMES;
        }
        let mut audio = match self.audio.try_lock() {
            Ok(audio) => audio,
            Err(TryLockError::Poisoned(audio)) => audio.into_inner(),
            Err(TryLockError::WouldBlock) => {
                // SAFETY: the host passed this block.
                unsafe { block.silence() };
                return OK;
            }
        };
        if let Ok(mut queue) = self.queue.try_lock() {
            std::mem::swap(&mut *queue, &mut audio.queue);
        }
        if let Ok(notified) = self.notified.try_lock() {
            audio.notified.clear();
            audio.notified.extend_from_slice(&notified);
        }
        self.context.copy_to(audio.workgroup());
        self.rendering.store(thread(), Ordering::Relaxed);
        let status = contain(FAILED_INITIALIZATION, || {
            // SAFETY: the host passed this block, which is not longer than the allocated memory.
            unsafe { audio.render(&self.descriptor.name, &self.params, block) }
        });
        self.rendering.store(0, Ordering::Relaxed);
        if self.wants_restart.swap(false, Ordering::Relaxed) && self.params.take_restart() {
            let result = self.prepare(&mut audio);
            self.is_initialized.store(result.is_ok(), Ordering::Release);
        }
        status
    }

    fn take_midi(&self, add: impl FnOnce(&mut Queue) -> bool) -> Status {
        if !self.is_initialized.load(Ordering::Acquire) {
            return UNINITIALIZED;
        }
        if add(&mut locked(&self.queue)) {
            OK
        } else {
            BAD_PARAMETER
        }
    }
}

pub(super) fn status(result: Result<(), Status>) -> Status {
    result.err().unwrap_or(OK)
}

unsafe extern "C" fn open<P: Plugin>(this: *mut c_void, unit: AudioUnit) -> Status {
    // SAFETY: the host passes our live plugin.
    unsafe { instance::<P>(this) }.unit.set(unit);
    OK
}

unsafe extern "C" fn close<P: Plugin>(this: *mut c_void) -> Status {
    // SAFETY: the host calls this once, last, for our plugin.
    let instance = unsafe { Box::from_raw(this.cast::<Instance<P>>()) };
    contain((), move || {
        on_owner(move || {
            instance.unit.set(ptr::null_mut());
            for session in instance.sessions.take() {
                if let Some(session) = session.upgrade() {
                    session.close();
                }
            }
            let _ = instance.uninitialize();
            drop(instance);
        });
    });
    OK
}

unsafe extern "C" fn initialize<P: Plugin>(this: *mut c_void) -> Status {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    contain(FAILED_INITIALIZATION, || status(instance.initialize()))
}

unsafe extern "C" fn uninitialize<P: Plugin>(this: *mut c_void) -> Status {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    contain(FAILED_INITIALIZATION, || status(instance.uninitialize()))
}

unsafe extern "C" fn reset<P: Plugin>(this: *mut c_void, _scope: u32, _element: u32) -> Status {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    let mut audio = match instance.audio() {
        Ok(audio) => audio,
        Err(status) => return status,
    };
    if instance.is_initialized.load(Ordering::Acquire) {
        audio.queue.clear();
        locked(&instance.queue).clear();
        audio.renderer.reset();
    }
    OK
}

unsafe extern "C" fn add_listener<P: Plugin>(
    this: *mut c_void,
    property: u32,
    listener: Option<Listener>,
    user: *mut c_void,
) -> Status {
    let Some(listener) = listener else {
        return BAD_PARAMETER;
    };
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    locked(&instance.observers).push(Observer {
        property,
        listener,
        user,
    });
    OK
}

fn remove_listeners<P: Plugin>(
    this: *mut c_void,
    property: u32,
    listener: Option<Listener>,
    user: Option<*mut c_void>,
) -> Status {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    locked(&instance.observers).retain(|observer| {
        observer.property != property
            || Some(observer.listener as usize) != listener.map(|listener| listener as usize)
            || user.is_some_and(|user| user != observer.user)
    });
    OK
}

unsafe extern "C" fn remove_listener<P: Plugin>(
    this: *mut c_void,
    property: u32,
    listener: Option<Listener>,
) -> Status {
    remove_listeners::<P>(this, property, listener, None)
}

unsafe extern "C" fn remove_listener_of_user<P: Plugin>(
    this: *mut c_void,
    property: u32,
    listener: Option<Listener>,
    user: *mut c_void,
) -> Status {
    remove_listeners::<P>(this, property, listener, Some(user))
}

unsafe extern "C" fn add_notified<P: Plugin>(
    this: *mut c_void,
    callback: Option<RenderCallback>,
    user: *mut c_void,
) -> Status {
    let Some(callback) = callback else {
        return BAD_PARAMETER;
    };
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    let mut notified = locked(&instance.notified);
    if notified.len() == MAX_NOTIFIED {
        return BAD_PARAMETER;
    }
    notified.push((callback, user));
    OK
}

unsafe extern "C" fn remove_notified<P: Plugin>(
    this: *mut c_void,
    callback: Option<RenderCallback>,
    user: *mut c_void,
) -> Status {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    let callback = callback.map(|callback| callback as usize);
    locked(&instance.notified)
        .retain(|(other, argument)| Some(*other as usize) != callback || *argument != user);
    if !instance.is_rendering_here() {
        drop(locked(&instance.audio));
    }
    OK
}

unsafe extern "C" fn get_param<P: Plugin>(
    this: *mut c_void,
    id: u32,
    scope: u32,
    element: u32,
    value: *mut f32,
) -> Status {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    let index = match instance.param(id, scope, element) {
        Ok(index) => index,
        Err(status) => return status,
    };
    // SAFETY: the host passes null or a place for the value.
    match unsafe { value.as_mut() } {
        Some(value) => *value = instance.params.get(index) as f32,
        None => return BAD_PARAMETER,
    }
    OK
}

unsafe extern "C" fn set_param<P: Plugin>(
    this: *mut c_void,
    id: u32,
    scope: u32,
    element: u32,
    value: f32,
    frame: u32,
) -> Status {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    let index = instance.param(id, scope, element);
    contain(BAD_PARAMETER, || {
        status(index.and_then(|index| instance.set_param(index, value, frame)))
    })
}

unsafe extern "C" fn schedule<P: Plugin>(
    this: *mut c_void,
    events: *const ParameterEvent,
    count: u32,
) -> Status {
    if events.is_null() {
        return if count == 0 { OK } else { BAD_PARAMETER };
    }
    // SAFETY: the host passes our live plugin and as many events as it says.
    let (instance, events) = unsafe {
        (
            instance::<P>(this),
            slice::from_raw_parts(events, count as usize),
        )
    };
    for event in events {
        let index = match instance.param(event.id, event.scope, event.element) {
            Ok(index) => index,
            Err(status) => return status,
        };
        if !locked(&instance.queue).scheduled(event, index) {
            return BAD_PARAMETER;
        }
        if instance.params.spec(index).restarts {
            instance.wants_restart.store(true, Ordering::Relaxed);
        }
    }
    OK
}

unsafe extern "C" fn render<P: Plugin>(
    this: *mut c_void,
    flags: *mut u32,
    time: *const c_void,
    bus: u32,
    frames: u32,
    data: *mut BufferList,
) -> Status {
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    let block = Block {
        flags,
        time,
        frames,
        data,
    };
    let status = instance.render(block, bus);
    if status != OK {
        instance.last_error.store(status, Ordering::Relaxed);
    }
    status
}

unsafe extern "C" fn midi<P: Plugin>(
    this: *mut c_void,
    state: u32,
    first: u32,
    second: u32,
    frame: u32,
) -> Status {
    const FRAME: u32 = 0xFF_FFFF;
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    let bytes = [state, first, second].map(|byte| byte as u8);
    instance.take_midi(|queue| queue.midi(frame & FRAME, bytes))
}

unsafe extern "C" fn sysex<P: Plugin>(this: *mut c_void, data: *const u8, length: u32) -> Status {
    if data.is_null() {
        return BAD_PARAMETER;
    }
    // SAFETY: the host passes our live plugin and as many bytes as it says.
    let (instance, bytes) = unsafe {
        (
            instance::<P>(this),
            slice::from_raw_parts(data, length as usize),
        )
    };
    instance.take_midi(|queue| queue.sysex(bytes))
}

unsafe extern "C" fn event_list<P: Plugin>(
    this: *mut c_void,
    frame: u32,
    list: *const c_void,
) -> Status {
    if list.is_null() {
        return BAD_PARAMETER;
    }
    // SAFETY: the host passes our live plugin.
    let instance = unsafe { instance::<P>(this) };
    // SAFETY: the host passes a valid list.
    instance.take_midi(|queue| unsafe { queue.event_list(frame, list.cast()) })
}

macro_rules! method {
    ($function:expr, $kind:ty) => {{
        let function: $kind = $function;
        // SAFETY: the host casts the function back to the type that its number stands for.
        Some(unsafe { std::mem::transmute::<$kind, Method>(function) })
    }};
}

type Simple = unsafe extern "C" fn(*mut c_void) -> Status;
type Reset = unsafe extern "C" fn(*mut c_void, u32, u32) -> Status;
type PropertyInfo = unsafe extern "C" fn(*mut c_void, u32, u32, u32, *mut u32, *mut u8) -> Status;
type GetProperty =
    unsafe extern "C" fn(*mut c_void, u32, u32, u32, *mut c_void, *mut u32) -> Status;
type SetProperty = unsafe extern "C" fn(*mut c_void, u32, u32, u32, *const c_void, u32) -> Status;
type AddListener = unsafe extern "C" fn(*mut c_void, u32, Option<Listener>, *mut c_void) -> Status;
type RemoveListener = unsafe extern "C" fn(*mut c_void, u32, Option<Listener>) -> Status;
type Notify = unsafe extern "C" fn(*mut c_void, Option<RenderCallback>, *mut c_void) -> Status;
type GetParam = unsafe extern "C" fn(*mut c_void, u32, u32, u32, *mut f32) -> Status;
type SetParam = unsafe extern "C" fn(*mut c_void, u32, u32, u32, f32, u32) -> Status;
type Schedule = unsafe extern "C" fn(*mut c_void, *const ParameterEvent, u32) -> Status;
type Render =
    unsafe extern "C" fn(*mut c_void, *mut u32, *const c_void, u32, u32, *mut BufferList) -> Status;
type Midi = unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32) -> Status;
type EventList = unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> Status;
type Sysex = unsafe extern "C" fn(*mut c_void, *const u8, u32) -> Status;

unsafe extern "C" fn lookup<P: Plugin>(selector: i16) -> Option<Method> {
    use super::properties;
    match selector {
        0x0001 => method!(initialize::<P>, Simple),
        0x0002 => method!(uninitialize::<P>, Simple),
        0x0003 => method!(properties::info::<P>, PropertyInfo),
        0x0004 => method!(properties::get::<P>, GetProperty),
        0x0005 => method!(properties::set::<P>, SetProperty),
        0x000A => method!(add_listener::<P>, AddListener),
        0x000B => method!(remove_listener::<P>, RemoveListener),
        0x0012 => method!(remove_listener_of_user::<P>, AddListener),
        0x000F => method!(add_notified::<P>, Notify),
        0x0010 => method!(remove_notified::<P>, Notify),
        0x0006 => method!(get_param::<P>, GetParam),
        0x0007 => method!(set_param::<P>, SetParam),
        0x0011 => method!(schedule::<P>, Schedule),
        0x000E => method!(render::<P>, Render),
        0x0009 => method!(reset::<P>, Reset),
        0x0101 if P::descriptor().midi_input => method!(midi::<P>, Midi),
        0x0107 if P::descriptor().midi_input => method!(event_list::<P>, EventList),
        0x0102 if P::descriptor().midi_input => method!(sysex::<P>, Sysex),
        _ => None,
    }
}
