use std::ffi::c_void;

use syrup_audio_processors_headless::{
    AaxCategory, AaxIds, Analysis, BusLayout, ParamEdit, ParamSpec, ParamStore, Plugin,
    PluginDescriptor, PluginKind,
};

use super::instance::Instance;
use super::offline::{Clip, ClipSetup};
use super::pages::{Pages, pages};
use super::stems::stem_format;
use crate::render::contain;

pub use crate::WriteText as Write;
pub(super) type SendMidi =
    unsafe extern "C" fn(node: *mut c_void, frame: u32, bytes: *const u8, length: u32) -> bool;

#[repr(C)]
struct Info {
    manufacturer: u32,
    product: u32,
    native: u32,
    audiosuite: u32,
    category: u32,
    version: u32,
    inputs: u32,
    outputs: u32,
    input_format: u32,
    output_format: u32,
    offline: u32,
    has_sidechain: bool,
    has_midi_input: bool,
    has_midi_output: bool,
    has_bypass: bool,
    has_gain_reduction: bool,
}

#[repr(C)]
struct Param {
    minimum: f64,
    maximum: f64,
    initial: f64,
    steps: u32,
    is_automatable: bool,
    is_bypass: bool,
}

#[repr(C)]
pub(super) struct TransportState {
    pub(super) tempo: f64,
    pub(super) beats: f64,
    pub(super) bar_start: f64,
    pub(super) loop_start: f64,
    pub(super) loop_end: f64,
    pub(super) samples: i64,
    pub(super) meter_top: i32,
    pub(super) meter_bottom: i32,
    pub(super) has_samples: bool,
    pub(super) is_playing: i8,
    pub(super) is_recording: i8,
}

#[repr(C)]
pub(super) struct Midi {
    pub(super) frame: u32,
    pub(super) length: u32,
    pub(super) bytes: [u8; 4],
    pub(super) is_immediate: u8,
}

#[repr(C)]
pub(super) struct Block {
    pub(super) inputs: *const *mut f32,
    pub(super) outputs: *const *mut f32,
    pub(super) sidechain: *mut f32,
    pub(super) midi: *const Midi,
    pub(super) midi_output: *mut c_void,
    pub(super) send_midi: Option<SendMidi>,
    pub(super) state: i64,
    pub(super) midi_count: u32,
    pub(super) frames: u32,
    pub(super) transport: TransportState,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct HostWindow {
    pub(super) params: *mut c_void,
    pub(super) window: *mut c_void,
    pub(super) edit: unsafe extern "C" fn(*mut c_void, u32, u32, f64),
    pub(super) resize: unsafe extern "C" fn(*mut c_void, u32, u32) -> bool,
}

pub(super) struct EditKind;

impl EditKind {
    /// Data besides the parameters changed.
    pub(super) const STATE: u32 = 3;

