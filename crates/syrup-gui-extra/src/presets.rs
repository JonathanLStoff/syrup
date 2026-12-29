use std::cell::{Cell, RefCell};
use std::rc::Rc;

use syrup_audio_processors_headless::{EditorHost, PresetError, PresetInfo, PresetManager, Slot};
use syrup_core::json::{Value, json};

use crate::bridge::WebEvents;

const EVENT: &str = "syrup:presets";
/// How many updates pass between checks for changes to the sound.
const CHECK_INTERVAL: u32 = 15;

pub(crate) type SharedPresets = Rc<RefCell<PresetManager>>;

/// Connects a page to a [`PresetManager`].
pub(crate) struct Presets {
    manager: SharedPresets,
    events: WebEvents,
    updates: Cell<u32>,
    was_changed: Cell<bool>,
}

fn info(value: &Value) -> Option<PresetInfo> {
    let text = |key: &str| value[key].as_str().unwrap_or_default().to_owned();
    let tags = value["tags"].as_array().into_iter().flatten();
    Some(PresetInfo {
        name: value["name"].as_str()?.to_owned(),
        author: text("author"),
        category: text("category"),
        tags: tags
            .filter_map(|tag| tag.as_str().map(str::to_owned))
            .collect(),
    })
}

impl Presets {
    pub(crate) fn new(manager: SharedPresets, events: WebEvents) -> Self {
        Self {
            manager,
            events,
            updates: Cell::new(0),
            was_changed: Cell::new(false),
        }
    }

    /// Sends everything to a page that has just loaded.
    pub(crate) fn start(&self, host: &dyn EditorHost) {
        let result = self
            .manager
            .borrow_mut()
            .refresh()
            .map_err(PresetError::from);
        self.send(host, true, result.err());
    }

    /// Tells the page when the sound starts or stops matching its preset.
    pub(crate) fn update(&self, host: &dyn EditorHost) {
        let updates = self.updates.get() + 1;
        self.updates.set(updates % CHECK_INTERVAL);
        if updates == CHECK_INTERVAL {
            let is_changed = self.manager.borrow().is_changed(host.params());
            if is_changed != self.was_changed.get() {
                self.send(host, false, None);
            }
        }
    }

    fn send(&self, host: &dyn EditorHost, with_list: bool, error: Option<PresetError>) {
        let manager = self.manager.borrow();
        let is_changed = manager.is_changed(host.params());
        self.was_changed.set(is_changed);
        let mut state = json!({
            "current": manager.current().map(|entry| &entry.id),
            "changed": is_changed,
            "slot": if manager.slot() == Slot::A { "A" } else { "B" },
            "canUndo": manager.can_undo(),
            "canRedo": manager.can_redo(),
            "error": error.map(|error| error.to_string()),
        });
        if with_list {
            let list = manager.entries().iter().map(|entry| {
                json!({
                    "id": entry.id,
                    "name": entry.info.name,
                    "author": entry.info.author,
                    "category": entry.info.category,
                    "tags": entry.info.tags,
                    "factory": entry.is_factory,
                    "favorite": manager.is_favorite(&entry.id),
                })
            });
            state["list"] = list.collect();
        }
        self.events.emit(EVENT, state);
    }

    /// Runs a command from the page: a name followed by what it needs.
    pub(crate) fn command(&self, message: &Value, host: &dyn EditorHost) -> Option<()> {
        let name = message.get(1)?.as_str()?;
        let id = || message.get(2)?.as_str();
        let mut manager = self.manager.borrow_mut();
        let result = match name {
            "load" => manager.load(id()?, host),
            "step" => {
                let steps = isize::try_from(message.get(2)?.as_i64()?).ok()?;
                let id = manager.neighbor(steps)?.id.clone();
                manager.load(&id, host)
            }
            "save" => {
                let replace = message.get(3)?.as_bool()?;
                let saved = manager.save(info(message.get(2)?)?, host.params(), replace);
                saved.map(drop)
            }
            "delete" => manager.delete(id()?),
            "favorite" => manager
                .set_favorite(id()?, message.get(3)?.as_bool()?)
                .map_err(PresetError::from),
            "undo" => {
                manager.undo(host);
                Ok(())
            }
            "redo" => {
                manager.redo(host);
                Ok(())
            }
            "switch" => {
                manager.switch_slot(host);
                Ok(())
            }
            "copy" => {
                manager.copy_to_other_slot(host.params());
                Ok(())
            }
            _ => return None,
        };
        drop(manager);
        let changes_list = matches!(name, "save" | "delete" | "favorite");
        self.send(host, changes_list, result.err());
        Some(())
    }
}
