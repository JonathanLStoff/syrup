use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use syrup_audio_basics::midi::Ump;
use syrup_rt::SharedQueue;

const NOTES: usize = 256;

use crate::typed::SmoothedParam;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ParamError {
    #[error("parameter id \"{0}\" is used twice")]
    DuplicateId(String),
    #[error("parameter ids \"{0}\" and \"{1}\" produce the same host id, so one must be renamed")]
    HostIdCollision(String, String),
    #[error("parameter \"{0}\" has an empty or invalid range")]
    InvalidRange(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ParamKind {
    /// `skew` below 1 gives the low end of the range more travel, as frequencies need.
    Float {
        min: f64,
        max: f64,
        skew: f64,
    },
    Int {
        min: i32,
        max: i32,
    },
    Bool,
    Choice(Vec<String>),
}

/// Whether hosts may move a parameter without changing its value. Only CLAP hosts can.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Modulation {
    #[default]
    None,
    /// For all notes at once. [`ParamHandle`] includes it.
    Whole,
    /// Also for single notes, which arrive in
    /// [`ProcessBlock::modulations`](crate::ProcessBlock::modulations).
    EachNote,
}

/// The definition of one parameter.
#[derive(Clone, Debug, PartialEq)]
pub struct ParamSpec {
    /// Identifies the parameter in saved sessions. It must never change after release.
    pub id: String,
    pub name: String,
    pub group: String,
    pub unit: String,
    pub kind: ParamKind,
    pub default: f64,
    pub decimals: usize,
    pub automatable: bool,
    pub bypass: bool,
    /// Saved with the session, but hosts do not list it.
    pub hidden: bool,
    pub modulation: Modulation,
    /// See [`ParamSpec::restarts`].
    pub restarts: bool,
}

impl ParamSpec {
    fn new(id: &str, name: &str, kind: ParamKind, default: f64) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            group: String::new(),
            unit: String::new(),
            kind,
            default,
            decimals: 2,
            automatable: true,
            bypass: false,
            hidden: false,
            modulation: Modulation::None,
            restarts: false,
        }
    }

    pub fn float(id: &str, name: &str, range: RangeInclusive<f64>, default: f64) -> Self {
        let kind = ParamKind::Float {
            min: *range.start(),
            max: *range.end(),
            skew: 1.0,
        };
        Self::new(id, name, kind, default)
    }

    pub fn int(id: &str, name: &str, range: RangeInclusive<i32>, default: i32) -> Self {
        let kind = ParamKind::Int {
            min: *range.start(),
            max: *range.end(),
        };
        Self::new(id, name, kind, f64::from(default))
    }

    pub fn bool(id: &str, name: &str, default: bool) -> Self {
        Self::new(id, name, ParamKind::Bool, f64::from(u8::from(default)))
    }

    pub fn choice(id: &str, name: &str, choices: &[&str], default: usize) -> Self {
        let choices = choices.iter().map(|&choice| choice.to_owned()).collect();
        Self::new(id, name, ParamKind::Choice(choices), default as f64)
    }

    /// An on/off parameter the host shows as its own bypass control.
    pub fn bypass(id: &str) -> Self {
        Self::bool(id, "Bypass", false).as_bypass()
    }

    /// Lets the host show an on/off parameter as its own bypass control.
    pub fn as_bypass(mut self) -> Self {
        self.bypass = true;
        self
    }

    pub fn unit(mut self, unit: &str) -> Self {
        self.unit = unit.to_owned();
        self
    }

    pub fn group(mut self, group: &str) -> Self {
        self.group = group.to_owned();
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    /// Bends a float range so `centre` sits at the middle of the control.
    /// Other kinds, and centres outside the range, are left unchanged.
    pub fn centred_on(mut self, centre: f64) -> Self {
        if let ParamKind::Float { min, max, skew } = &mut self.kind {
            if centre > *min && centre < *max {
                *skew = 0.5f64.ln() / ((centre - *min) / (*max - *min)).ln();
            }
        }
        self
    }

    pub fn not_automatable(mut self) -> Self {
        self.automatable = false;
        self
    }

    pub fn modulation(mut self, modulation: Modulation) -> Self {
        self.modulation = modulation;
        self
    }

    /// For settings that change the latency or need memory, such as oversampling. After a change,
    /// the host stops the audio for a moment and prepares the processor again.
    ///
    /// Read such a parameter in [`AudioProcessor::prepare`](crate::AudioProcessor::prepare) only.
    /// Hosts cannot automate it.
    pub fn restarts(mut self) -> Self {
        self.automatable = false;
        self.restarts = true;
        self
    }

    /// For settings that only the plugin's own interface shows, such as the selected tab.
    /// They are saved with the session.
    pub fn ui_only(mut self) -> Self {
        self.automatable = false;
        self.hidden = true;
        self
    }

    pub fn range(&self) -> (f64, f64) {
        match &self.kind {
            ParamKind::Float { min, max, .. } => (*min, *max),
            ParamKind::Int { min, max } => (f64::from(*min), f64::from(*max)),
            ParamKind::Bool => (0.0, 1.0),
            ParamKind::Choice(choices) => (0.0, choices.len().saturating_sub(1) as f64),
        }
    }

    pub fn is_stepped(&self) -> bool {
        !matches!(self.kind, ParamKind::Float { .. })
    }

    /// The nearest value this parameter can hold. NaN becomes the default.
    pub fn constrain(&self, value: f64) -> f64 {
        if value.is_nan() {
            return self.default;
        }
        let (min, max) = self.range();
        let value = if self.is_stepped() {
            value.round()
        } else {
            value
        };
        value.clamp(min, max)
    }

    pub fn to_normalized(&self, value: f64) -> f64 {
        let (min, max) = self.range();
        if max <= min {
            return 0.0;
        }
        let linear = (self.constrain(value) - min) / (max - min);
        match self.kind {
            ParamKind::Float { skew, .. } => linear.powf(skew),
            _ => linear,
        }
    }

    pub fn from_normalized(&self, normalized: f64) -> f64 {
        let (min, max) = self.range();
        let position = normalized.clamp(0.0, 1.0);
        let linear = match self.kind {
            ParamKind::Float { skew, .. } => position.powf(1.0 / skew),
            _ => position,
        };
        self.constrain(min + (max - min) * linear)
    }

    pub fn to_text(&self, value: f64) -> String {
        let value = self.constrain(value);
        let number = match &self.kind {
            ParamKind::Bool => return if value >= 0.5 { "On" } else { "Off" }.to_owned(),
            ParamKind::Choice(choices) => {
                return choices.get(value as usize).cloned().unwrap_or_default();
            }
            ParamKind::Int { .. } => format!("{value:.0}"),
            ParamKind::Float { .. } => {
                let text = format!("{value:.*}", self.decimals);
                match text.strip_prefix('-') {
                    Some(rest) if rest.bytes().all(|byte| matches!(byte, b'0' | b'.')) => {
                        rest.to_owned()
                    }
                    _ => text,
                }
            }
        };
        if self.unit.is_empty() {
            number
        } else {
            format!("{number} {}", self.unit)
        }
    }

    /// Reads text typed by a user, with or without the unit.
    pub fn from_text(&self, text: &str) -> Option<f64> {
        let text = text.trim();
        let number = || {
            let bare = text.strip_suffix(self.unit.as_str()).unwrap_or(text).trim();
            bare.parse::<f64>().ok().filter(|value| value.is_finite())
        };
        let value = match &self.kind {
            ParamKind::Bool => match text.to_ascii_lowercase().as_str() {
                "on" | "true" | "yes" => 1.0,
                "off" | "false" | "no" => 0.0,
                _ => number()?,
            },
            ParamKind::Choice(choices) => choices
                .iter()
                .position(|choice| choice.eq_ignore_ascii_case(text))
                .map(|index| index as f64)
                .or_else(number)?,
            ParamKind::Float { .. } | ParamKind::Int { .. } => number()?,
        };
        Some(self.constrain(value))
    }

    fn is_valid(&self) -> bool {
        let (min, max) = self.range();
        let has_range = match &self.kind {
            ParamKind::Choice(choices) => !choices.is_empty(),
            ParamKind::Float { skew, .. } => skew.is_finite() && *skew > 0.0 && min < max,
            _ => min < max,
        };
        has_range && min.is_finite() && max.is_finite() && (min..=max).contains(&self.default)
    }
}