    /// The parameter, what happened to it, and its new value from 0 to 1.
    pub(super) fn of(edit: ParamEdit, params: &ParamStore) -> (usize, u32, f64) {
        match edit {
            ParamEdit::Begin { index } => (index, 0, 0.0),
            ParamEdit::Change { index, value } => {
                (index, 1, params.spec(index).to_normalized(value))
            }
            ParamEdit::End { index } => (index, 2, 0.0),
        }
    }
}

/// One plugin type offered by a binary, as the C++ bridge reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Registration {
    layout_count: extern "C" fn() -> u32,
    info: unsafe extern "C" fn(u32, *mut Info) -> bool,
    text: unsafe extern "C" fn(u32, u32, *mut c_void, Write),
    create: extern "C" fn(u32) -> *mut c_void,
    destroy: unsafe extern "C" fn(*mut c_void),
    prepare: unsafe extern "C" fn(*mut c_void, f64, *mut u32) -> bool,
    needs_restart: unsafe extern "C" fn(*mut c_void) -> bool,
    reset: unsafe extern "C" fn(*mut c_void),
    render: unsafe extern "C" fn(*mut c_void, *const Block) -> f32,
    param_count: unsafe extern "C" fn(*mut c_void) -> u32,
    param: unsafe extern "C" fn(*mut c_void, u32, *mut Param),
    param_id: unsafe extern "C" fn(*mut c_void, u32, *mut c_void, Write),
    param_name: unsafe extern "C" fn(*mut c_void, u32, u32, *mut c_void, Write),
    to_normalized: unsafe extern "C" fn(*mut c_void, u32, f64) -> f64,
    from_normalized: unsafe extern "C" fn(*mut c_void, u32, f64) -> f64,
    to_text: unsafe extern "C" fn(*mut c_void, u32, f64, u32, *mut c_void, Write),
    from_text: unsafe extern "C" fn(*mut c_void, u32, *const u8, usize, *mut f64) -> bool,
    stage: unsafe extern "C" fn(*mut c_void, u32, f64),
    commit: unsafe extern "C" fn(*mut c_void, i64),
    current: unsafe extern "C" fn(*mut c_void, u32) -> f64,
    next_edit: unsafe extern "C" fn(*mut c_void, *mut u32, *mut u32, *mut f64) -> bool,
    save: unsafe extern "C" fn(*mut c_void) -> usize,
    saved: unsafe extern "C" fn(*mut c_void, *mut u8, usize) -> bool,
    load: unsafe extern "C" fn(*mut c_void, *const u8, usize) -> bool,
    matches: unsafe extern "C" fn(*mut c_void, *const u8, usize) -> bool,
    editor_create: unsafe extern "C" fn(*mut c_void) -> bool,
    editor_open: unsafe extern "C" fn(*mut c_void, *mut c_void, *const HostWindow) -> bool,
    editor_close: unsafe extern "C" fn(*mut c_void),
    editor_size: unsafe extern "C" fn(*mut c_void, *mut u32, *mut u32),
    editor_scale: unsafe extern "C" fn(*mut c_void, f64) -> bool,
    offline_open: unsafe extern "C" fn(*mut c_void) -> bool,
    offline_close: unsafe extern "C" fn(*mut c_void),
    offline_frames: unsafe extern "C" fn(*mut c_void, u64, f64) -> u64,
    offline_prepare: unsafe extern "C" fn(*mut c_void, *const ClipSetup, bool) -> bool,
    offline_analyze: unsafe extern "C" fn(*mut c_void, u64, *const Clip) -> bool,
    offline_analyzed: unsafe extern "C" fn(*mut c_void) -> bool,
    offline_render: unsafe extern "C" fn(*mut c_void, u64, *const Clip) -> bool,
    pub(super) ids: fn() -> AaxIds,
    pub(super) pages: fn() -> Option<Pages>,
}

const fn is_code(code: [u8; 4]) -> bool {
    let mut index = 0;
    while index < 4 {
        if !code[index].is_ascii_graphic() && code[index] != b' ' {
            return false;
        }
        index += 1;
    }
    true
}

const fn is_optional_code(code: Option<[u8; 4]>) -> bool {
    match code {
        Some(code) => is_code(code),
        None => true,
    }
}

const fn ids<P: Plugin>() -> AaxIds {
    let Some(ids) = P::AAX else {
        panic!("an AAX plugin needs its codes: set `const AAX` in its `impl Plugin`");
    };
    assert!(
        is_code(ids.manufacturer) && is_code(ids.product),
        "AAX codes must be plain ASCII characters"
    );
    assert!(
        ids.native.is_some() || ids.audiosuite.is_some(),
        "an AAX plugin needs a native or an AudioSuite code"
    );
    let count = 2 + 2 * ids.other_layouts.len();
    let mut index = 0;
    while index < count {
        let code = code_at(&ids, index);
        assert!(
            is_optional_code(code),
            "AAX codes must be plain ASCII characters"
        );
        let mut other = 0;
        while other < index {
            assert!(
                !is_same(code, code_at(&ids, other)),
                "every native and AudioSuite code of an AAX plugin must differ"
            );
            other += 1;
        }
        index += 1;
    }
    ids
}

/// The native and AudioSuite codes of each layout in turn.
const fn code_at(ids: &AaxIds, index: usize) -> Option<[u8; 4]> {
    let is_native = index % 2 == 0;
    match (index / 2, is_native) {
        (0, true) => ids.native,
        (0, false) => ids.audiosuite,
        (layout, true) => ids.other_layouts[layout - 1].native,
        (layout, false) => ids.other_layouts[layout - 1].audiosuite,
    }
}

