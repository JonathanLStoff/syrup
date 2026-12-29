use std::cell::{Cell, RefCell};
use std::rc::Rc;

use syrup_audio_basics::midi::Ump;
use syrup_audio_processors_headless::{EditorHost, ParamEdit, ParamKind, ParamSpec, ParamStore};
use syrup_core::json::{Limits, Value, json, parse, to_text};

use crate::presets::{Presets, SharedPresets};

const LIMITS: Limits = Limits {
    bytes: 4 << 20,
    depth: 64,
};
const MAX_WAITING_EVENTS: usize = 1024;

#[derive(Clone, Debug)]
enum Waiting {
    Event(String, Value),
    Script(String),
    StateChanged,
}

/// Sends events and scripts to the page.
///
/// Use it on the interface thread. They wait until the page has loaded, and the oldest are
/// dropped when more than 1024 wait.
#[derive(Clone, Debug, Default)]
pub struct WebEvents(Rc<RefCell<Vec<Waiting>>>);

impl WebEvents {
    /// Sends data to every `syrup.on(name, callback)` in the page.
    pub fn emit(&self, name: &str, data: Value) {
        self.push(Waiting::Event(name.to_owned(), data));
    }

    /// Runs JavaScript in the page.
    pub fn run(&self, script: &str) {
        self.push(Waiting::Script(script.to_owned()));
    }

    /// Tells the host that [`Plugin::save_extra`](syrup_audio_processors_headless::Plugin::save_extra)
    /// returns something new, so that it asks to save the project. Parameters do this by themselves.
    pub fn state_changed(&self) {
        self.push(Waiting::StateChanged);
    }

    fn push(&self, item: Waiting) {
        let mut waiting = self.0.borrow_mut();
        if waiting.len() == MAX_WAITING_EVENTS {
            waiting.remove(0);
        }
        waiting.push(item);
    }
}

pub(crate) type Receive = Rc<dyn Fn(&str, &Value, &WebEvents)>;

/// The Rust side of `window.syrup` while one page is open.
pub(crate) struct Bridge {
    presets: Option<Presets>,
    focus_host: Cell<bool>,
    host: Rc<dyn EditorHost>,
    events: WebEvents,
    receive: Option<Receive>,
    sent: RefCell<Vec<Option<u64>>>,
    held: RefCell<Vec<bool>>,
    /// The channel and key of every note that the page plays.
    notes: RefCell<Vec<(u8, u8)>>,
    is_loaded: Cell<bool>,
}