/// Host ids from here up are free for controllers that a plugin format adds.
pub const RESERVED_HOST_IDS: u32 = 0x7FFF_0000;

/// The number hosts use for a parameter id. It is always below [`RESERVED_HOST_IDS`].
pub fn stable_param_id(id: &str) -> u32 {
    id.bytes().fold(0x811C_9DC5u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    }) % RESERVED_HOST_IDS
}

/// A change made in the plugin's own interface, on its way to the host.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamEdit {
    Begin { index: usize },
    Change { index: usize, value: f64 },
    End { index: usize },
}

struct Param {
    spec: ParamSpec,
    host_id: u32,
    value: AtomicU64,
    /// The change of the normalized value in each frame of the current block.
    slope: AtomicU64,
    /// What the host adds to the value.
    offset: AtomicU64,
    /// The value when the processor was last prepared.
    prepared: AtomicU64,
}

struct Shared {
    params: Vec<Param>,
    is_prepared: AtomicBool,
    edits: SharedQueue<ParamEdit>,
    notes: SharedQueue<Ump>,
    kept: Mutex<BTreeMap<String, String>>,
}

/// Every parameter of a plugin instance, readable from any thread without locking.
#[derive(Clone)]
pub struct ParamStore(Arc<Shared>);

impl std::fmt::Debug for ParamStore {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let values = self.0.params.iter().enumerate();
        formatter
            .debug_map()
            .entries(values.map(|(index, param)| (&param.spec.id, self.get(index))))
            .finish()
    }
}