const fn is_same(one: Option<[u8; 4]>, other: Option<[u8; 4]>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => u32::from_be_bytes(one) == u32::from_be_bytes(other),
        _ => false,
    }
}

impl Registration {
    /// Describes a plugin type. It does not compile for a plugin without [`Plugin::AAX`].
    pub const fn of<P: Plugin>() -> Self {
        const { ids::<P>() };
        Self {
            layout_count: layout_count::<P>,
            info: info::<P>,
            text: text::<P>,
            create: create::<P>,
            destroy: destroy::<P>,
            prepare: prepare::<P>,
            needs_restart: needs_restart::<P>,
            reset: reset::<P>,
            render: render::<P>,
            param_count: param_count::<P>,
            param: param::<P>,
            param_id: param_id::<P>,
            param_name: param_name::<P>,
            to_normalized: to_normalized::<P>,
            from_normalized: from_normalized::<P>,
            to_text: to_text::<P>,
            from_text: from_text::<P>,
            stage: stage::<P>,
            commit: commit::<P>,
            current: current::<P>,
            next_edit: next_edit::<P>,
            save: save::<P>,
            saved: saved::<P>,
            load: load::<P>,
            matches: matches::<P>,
            editor_create: editor_create::<P>,
            editor_open: editor_open::<P>,
            editor_close: editor_close::<P>,
            editor_size: editor_size::<P>,
            editor_scale: editor_scale::<P>,
            offline_open: offline_open::<P>,
            offline_close: offline_close::<P>,
            offline_frames: offline_frames::<P>,
            offline_prepare: offline_prepare::<P>,
            offline_analyze: offline_analyze::<P>,
            offline_analyzed: offline_analyzed::<P>,
            offline_render: offline_render::<P>,
            ids: || const { ids::<P>() },
            pages: || pages::<P>(const { ids::<P>() }),
        }
    }
}

const fn category(category: AaxCategory, kind: PluginKind) -> u32 {
    match (category, kind) {
        (AaxCategory::Equalizer, _) => 0x1,
        (AaxCategory::Dynamics, _) => 0x2,
        (AaxCategory::PitchShift, _) => 0x4,
        (AaxCategory::Reverb, _) => 0x8,
        (AaxCategory::Delay, _) => 0x10,
        (AaxCategory::Modulation, _) => 0x20,
        (AaxCategory::Harmonic, _) => 0x40,
        (AaxCategory::NoiseReduction, _) => 0x80,
        (AaxCategory::Dither, _) => 0x100,
        (AaxCategory::SoundField, _) => 0x200,
        (AaxCategory::Automatic, PluginKind::Instrument) => 0x800,
        (AaxCategory::Automatic, PluginKind::NoteEffect) => 0x1_0000,
        (AaxCategory::Automatic, PluginKind::Analyzer) => 0,
        (AaxCategory::Automatic, PluginKind::Effect) | (AaxCategory::Effect, _) => 0x2000,
    }
}

/// Packs `1.2.3` so that later versions compare as larger numbers.
fn version(text: &str) -> u32 {
    let mut parts = text
        .split(['.', '-', '+'])
        .map(|part| part.parse::<u32>().unwrap_or(0));
    let mut next = |limit: u32| parts.next().unwrap_or(0).min(limit);
    (next(0xFF) << 24) | (next(0xFF) << 16) | next(0xFFFF)
}

fn cut(text: &str, limit: usize) -> &str {
    let mut end = limit.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].trim_end()
}

/// Shortens a name for small displays, dropping vowels inside words before cutting the end.
pub(super) fn shorten(name: &str, limit: usize) -> String {
    if name.len() <= limit {
        return name.to_owned();
    }
    let mut previous = ' ';
    let mut short = String::with_capacity(name.len());
    for letter in name.chars() {
        let is_start = !previous.is_alphanumeric();
        previous = letter;
        if letter == ' ' || (!is_start && "aeiouAEIOU".contains(letter)) {
            continue;
        }
        if is_start {
            short.extend(letter.to_uppercase());
        } else {
            short.push(letter);
        }
    }
    cut(&short, limit).to_owned()
}

