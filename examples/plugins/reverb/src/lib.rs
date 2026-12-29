//! A reverb with two engines: a network of delays, and convolution with a recorded room.

mod controls;
mod engine;
mod impulses;
mod network;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use syrup::audio_basics::ChannelSet;
use syrup::core::json::{Value, json};
use syrup::gui_extra::{WebEditor, WebEvents};
use syrup::processors::{
    AaxCategory, AaxIds, AaxLayoutIds, AuIds, BusLayout, Editor, ParamSpec, ParamStore, Params,
    Plugin, PluginDescriptor, PluginError, PresetManager,
};

pub use controls::{Controls, Mode, Room};
pub use engine::ReverbProcessor;
use impulses::Impulses;

mod ui {
    include!(concat!(env!("OUT_DIR"), "/ui.rs"));
}

mod presets {
    include!(concat!(env!("OUT_DIR"), "/presets.rs"));
}

const ID: &str = "com.syrup.example.reverb";
const NAME: &str = "SYRUP Reverb";
const VENDOR: &str = "SYRUP";

/// The factory presets and those of the user. They hold the impulse response too.
fn all_presets(
    impulses: &Arc<Impulses>,
    loaded: impl Fn(Result<(), PluginError>) + 'static,
) -> Option<PresetManager> {
    let presets = PresetManager::new(VENDOR, NAME, ID).ok()?;
    let (from, to) = (Arc::clone(impulses), Arc::clone(impulses));
    Some(presets.factory(presets::FILES).data(
        move || from.to_json(),
        move |data| loaded(to.load_json(data)),
    ))
}

pub struct Reverb {
    impulses: Arc<Impulses>,
    params: ParamStore,
}

/// Tells the page about a new file, or why it could not be loaded.
fn answer(result: Result<(), PluginError>, events: &WebEvents) {
    if result.is_ok() {
        events.state_changed();
    }
    let problem = result.err().map(|error| error.to_string());
    events.emit("loaded", json!({ "problem": problem }));
}

/// Lets the user choose a file on this computer.
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
fn choose(impulses: &Arc<Impulses>, events: &WebEvents) {
    let (impulses, chosen) = (Arc::clone(impulses), events.clone());
    let extensions = ["wav", "flac", "aif", "aiff", "ogg", "mp3"];
    let shown = syrup::events::dialogs::FileChooser::new("Load an impulse response")
        .filter("Audio", &extensions)
        .open_file(move |file| {
            if let Some(file) = file {
                answer(impulses.open(&file), &chosen);
            }
        });
    if let Err(error) = shown {
        answer(Err(error.into()), events);
    }
}

/// Phones choose files in the page, because their apps cannot use paths.
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn choose(_impulses: &Arc<Impulses>, events: &WebEvents) {
    events.emit("choose", Value::Null);
}

fn receive(
    impulses: &Arc<Impulses>,
    controls: &Controls,
    name: &str,
    data: &Value,
    events: &WebEvents,
) {
    match name {
        "choose" => choose(impulses, events),
        "file" => answer(impulses.receive(data), events),
        "describe" => events.emit("room", impulses.describe(controls.room.get())),
        _ => {}
    }
}

impl Plugin for Reverb {
    type Processor = ReverbProcessor;

    const AU: Option<AuIds> = Some(AuIds::new(b"Syrp", b"SyRV"));
    const AAX: Option<AaxIds> = Some(
        AaxIds::new(b"Syrp", b"SyRV", b"SyR1")
            .other_layouts(&[AaxLayoutIds::new(b"SyR2")])
            .category(AaxCategory::Reverb),
    );

    fn descriptor() -> PluginDescriptor {
        PluginDescriptor {
            description: env!("CARGO_PKG_DESCRIPTION").to_owned(),
            other_layouts: vec![BusLayout::effect(ChannelSet::Mono)],
            ..PluginDescriptor::effect(ID, NAME, VENDOR)
        }
        .version(env!("CARGO_PKG_VERSION"))
    }

    fn params() -> Vec<ParamSpec> {
        Controls::specs()
    }

    fn new(params: &ParamStore) -> Self {
        Self {
            impulses: Arc::default(),
            params: params.clone(),
        }
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        ReverbProcessor::new(Controls::attach(params), Arc::clone(&self.impulses))
    }

    fn editor(&mut self) -> Option<Box<dyn Editor>> {
        let impulses = Arc::clone(&self.impulses);
        let controls = Controls::attach(&self.params);
        let editor = WebEditor::new(VENDOR, NAME, ui::FILES)
            .size(900, 480)
            .resizable((860, 420), (1500, 1000))
            .phone((300, 240))
            .on_message(move |name, data, events| {
                receive(&impulses, &controls, name, data, events);
            });
        let events = editor.events();
        let editor = match all_presets(&self.impulses, move |result| answer(result, &events)) {
            Some(presets) => editor.presets(Rc::new(RefCell::new(presets))),
            None => editor,
        };
        Some(Box::new(editor))
    }

    fn presets(&self) -> Option<PresetManager> {
        all_presets(&self.impulses, |result| {
            if let Err(error) = result {
                eprintln!("{NAME} could not load the impulse response of a preset: {error}");
            }
        })
    }

    fn save_extra(&self) -> Vec<u8> {
        self.impulses.to_bytes()
    }

    fn load_extra(&mut self, data: &[u8]) -> Result<(), PluginError> {
        self.impulses.load_bytes(data)
    }
}

syrup::export_plugin!(Reverb);