impl ParamStore {
    const LEAST_EDIT_CAPACITY: usize = 1024;

    pub fn new(specs: Vec<ParamSpec>) -> Result<Self, ParamError> {
        let mut params: Vec<Param> = Vec::with_capacity(specs.len());
        for spec in specs {
            if !spec.is_valid() {
                return Err(ParamError::InvalidRange(spec.id));
            }
            let host_id = stable_param_id(&spec.id);
            if let Some(other) = params.iter().find(|param| param.host_id == host_id) {
                return Err(if other.spec.id == spec.id {
                    ParamError::DuplicateId(spec.id)
                } else {
                    ParamError::HostIdCollision(other.spec.id.clone(), spec.id)
                });
            }
            params.push(Param {
                host_id,
                value: AtomicU64::new(spec.default.to_bits()),
                slope: AtomicU64::new(0),
                offset: AtomicU64::new(0),
                prepared: AtomicU64::new(0),
                spec,
            });
        }
        let capacity = Self::LEAST_EDIT_CAPACITY.max(params.len() * 4);
        Ok(Self(Arc::new(Shared {
            params,
            is_prepared: AtomicBool::new(false),
            edits: SharedQueue::new(capacity),
            notes: SharedQueue::new(NOTES),
            kept: Mutex::default(),
        })))
    }

    pub fn len(&self) -> usize {
        self.0.params.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.params.is_empty()
    }

    pub fn spec(&self, index: usize) -> &ParamSpec {
        &self.0.params[index].spec
    }

    pub fn host_id(&self, index: usize) -> u32 {
        self.0.params[index].host_id
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.0.params.iter().position(|param| param.spec.id == id)
    }

    pub fn index_of_host_id(&self, host_id: u32) -> Option<usize> {
        self.0
            .params
            .iter()
            .position(|param| param.host_id == host_id)
    }

    pub fn get(&self, index: usize) -> f64 {
        f64::from_bits(self.0.params[index].value.load(Ordering::Relaxed))
    }

    /// Starts a block in which the value moves by `slope` normalized units in each frame.
    /// Code that runs processors calls this for automation. Stepped parameters never move.
    pub fn set_moving(&self, index: usize, normalized: f64, slope: f64) {
        let spec = self.spec(index);
        self.set(index, spec.from_normalized(normalized));
        if !spec.is_stepped() && slope.is_finite() {
            self.0.params[index]
                .slope
                .store(slope.to_bits(), Ordering::Relaxed);
        }
    }

    /// Adds an offset to what processors read, in the units of the parameter. The value itself, which
    /// the interface shows and sessions save, stays the same.
    pub fn set_offset(&self, index: usize, offset: f64) {
        let offset = if offset.is_finite() { offset } else { 0.0 };
        self.0.params[index]
            .offset
            .store(offset.to_bits(), Ordering::Relaxed);
    }

    pub fn offset(&self, index: usize) -> f64 {
        f64::from_bits(self.0.params[index].offset.load(Ordering::Relaxed))
    }

    fn slope(&self, index: usize) -> f64 {
        f64::from_bits(self.0.params[index].slope.load(Ordering::Relaxed))
    }

    /// Sets a value on behalf of the host or a loaded state.
    pub fn set(&self, index: usize, value: f64) {
        let param = &self.0.params[index];
        param.slope.store(0, Ordering::Relaxed);
        param
            .value
            .store(param.spec.constrain(value).to_bits(), Ordering::Relaxed);
    }

    /// Notes that the processor was prepared with the current values, or released.
    /// Code that runs processors calls this.
    pub fn set_prepared(&self, is_prepared: bool) {
        self.keep_prepared();
        self.0.is_prepared.store(is_prepared, Ordering::Release);
    }