/// Shows a value in little space: first without its unit, then with fewer decimals.
fn fit(spec: &ParamSpec, value: f64, limit: usize) -> String {
    let text = spec.to_text(value);
    if text.len() <= limit {
        return text;
    }
    let bare = text
        .strip_suffix(spec.unit.as_str())
        .map_or(text.as_str(), str::trim_end);
    if bare.len() <= limit || !bare.contains('.') || bare.find('.') > Some(limit) {
        return cut(bare, limit).to_owned();
    }
    cut(bare, limit).trim_end_matches('.').to_owned()
}

pub(super) fn param_text_id(params: &ParamStore, index: usize) -> String {
    const LONGEST: usize = 31;
    let id = &params.spec(index).id;
    if id.len() <= LONGEST && id.bytes().all(|byte| byte.is_ascii_graphic()) {
        id.clone()
    } else {
        format!("p{:08x}", params.host_id(index))
    }
}

/// # Safety
///
/// `plugin` must come from [`create`] for the same plugin type and not be destroyed.
unsafe fn instance<'a, P: Plugin>(plugin: *mut c_void) -> &'a Instance<P> {
    // SAFETY: the caller promises a live instance, which is only ever borrowed as shared.
    unsafe { &*plugin.cast::<Instance<P>>() }
}

/// # Safety
///
/// `target` must be what the bridge passed next to `write`.
unsafe fn send(text: &str, target: *mut c_void, write: Write) {
    // SAFETY: the text is valid for the call and the caller promises the rest.
    unsafe { write(target, text.as_ptr(), text.len()) };
}

/// # Safety
///
/// `data` must be null or valid for `length` bytes while the result exists.
unsafe fn bytes<'a>(data: *const u8, length: usize) -> &'a [u8] {
    if data.is_null() {
        return &[];
    }
    // SAFETY: the caller promises this many bytes.
    unsafe { std::slice::from_raw_parts(data, length) }
}

extern "C" fn layout_count<P: Plugin>() -> u32 {
    contain(0, || P::descriptor().layouts().count() as u32)
}

unsafe extern "C" fn info<P: Plugin>(index: u32, info: *mut Info) -> bool {
    contain(false, || {
        let descriptor = P::descriptor();
        let index = index as usize;
        let Some(layout) = descriptor.layouts().nth(index) else {
            return false;
        };
        let is_same =
            |other: BusLayout| (other.input, other.output) == (layout.input, layout.output);
        if descriptor.layouts().take(index).any(is_same) {
            eprintln!(
                "SYRUP: \"{}\" has two layouts that Pro Tools cannot tell apart",
                descriptor.name
            );
            return false;
        }
        let PluginDescriptor {
            name,
            version: release,
            kind,
            other_layouts,
            midi_input,
            midi_output,
            gain_reduction,
            offline,
            ..
        } = descriptor;
        let (Some(input_format), Some(output_format)) =
            (stem_format(layout.input), stem_format(layout.output))
        else {
            eprintln!("SYRUP: \"{name}\" has a channel layout that Pro Tools does not support");
            return false;
        };
        let ids = const { ids::<P>() };
        if ids.other_layouts.len() != other_layouts.len() {
            eprintln!(
                "SYRUP: \"{name}\" has {} other layouts but AAX codes for {}",
                other_layouts.len(),
                ids.other_layouts.len()
            );
            return false;
        }
        let code = |kind| code_at(&ids, index * 2 + kind).map_or(0, u32::from_be_bytes);
        let filled = Info {
            manufacturer: u32::from_be_bytes(ids.manufacturer),
            product: u32::from_be_bytes(ids.product),
            native: code(0),
            audiosuite: code(1),
            category: category(ids.category, kind),
            version: version(&release),
            inputs: layout.input.channels() as u32,
            outputs: layout.output.channels() as u32,
            input_format,
            output_format,
            offline: match offline {
                None => 0,
                Some(Analysis::None) => 1,
                Some(Analysis::Optional) => 2,
                Some(Analysis::Required) => 3,
            },
            has_sidechain: layout.sidechain.channels() > 0,
            has_midi_input: midi_input,
            has_midi_output: midi_output,
            has_bypass: P::params().iter().any(|param| param.bypass),
            has_gain_reduction: gain_reduction,
        };
        // SAFETY: the bridge passes space for one struct.
        unsafe { info.write(filled) };
        true
    })
}