/// Makes JSON safe inside a script, where these two characters end a line.
fn script_text(value: &Value) -> String {
    to_text(value)
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

fn describe(spec: &ParamSpec) -> Value {
    let (min, max) = spec.range();
    let (kind, choices) = match &spec.kind {
        ParamKind::Float { .. } => ("float", Vec::new()),
        ParamKind::Int { .. } => ("int", Vec::new()),
        ParamKind::Bool => ("bool", Vec::new()),
        ParamKind::Choice(choices) => ("choice", choices.clone()),
    };
    let steps = if spec.is_stepped() { max - min } else { 0.0 };
    json!({
        "id": spec.id,
        "name": spec.name,
        "group": spec.group,
        "unit": spec.unit,
        "kind": kind,
        "choices": choices,
        "min": min,
        "max": max,
        "steps": steps,
        "bypass": spec.bypass,
        "defaultValue": spec.to_normalized(spec.default),
    })
}

fn current(params: &ParamStore, index: usize) -> Value {
    let value = params.get(index);
    let spec = params.spec(index);
    json!([index, spec.to_normalized(value), spec.to_text(value)])
}

impl Bridge {
    pub(crate) fn new(
        host: Rc<dyn EditorHost>,
        events: WebEvents,
        receive: Option<Receive>,
        presets: Option<SharedPresets>,
    ) -> Self {
        let count = host.params().len();
        Self {
            presets: presets.map(|presets| Presets::new(presets, events.clone())),
            focus_host: Cell::new(false),
            host,
            events,
            receive,
            sent: RefCell::new(vec![None; count]),
            held: RefCell::new(vec![false; count]),
            notes: RefCell::default(),
            is_loaded: Cell::new(false),
        }
    }

    /// The script that defines `window.syrup` before the page's own scripts run. `post` is the
    /// JavaScript function that sends a text to [`Bridge::message`].
    pub(crate) fn script(
        &self,
        plugin: &str,
        telemetry: &str,
        sources: &[String],
        post: &str,
    ) -> String {
        let params = self.host.params();
        let all = 0..params.len();
        let kept = params.kept().into_iter().filter_map(|(name, text)| {
            let value = parse(text.as_bytes(), LIMITS).ok()?;
            Some(json!([name, value]))
        });
        let start = json!({
            "kept": kept.collect::<Vec<_>>(),
            "plugin": plugin,
            "telemetry": telemetry,
            "sources": sources,
            "hasPresets": self.presets.is_some(),
            "params": all.clone().map(|index| describe(params.spec(index))).collect::<Vec<_>>(),
            "values": all.map(|index| current(params, index)).collect::<Vec<_>>(),
        });
        include_str!("../assets/bridge.js")
            .replace("__SYRUP_POST__", post)
            .replace("__SYRUP_START__", &script_text(&start))
    }

    /// The scripts that bring the page up to date, in order.
    pub(crate) fn update(&self) -> Vec<String> {
        if !self.is_loaded.get() {
            return Vec::new();
        }
        if let Some(presets) = &self.presets {
            presets.update(&*self.host);
        }
        let params = self.host.params();
        let mut sent = self.sent.borrow_mut();
        let mut values = Vec::new();
        for (index, sent) in sent.iter_mut().enumerate() {
            let bits = params.get(index).to_bits();
            if sent.replace(bits) != Some(bits) {
                values.push(current(params, index));
            }
        }
        let receive = |values: Vec<Value>, events: Vec<Value>| {
            let update = json!([values, events]);
            format!("window.syrup.receive({})", script_text(&update))
        };
        let mut scripts = Vec::new();
        if !values.is_empty() {
            scripts.push(receive(values, Vec::new()));
        }
        scripts.extend(
            self.events
                .0
                .take()
                .into_iter()
                .filter_map(|item| match item {
                    Waiting::Event(name, data) => {
                        Some(receive(Vec::new(), vec![json!([name, data])]))
                    }
                    Waiting::Script(script) => Some(script),
                    Waiting::StateChanged => {
                        self.host.state_changed();
                        None
                    }
                }),
        );
        scripts
    }

    /// Whether the page has asked since the last call to give the keyboard back to the host.
    pub(crate) fn takes_focus_away(&self) -> bool {
        self.focus_host.take()
    }

    /// Handles a message from the page. One that makes no sense is ignored.
    pub(crate) fn message(&self, text: &str) -> Option<()> {
        let message = parse(text.as_bytes(), LIMITS).ok()?;
        let index = || {
            let index = usize::try_from(message.get(1)?.as_u64()?).ok()?;
            (index < self.host.params().len()).then_some(index)
        };
        match message.get(0)?.as_str()? {
            "load" => {
                self.release();
                self.sent.borrow_mut().fill(None);
                self.is_loaded.set(true);
                if let Some(presets) = &self.presets {
                    presets.start(&*self.host);
                }
            }
            "begin" => self.begin(index()?),
            "set" => {
                let index = index()?;
                let normalized = message.get(2)?.as_f64()?;
                let value = self.host.params().spec(index).from_normalized(normalized);
                self.change(index, value);
            }
            "text" => {
                let index = index()?;
                let value = self
                    .host
                    .params()
                    .spec(index)
                    .from_text(message.get(2)?.as_str()?);
                match value {
                    Some(value) => self.change(index, value),
                    None => self.sent.borrow_mut()[index] = None,
                }
            }
            "end" => self.end(index()?),
            "preset" => {
                self.release();
                self.presets.as_ref()?.command(&message, &*self.host)?;
            }
            "note" => {
                let number = |at, most| {
                    let number = u8::try_from(message.get(at)?.as_u64()?).ok()?;
                    (number <= most).then_some(number)
                };
                let velocity = message.get(3)?.as_f64()?.clamp(0.0, 1.0);
                self.note(number(1, 15)?, number(2, 127)?, velocity);
            }
            "focus" => self.focus_host.set(self.host.wants_keyboard()),
            "keep" => {
                let name = message.get(1)?.as_str()?;
                self.params().keep(name, to_text(message.get(2)?));
            }
            "size" => {
                let length = |at| u32::try_from(message.get(at)?.as_u64()?).ok();
                self.host.request_size(length(1)?, length(2)?);
            }
            "menu" => {
                let index = match message.get(1)? {
                    Value::Null => None,
                    _ => Some(index()?),
                };
                let length = |at| u32::try_from(message.get(at)?.as_u64()?).ok();
                self.release();
                self.host.show_menu(index, length(2)?, length(3)?);
            }
            "send" => {
                let name = message.get(1)?.as_str()?;
                if let Some(receive) = &self.receive {
                    receive(name, message.get(2)?, &self.events);
                }
            }
            _ => {}
        }
        Some(())
    }

    pub(crate) fn params(&self) -> &ParamStore {
        self.host.params()
    }

    #[cfg(windows)]
    pub(crate) fn wants_keyboard(&self) -> bool {
        self.host.wants_keyboard()
    }

    #[cfg(windows)]
    pub(crate) fn is_held(&self, index: usize) -> bool {
        self.held.borrow()[index]
    }

    pub(crate) fn begin(&self, index: usize) {
        if !std::mem::replace(&mut self.held.borrow_mut()[index], true) {
            self.host.edit(ParamEdit::Begin { index });
        }
    }

    pub(crate) fn end(&self, index: usize) {
        if std::mem::replace(&mut self.held.borrow_mut()[index], false) {
            self.host.edit(ParamEdit::End { index });
        }
    }

    pub(crate) fn change(&self, index: usize, value: f64) {
        let was_held = self.held.borrow()[index];
        self.begin(index);
        self.host.edit(ParamEdit::Change { index, value });
        if !was_held {
            self.end(index);
        }
    }

    /// Starts a note, or ends it if `velocity` is 0.
    fn note(&self, channel: u8, key: u8, velocity: f64) {
        let mut notes = self.notes.borrow_mut();
        let was_held = notes.contains(&(channel, key));
        notes.retain(|note| *note != (channel, key));
        let velocity = (velocity * f64::from(u16::MAX)).round() as u16;
        let packet = if velocity > 0 {
            notes.push((channel, key));
            Ump::note_on(0, channel, key, velocity)
        } else if was_held {
            Ump::note_off(0, channel, key, 0)
        } else {
            return;
        };
        self.host.params().play_note(packet);
    }

    /// Holds updates back until a new page has loaded.
    pub(crate) fn unload(&self) {
        self.release();
        self.is_loaded.set(false);
    }

    /// Ends gestures and notes the page left open, so that nothing stays held.
    pub(crate) fn release(&self) {
        let count = self.held.borrow().len();
        for index in 0..count {
            self.end(index);
        }
        let notes = self.notes.borrow().clone();
        for (channel, key) in notes {
            self.note(channel, key, 0.0);
        }
    }
}