    fn keep_prepared(&self) -> bool {
        let mut has_changed = false;
        for param in self.0.params.iter().filter(|param| param.spec.restarts) {
            let value = param.value.load(Ordering::Relaxed);
            has_changed |= param.prepared.swap(value, Ordering::Relaxed) != value;
        }
        has_changed
    }

    /// Whether a parameter with [`ParamSpec::restarts`] has changed, so that the processor must be
    /// prepared again. It says so once for each change. Code that runs processors calls this.
    pub fn take_restart(&self) -> bool {
        self.0.is_prepared.load(Ordering::Acquire) && self.keep_prepared()
    }

    /// A handle for reading one parameter while processing.
    ///
    /// # Panics
    ///
    /// Panics if no parameter has this id, which is a mistake in the plugin's code.
    pub fn handle(&self, id: &str) -> ParamHandle {
        let index = self
            .index_of(id)
            .unwrap_or_else(|| panic!("no parameter has the id \"{id}\""));
        ParamHandle {
            store: self.clone(),
            index,
        }
    }

    fn values(&self, index: usize) -> impl Iterator<Item = f64> + '_ {
        let (value, slope, spec) = (self.get(index), self.slope(index), self.spec(index));
        let offset = self.offset(index);
        let start = if slope == 0.0 {
            0.0
        } else {
            spec.to_normalized(value)
        };
        (0_u64..).map(move |frame| {
            let value = if slope == 0.0 {
                value
            } else {
                spec.from_normalized(start + slope * frame as f64)
            };
            if offset == 0.0 {
                value
            } else {
                spec.constrain(value + offset)
            }
        })
    }

    /// Applies a change from the plugin's interface and tells the host about it.
    /// Returns `false` if the host has stopped reading and the edit was not queued.
    pub fn edit(&self, edit: ParamEdit) -> bool {
        if let ParamEdit::Change { index, value } = edit {
            self.set(index, value);
        }
        self.0.edits.push(edit).is_ok()
    }

    /// The next interface change the host has not seen.
    pub fn next_edit(&self) -> Option<ParamEdit> {
        self.0.edits.pop()
    }

    /// Plays a note from the interface. The processor receives it at the start of the next block.
    /// Returns `false` if too many are waiting.
    pub fn play_note(&self, packet: Ump) -> bool {
        self.0.notes.push(packet).is_ok()
    }

    /// The next note from the interface that the processor has not received.
    pub fn next_note(&self) -> Option<Ump> {
        self.0.notes.pop()
    }

    /// Keeps something the interface needs when it opens again, such as the chosen tab.
    /// It is not part of the saved state. Not for the audio thread, because it waits for a lock.
    pub fn keep(&self, name: &str, text: String) {
        let mut kept = self.0.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.insert(name.to_owned(), text);
    }

    /// Everything from [`ParamStore::keep`]. Not for the audio thread.
    pub fn kept(&self) -> BTreeMap<String, String> {
        let kept = self.0.kept.lock();
        kept.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// Reads one parameter as processors need it: with modulation from the host.
#[derive(Clone, Debug)]
pub struct ParamHandle {
    store: ParamStore,
    index: usize,
}

impl ParamHandle {
    /// The value for one note, with the offset from
    /// [`ProcessBlock::modulations`](crate::ProcessBlock::modulations) added.
    pub fn get_with(&self, note_offset: f64) -> f64 {
        let offset = self.store.offset(self.index) + note_offset;
        self.spec().constrain(self.store.get(self.index) + offset)
    }

    /// The value at the start of the current block.
    #[inline]
    pub fn get(&self) -> f64 {
        let value = self.store.get(self.index);
        let offset = self.store.offset(self.index);
        if offset == 0.0 {
            value
        } else {
            self.spec().constrain(value + offset)
        }
    }

    /// Whether automation moves the value inside the current block.
    #[inline]
    pub fn is_moving(&self) -> bool {
        self.store.slope(self.index) != 0.0
    }

    /// Every value of the current block, frame by frame, without an end.
    pub fn values(&self) -> impl Iterator<Item = f64> + '_ {
        self.store.values(self.index)
    }

    /// Follows this parameter without steps that can be heard.
    pub fn smoothed(&self, milliseconds: f64) -> SmoothedParam {
        SmoothedParam::new(self.clone(), milliseconds)
    }

    #[inline]
    pub fn is_on(&self) -> bool {
        self.get() >= 0.5
    }

    /// The selected entry of a choice parameter.
    #[inline]
    pub fn choice(&self) -> usize {
        self.get() as usize
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn spec(&self) -> &ParamSpec {
        self.store.spec(self.index)
    }
}