unsafe extern "C" fn text<P: Plugin>(which: u32, limit: u32, target: *mut c_void, write: Write) {
    contain((), || {
        let descriptor = P::descriptor();
        let limit = limit as usize;
        let text = match which {
            0 => descriptor.id,
            1 => shorten(&descriptor.name, limit),
            _ => cut(&descriptor.vendor, limit).to_owned(),
        };
        // SAFETY: the bridge passed these together.
        unsafe { send(&text, target, write) };
    });
}

extern "C" fn create<P: Plugin>(layout: u32) -> *mut c_void {
    contain(std::ptr::null_mut(), || {
        match Instance::<P>::new(layout as usize) {
            Some(instance) => Box::into_raw(Box::new(instance)).cast(),
            None => std::ptr::null_mut(),
        }
    })
}

unsafe extern "C" fn destroy<P: Plugin>(plugin: *mut c_void) {
    contain((), || {
        // SAFETY: the bridge destroys what `create` returned, once.
        let instance = unsafe { Box::from_raw(plugin.cast::<Instance<P>>()) };
        instance.close_editor();
    });
}

unsafe extern "C" fn prepare<P: Plugin>(
    plugin: *mut c_void,
    sample_rate: f64,
    latency: *mut u32,
) -> bool {
    contain(false, || {
        // SAFETY: the bridge passes a live plugin.
        let prepared = unsafe { instance::<P>(plugin) }.prepare(sample_rate);
        if let Some(samples) = prepared {
            // SAFETY: the bridge passes space for one number.
            unsafe { latency.write(samples) };
        }
        prepared.is_some()
    })
}

unsafe extern "C" fn needs_restart<P: Plugin>(plugin: *mut c_void) -> bool {
    // SAFETY: the bridge passes a live plugin.
    unsafe { instance::<P>(plugin) }.shown.take_restart()
}

unsafe extern "C" fn reset<P: Plugin>(plugin: *mut c_void) {
    // SAFETY: the bridge passes a live plugin.
    unsafe { instance::<P>(plugin) }.reset();
}

unsafe extern "C" fn render<P: Plugin>(plugin: *mut c_void, block: *const Block) -> f32 {
    contain(0.0, || {
        // SAFETY: the bridge passes a live plugin and a block that is valid for this call.
        unsafe { instance::<P>(plugin).render(&*block) }
    })
}

unsafe extern "C" fn param_count<P: Plugin>(plugin: *mut c_void) -> u32 {
    // SAFETY: the bridge passes a live plugin.
    unsafe { instance::<P>(plugin) }.shown.len() as u32
}

unsafe extern "C" fn param<P: Plugin>(plugin: *mut c_void, index: u32, param: *mut Param) {
    contain((), || {
        // SAFETY: the bridge passes a live plugin.
        let spec = unsafe { instance::<P>(plugin) }.shown.spec(index as usize);
        let (minimum, maximum) = spec.range();
        let filled = Param {
            minimum,
            maximum,
            initial: spec.default,
            steps: if spec.is_stepped() {
                (maximum - minimum) as u32 + 1
            } else {
                0
            },
            is_automatable: spec.automatable,
            is_bypass: spec.bypass,
        };
        // SAFETY: the bridge passes space for one struct.
        unsafe { param.write(filled) };
    });
}

unsafe extern "C" fn param_id<P: Plugin>(
    plugin: *mut c_void,
    index: u32,
    target: *mut c_void,
    write: Write,
) {
    contain((), || {
        // SAFETY: the bridge passes a live plugin.
        let id = param_text_id(&unsafe { instance::<P>(plugin) }.shown, index as usize);
        // SAFETY: the bridge passed these together.
        unsafe { send(&id, target, write) };
    });
}

unsafe extern "C" fn param_name<P: Plugin>(
    plugin: *mut c_void,
    index: u32,
    limit: u32,
    target: *mut c_void,
    write: Write,
) {
    contain((), || {
        // SAFETY: the bridge passes a live plugin.
        let spec = unsafe { instance::<P>(plugin) }.shown.spec(index as usize);
        // SAFETY: the bridge passed these together.
        unsafe { send(&shorten(&spec.name, limit as usize), target, write) };
    });
}

unsafe extern "C" fn to_normalized<P: Plugin>(plugin: *mut c_void, index: u32, value: f64) -> f64 {
    contain(0.0, || {
        // SAFETY: the bridge passes a live plugin.
        let spec = unsafe { instance::<P>(plugin) }.shown.spec(index as usize);
        spec.to_normalized(value)
    })
}

unsafe extern "C" fn from_normalized<P: Plugin>(
    plugin: *mut c_void,
    index: u32,
    normalized: f64,
) -> f64 {
    contain(0.0, || {
        // SAFETY: the bridge passes a live plugin.
        let spec = unsafe { instance::<P>(plugin) }.shown.spec(index as usize);
        spec.from_normalized(normalized)
    })
}

unsafe extern "C" fn to_text<P: Plugin>(
    plugin: *mut c_void,
    index: u32,
    value: f64,
    limit: u32,
    target: *mut c_void,
    write: Write,
) {
    contain((), || {
        // SAFETY: the bridge passes a live plugin.
        let spec = unsafe { instance::<P>(plugin) }.shown.spec(index as usize);
        // SAFETY: the bridge passed these together.
        unsafe { send(&fit(spec, value, limit as usize), target, write) };
    });
}

unsafe extern "C" fn from_text<P: Plugin>(
    plugin: *mut c_void,
    index: u32,
    text: *const u8,
    length: usize,
    value: *mut f64,
) -> bool {
    contain(false, || {
        // SAFETY: the bridge passes a live plugin.
        let spec = unsafe { instance::<P>(plugin) }.shown.spec(index as usize);
        // SAFETY: the bridge passes a string of this length.
        let text = String::from_utf8_lossy(unsafe { bytes(text, length) });
        let parsed = spec.from_text(&text);
        if let Some(parsed) = parsed {
            // SAFETY: the bridge passes space for one number.
            unsafe { value.write(parsed) };
        }
        parsed.is_some()
    })
}

unsafe extern "C" fn stage<P: Plugin>(plugin: *mut c_void, index: u32, normalized: f64) {
    contain((), || {
        // SAFETY: the bridge passes a live plugin.
        let instance = unsafe { instance::<P>(plugin) };
        instance.stage(index as usize, normalized);
    });
}

unsafe extern "C" fn commit<P: Plugin>(plugin: *mut c_void, state: i64) {
    // SAFETY: the bridge passes a live plugin.
    contain((), || unsafe { instance::<P>(plugin) }.commit(state));
}

unsafe extern "C" fn current<P: Plugin>(plugin: *mut c_void, index: u32) -> f64 {
    contain(0.0, || {
        // SAFETY: the bridge passes a live plugin.
        let params = &unsafe { instance::<P>(plugin) }.shown;
        let index = index as usize;
        params.spec(index).to_normalized(params.get(index))
    })
}

unsafe extern "C" fn next_edit<P: Plugin>(
    plugin: *mut c_void,
    index: *mut u32,
    kind: *mut u32,
    normalized: *mut f64,
) -> bool {
    contain(false, || {
        // SAFETY: the bridge passes a live plugin.
        let params = &unsafe { instance::<P>(plugin) }.shown;
        let Some(edit) = params.next_edit() else {
            return false;
        };
        let (param, what, value) = EditKind::of(edit, params);
        // SAFETY: the bridge passes space for one number each.
        unsafe {
            index.write(param as u32);
            kind.write(what);
            normalized.write(value);
        }
        true
    })
}

unsafe extern "C" fn save<P: Plugin>(plugin: *mut c_void) -> usize {
    // SAFETY: the bridge passes a live plugin on the main thread.
    contain(0, || unsafe { instance::<P>(plugin).save() })
}

unsafe extern "C" fn saved<P: Plugin>(plugin: *mut c_void, target: *mut u8, length: usize) -> bool {
    contain(false, || {
        // SAFETY: the bridge passes a live plugin.
        let state = unsafe { instance::<P>(plugin) }.saved();
        if state.len() != length {
            return false;
        }
        // SAFETY: the host made room for `length` bytes.
        unsafe { std::ptr::copy_nonoverlapping(state.as_ptr(), target, length) };
        true
    })
}

unsafe extern "C" fn load<P: Plugin>(plugin: *mut c_void, data: *const u8, length: usize) -> bool {
    // SAFETY: the bridge passes a live plugin on the main thread and this many bytes.
    contain(false, || unsafe {
        instance::<P>(plugin).load(bytes(data, length))
    })
}

unsafe extern "C" fn matches<P: Plugin>(
    plugin: *mut c_void,
    data: *const u8,
    length: usize,
) -> bool {
    // SAFETY: the bridge passes a live plugin on the main thread and this many bytes.
    contain(false, || unsafe {
        instance::<P>(plugin).matches(bytes(data, length))
    })
}

unsafe extern "C" fn editor_create<P: Plugin>(plugin: *mut c_void) -> bool {
    // SAFETY: the bridge passes a live plugin on the main thread.
    contain(false, || unsafe { instance::<P>(plugin).create_editor() })
}

unsafe extern "C" fn editor_open<P: Plugin>(
    plugin: *mut c_void,
    parent: *mut c_void,
    host: *const HostWindow,
) -> bool {
    contain(false, || {
        // SAFETY: the bridge passes a live plugin and a valid struct.
        let (instance, host) = unsafe { (instance::<P>(plugin), *host) };
        instance.open_editor(parent, host)
    })
}

unsafe extern "C" fn editor_close<P: Plugin>(plugin: *mut c_void) {
    // SAFETY: the bridge passes a live plugin.
    contain((), || unsafe { instance::<P>(plugin) }.close_editor());
}

unsafe extern "C" fn editor_size<P: Plugin>(
    plugin: *mut c_void,
    width: *mut u32,
    height: *mut u32,
) {
    contain((), || {
        // SAFETY: the bridge passes a live plugin.
        if let Some(session) = unsafe { instance::<P>(plugin) }.session() {
            let size = session.size();
            // SAFETY: the bridge passes space for one number each.
            unsafe {
                width.write(size.0);
                height.write(size.1);
            }
        }
    });
}

unsafe extern "C" fn editor_scale<P: Plugin>(plugin: *mut c_void, scale: f64) -> bool {
    contain(false, || {
        // SAFETY: the bridge passes a live plugin.
        let session = unsafe { instance::<P>(plugin) }.session();
        session.is_some_and(|session| session.set_scale(scale))
    })
}

unsafe extern "C" fn offline_open<P: Plugin>(plugin: *mut c_void) -> bool {
    // SAFETY: the bridge passes a live plugin on the main thread.
    contain(false, || unsafe { instance::<P>(plugin).open_offline() })
}

unsafe extern "C" fn offline_close<P: Plugin>(plugin: *mut c_void) {
    // SAFETY: the bridge passes a live plugin.
    contain((), || unsafe { instance::<P>(plugin) }.offline.close());
}

unsafe extern "C" fn offline_frames<P: Plugin>(
    plugin: *mut c_void,
    frames: u64,
    sample_rate: f64,
) -> u64 {
    contain(frames, || {
        // SAFETY: the bridge passes a live plugin.
        let offline = &unsafe { instance::<P>(plugin) }.offline;
        offline.output_frames(frames, sample_rate)
    })
}

unsafe extern "C" fn offline_prepare<P: Plugin>(
    plugin: *mut c_void,
    setup: *const ClipSetup,
    is_analysis: bool,
) -> bool {
    contain(false, || {
        // SAFETY: the bridge passes a live plugin and a setup that is valid for this call.
        let (instance, setup) = unsafe { (instance::<P>(plugin), &*setup) };
        instance.offline.prepare(setup, is_analysis)
    })
}

unsafe extern "C" fn offline_analyze<P: Plugin>(
    plugin: *mut c_void,
    position: u64,
    clip: *const Clip,
) -> bool {
    // SAFETY: the bridge passes a live plugin and a clip that is valid for this call.
    contain(false, || unsafe {
        instance::<P>(plugin).offline.analyze(position, &*clip)
    })
}

unsafe extern "C" fn offline_analyzed<P: Plugin>(plugin: *mut c_void) -> bool {
    contain(false, || {
        // SAFETY: the bridge passes a live plugin.
        let offline = &unsafe { instance::<P>(plugin) }.offline;
        offline.analyzed()
    })
}

unsafe extern "C" fn offline_render<P: Plugin>(
    plugin: *mut c_void,
    position: u64,
    clip: *const Clip,
) -> bool {
    // SAFETY: the bridge passes a live plugin and a clip that is valid for this call.
    contain(false, || unsafe {
        instance::<P>(plugin).offline.render(position, &*clip)
    })
}
