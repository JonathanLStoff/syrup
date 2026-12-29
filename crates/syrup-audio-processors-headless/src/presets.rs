use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::{fs, io};

use syrup_core::files::{Location, find_files, safe_file_name, write_atomic};
use syrup_core::json::{JsonError, Limits, Map, Value, json, parse, to_text};

use crate::{EditorHost, ParamEdit, ParamStore};

const FORMAT: &str = "syrup-preset";
const FORMAT_VERSION: u64 = 1;
/// The ending of preset files, without the dot.
pub const PRESET_EXTENSION: &str = "syruppreset";
const LARGEST_FILE: u64 = 16 << 20;
const MOST_UNDO_STEPS: usize = 64;

#[derive(Debug, thiserror::Error)]
pub enum PresetError {
    #[error(transparent)]
    File(#[from] io::Error),
    #[error("the preset cannot be read: {0}")]
    Json(#[from] JsonError),
    #[error("this is not a SYRUP preset")]
    NotPreset,
    #[error("this preset belongs to the plugin {0}")]
    OtherPlugin(String),
    #[error("a newer version wrote this preset")]
    Newer,
    #[error("there is no preset {0}")]
    Missing(String),
    #[error("a preset called {0} already exists")]
    Exists(String),
    #[error("a preset needs a name")]
    NoName,
    #[error("factory presets cannot be changed")]
    ReadOnly,
}

/// What people see and search for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresetInfo {
    pub name: String,
    pub author: String,
    pub category: String,
    pub tags: Vec<String>,
}

impl PresetInfo {
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            ..Self::default()
        }
    }
}

/// The contents of a preset file.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub info: PresetInfo,
    /// Values by parameter id, in the units of each parameter.
    pub params: BTreeMap<String, f64>,
    /// The plugin's own data.
    pub data: Value,
}

/// A preset in the list.
#[derive(Clone, Debug)]
pub struct PresetEntry {
    /// Stays the same as long as the file keeps its place.
    pub id: String,
    pub info: PresetInfo,
    pub is_factory: bool,
    source: Source,
}

impl PresetEntry {
    /// Whether the preset is part of the plugin and not a file.
    pub fn is_embedded(&self) -> bool {
        matches!(self.source, Source::Embedded(_))
    }
}

#[derive(Clone, Debug)]
enum Source {
    Embedded(&'static [u8]),
    File(PathBuf),
}

/// Which presets to list. Empty fields match every preset.
#[derive(Clone, Debug, Default)]
pub struct PresetFilter {
    /// Words that the name, author, category or tags must contain.
    pub text: String,
    pub category: String,
    pub tags: Vec<String>,
    pub only_favorites: bool,
}

/// One side of the A/B comparison.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Slot {
    #[default]
    A,
    B,
}

#[derive(Clone, Debug)]
struct Snapshot {
    values: Vec<f64>,
    data: Value,
    current: Option<Current>,
}

#[derive(Clone, Debug)]
struct Current {
    id: String,
    values: Vec<f64>,
    data: Value,
}

type Migrate = Box<dyn Fn(u32, &mut Preset)>;
type SaveData = Box<dyn Fn() -> Value>;
type LoadData = Box<dyn Fn(&Value)>;

/// Finds, loads and saves the presets of a plugin. Use it on the interface thread.
///
/// Factory presets are read-only. Loading a preset leaves the bypass parameter alone and returns
/// parameters that the preset does not mention to their defaults.
pub struct PresetManager {
    plugin: String,
    user_folder: PathBuf,
    favorites_file: PathBuf,
    embedded: &'static [(&'static str, &'static [u8])],
    factory_folder: Option<PathBuf>,
    schema: u32,
    migrate: Option<Migrate>,
    save_data: Option<SaveData>,
    load_data: Option<LoadData>,
    entries: Vec<PresetEntry>,
    problems: Vec<(String, PresetError)>,
    favorites: BTreeSet<String>,
    current: Option<Current>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    slot: Slot,
    other_slot: Option<Snapshot>,
}

impl std::fmt::Debug for PresetManager {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PresetManager")
            .field("plugin", &self.plugin)
            .field("user_folder", &self.user_folder)
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

fn user_folder(vendor: &str, name: &str) -> io::Result<PathBuf> {
    if cfg!(target_os = "macos") {
        let home = Location::Home.path().ok_or(io::ErrorKind::NotFound)?;
        let presets = home.join("Library/Audio/Presets");
        return Ok(presets
            .join(safe_file_name(vendor))
            .join(safe_file_name(name)));
    }
    let location = if cfg!(windows) {
        Location::Documents
    } else {
        Location::LocalData
    };
    Ok(location.for_product(vendor, name)?.join("Presets"))
}

fn read_limited(path: &Path) -> Result<Vec<u8>, PresetError> {
    if fs::metadata(path)?.len() > LARGEST_FILE {
        return Err(PresetError::NotPreset);
    }
    Ok(fs::read(path)?)
}

fn text_of(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_owned()
}

fn edit_all(host: &dyn EditorHost, values: &[f64]) {
    for (index, value) in values.iter().copied().enumerate() {
        if host.params().get(index).to_bits() != value.to_bits() {
            host.edit(ParamEdit::Begin { index });
            host.edit(ParamEdit::Change { index, value });
            host.edit(ParamEdit::End { index });
        }
    }
}

/// The value of each parameter. The bypass keeps what it has.
fn values_of(preset: &Preset, params: &ParamStore) -> Vec<f64> {
    let value = |index| {
        let spec = params.spec(index);
        if spec.bypass {
            return params.get(index);
        }
        spec.constrain(preset.params.get(&spec.id).copied().unwrap_or(spec.default))
    };
    (0..params.len()).map(value).collect()
}

impl PresetManager {
    /// Keeps user presets in the usual place of each system: `Documents` on Windows,
    /// `~/Library/Audio/Presets` on macOS and `~/.local/share` on Linux.
    pub fn new(vendor: &str, name: &str, plugin_id: &str) -> io::Result<Self> {
        let settings = Location::Settings.for_product(vendor, name)?;
        Ok(Self::in_folders(
            plugin_id,
            user_folder(vendor, name)?,
            settings.join("favorites.json"),
        ))
    }

    /// Keeps user presets and the list of favorites where you choose.
    pub fn in_folders(plugin_id: &str, user_folder: PathBuf, favorites_file: PathBuf) -> Self {
        Self {
            plugin: plugin_id.to_owned(),
            user_folder,
            favorites_file,
            embedded: &[],
            factory_folder: None,
            schema: 0,
            migrate: None,
            save_data: None,
            load_data: None,
            entries: Vec::new(),
            problems: Vec::new(),
            favorites: BTreeSet::new(),
            current: None,
            undo: Vec::new(),
            redo: Vec::new(),
            slot: Slot::A,
            other_slot: None,
        }
    }

    /// Adds factory presets that are part of the plugin, as `syrup_build::embed_folder` lists them.
    pub fn factory(mut self, files: &'static [(&'static str, &'static [u8])]) -> Self {
        self.embedded = files;
        self
    }

    /// Adds factory presets that an installer put in a folder.
    pub fn factory_folder(mut self, folder: PathBuf) -> Self {
        self.factory_folder = Some(folder);
        self
    }

    /// Upgrades presets that an older version of the plugin saved.
    ///
    /// Raise `schema` when old presets need a change. `migrate` receives the schema a preset was
    /// saved with, and runs only when that is lower.
    pub fn migrations(mut self, schema: u32, migrate: impl Fn(u32, &mut Preset) + 'static) -> Self {
        self.schema = schema;
        self.migrate = Some(Box::new(migrate));
        self
    }

    /// Stores more than parameters in each preset.
    pub fn data(
        mut self,
        save: impl Fn() -> Value + 'static,
        load: impl Fn(&Value) + 'static,
    ) -> Self {
        self.save_data = Some(Box::new(save));
        self.load_data = Some(Box::new(load));
        self
    }

    pub fn user_folder(&self) -> &Path {
        &self.user_folder
    }

    /// The folder of [`PresetManager::factory_folder`].
    pub fn installed_folder(&self) -> Option<&Path> {
        self.factory_folder.as_deref()
    }

    /// Whether presets are part of the plugin.
    pub fn has_embedded(&self) -> bool {
        !self.embedded.is_empty()
    }

    /// Reads the preset folders and favorites again.
    pub fn refresh(&mut self) -> io::Result<()> {
        self.entries.clear();
        self.problems.clear();
        for (path, bytes) in self.embedded {
            if path.ends_with(&format!(".{PRESET_EXTENSION}")) {
                self.add(format!("factory/{path}"), Source::Embedded(bytes));
            }
        }
        if let Some(folder) = self.factory_folder.clone() {
            self.add_folder("installed", &folder)?;
        }
        self.add_folder("user", &self.user_folder.clone())?;
        self.favorites = self.read_favorites()?;
        Ok(())
    }

    fn add_folder(&mut self, prefix: &str, folder: &Path) -> io::Result<()> {
        let files = match find_files(folder, &[PRESET_EXTENSION]) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            files => files?,
        };
        for path in files {
            let inside = path.strip_prefix(folder).unwrap_or(&path);
            let parts = inside.iter().map(|part| part.to_string_lossy());
            let id = parts.fold(prefix.to_owned(), |id, part| format!("{id}/{part}"));
            self.add(id, Source::File(path));
        }
        Ok(())
    }

    fn add(&mut self, id: String, source: Source) {
        match self.read(&source) {
            Ok(preset) => self.entries.push(PresetEntry {
                is_factory: !id.starts_with("user/"),
                id,
                info: preset.info,
                source,
            }),
            Err(error) => self.problems.push((id, error)),
        }
    }

    /// Every preset, with factory presets first.
    pub fn entries(&self) -> &[PresetEntry] {
        &self.entries
    }

    /// Files that could not be read during the last [`PresetManager::refresh`].
    pub fn problems(&self) -> &[(String, PresetError)] {
        &self.problems
    }

    pub fn search<'a>(&'a self, filter: &'a PresetFilter) -> impl Iterator<Item = &'a PresetEntry> {
        let words: Vec<String> = filter
            .text
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        self.entries.iter().filter(move |entry| {
            let info = &entry.info;
            let everything = [&info.name, &info.author, &info.category]
                .into_iter()
                .chain(&info.tags)
                .map(|text| text.to_lowercase())
                .collect::<Vec<_>>()
                .join("\n");
            words.iter().all(|word| everything.contains(word))
                && (filter.category.is_empty() || filter.category == info.category)
                && filter.tags.iter().all(|tag| info.tags.contains(tag))
                && (!filter.only_favorites || self.is_favorite(&entry.id))
        })
    }

    fn entry(&self, id: &str) -> Result<&PresetEntry, PresetError> {
        let found = self.entries.iter().find(|entry| entry.id == id);
        found.ok_or_else(|| PresetError::Missing(id.to_owned()))
    }

    fn read(&self, source: &Source) -> Result<Preset, PresetError> {
        match source {
            Source::Embedded(bytes) => self.decode(bytes),
            Source::File(path) => self.decode(&read_limited(path)?),
        }
    }

    /// Reads the text of a preset file and upgrades it if it is old.
    pub fn decode(&self, text: &[u8]) -> Result<Preset, PresetError> {
        let value = parse(text, Limits::default())?;
        let version = value["version"]
            .as_u64()
            .filter(|_| value["format"] == FORMAT);
        let version = version.ok_or(PresetError::NotPreset)?;
        let schema = value["schema"].as_u64().unwrap_or(0);
        let plugin = text_of(&value, "plugin");
        if plugin != self.plugin {
            return Err(PresetError::OtherPlugin(plugin));
        }
        if version > FORMAT_VERSION || schema > u64::from(self.schema) {
            return Err(PresetError::Newer);
        }
        let info = PresetInfo {
            name: text_of(&value, "name"),
            author: text_of(&value, "author"),
            category: text_of(&value, "category"),
            tags: value["tags"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|tag| tag.as_str().map(str::to_owned))
                .collect(),
        };
        if info.name.trim().is_empty() {
            return Err(PresetError::NoName);
        }
        let params = value["params"].as_object().ok_or(PresetError::NotPreset)?;
        let params = params
            .iter()
            .map(|(id, value)| Some((id.clone(), value.as_f64()?)))
            .collect::<Option<_>>()
            .ok_or(PresetError::NotPreset)?;
        let mut preset = Preset {
            info,
            params,
            data: value["data"].clone(),
        };
        if let Some(migrate) = &self.migrate {
            if schema < u64::from(self.schema) {
                migrate(schema as u32, &mut preset);
            }
        }
        Ok(preset)
    }

    /// Writes a preset as the text of a file.
    pub fn encode(&self, preset: &Preset) -> String {
        let info = &preset.info;
        let mut file = json!({
            "format": FORMAT,
            "version": FORMAT_VERSION,
            "plugin": self.plugin,
            "schema": self.schema,
            "name": info.name,
            "author": info.author,
            "category": info.category,
            "tags": info.tags,
            "params": preset.params.iter().map(|(id, value)| (id.clone(), json!(value))).collect::<Map<_, _>>(),
        });
        if !preset.data.is_null() {
            file["data"] = preset.data.clone();
        }
        to_text(&file)
    }

    /// Reads a preset of the list without loading it.
    pub fn preset(&self, id: &str) -> Result<Preset, PresetError> {
        self.read(&self.entry(id)?.source)
    }

    /// Reads a preset file without loading it.
    pub fn open(&self, path: &Path) -> Result<Preset, PresetError> {
        self.decode(&read_limited(path)?)
    }

    /// Loads a preset for a host, without steps that a user could take back.
    pub fn apply(&self, preset: &Preset, params: &ParamStore) {
        if let Some(load) = &self.load_data {
            load(&preset.data);
        }
        for (index, value) in values_of(preset, params).into_iter().enumerate() {
            params.set(index, value);
        }
    }

    fn data_now(&self) -> Value {
        self.save_data.as_ref().map_or(Value::Null, |save| save())
    }

    fn snapshot(&self, params: &ParamStore) -> Snapshot {
        Snapshot {
            values: (0..params.len()).map(|index| params.get(index)).collect(),
            data: self.data_now(),
            current: self.current.clone(),
        }
    }

    fn restore(&mut self, snapshot: Snapshot, host: &dyn EditorHost) {
        if let Some(load) = &self.load_data {
            load(&snapshot.data);
        }
        edit_all(host, &snapshot.values);
        self.current = snapshot.current;
    }

    /// Loads a preset. [`PresetManager::undo`] brings back what was there before.
    pub fn load(&mut self, id: &str, host: &dyn EditorHost) -> Result<(), PresetError> {
        let preset = self.read(&self.entry(id)?.source)?;
        let before = self.snapshot(host.params());
        let values = values_of(&preset, host.params());
        self.restore(
            Snapshot {
                values,
                data: preset.data,
                current: None,
            },
            host,
        );
        self.mark_current(id, host.params());
        if self.undo.len() == MOST_UNDO_STEPS {
            self.undo.remove(0);
        }
        self.undo.push(before);
        self.redo.clear();
        Ok(())
    }

    /// Remembers which preset is in use without loading it, for example when a session opens.
    /// It counts as unchanged from the values the plugin has now.
    pub fn mark_current(&mut self, id: &str, params: &ParamStore) {
        let now = self.snapshot(params);
        self.current = Some(Current {
            id: id.to_owned(),
            values: now.values,
            data: now.data,
        });
    }

    /// Remembers which preset is in use without loading it, for example when a window opens again.
    /// Changes since then still count.
    pub fn resume(&mut self, id: &str, params: &ParamStore) -> Result<(), PresetError> {
        let preset = self.read(&self.entry(id)?.source)?;
        self.current = Some(Current {
            id: id.to_owned(),
            values: values_of(&preset, params),
            data: preset.data,
        });
        Ok(())
    }

    /// The preset in use.
    pub fn current(&self) -> Option<&PresetEntry> {
        self.entry(&self.current.as_ref()?.id).ok()
    }

    /// Whether the sound differs from the preset in use. The bypass parameter does not count.
    pub fn is_changed(&self, params: &ParamStore) -> bool {
        self.current.as_ref().is_some_and(|current| {
            let mut values = current.values.iter().enumerate();
            values.any(|(index, value)| {
                !params.spec(index).bypass && params.get(index).to_bits() != value.to_bits()
            }) || current.data != self.data_now()
        })
    }

    /// The preset a number of places after or before the one in use, starting over at the ends.
    pub fn neighbor(&self, steps: isize) -> Option<&PresetEntry> {
        let count = self.entries.len();
        let current = self.current.as_ref();
        let place =
            current.and_then(|now| self.entries.iter().position(|entry| entry.id == now.id));
        let start = match place {
            Some(place) => place as isize,
            None if steps > 0 => -1,
            None => 0,
        };
        (count > 0).then(|| &self.entries[(start + steps).rem_euclid(count as isize) as usize])
    }

    /// Saves the current sound as a user preset and returns its id.
    /// With `replace`, it overwrites a user preset of the same name.
    pub fn save(
        &mut self,
        info: PresetInfo,
        params: &ParamStore,
        replace: bool,
    ) -> Result<String, PresetError> {
        let specs = (0..params.len()).map(|index| (index, params.spec(index)));
        let values = specs.filter(|(_, spec)| !spec.bypass);
        let preset = Preset {
            info,
            params: values
                .map(|(index, spec)| (spec.id.clone(), params.get(index)))
                .collect(),
            data: self.data_now(),
        };
        let id = self.write(preset, replace)?;
        self.mark_current(&id, params);
        Ok(id)
    }

    /// Copies a preset file into the user folder and returns its id.
    pub fn import(&mut self, path: &Path) -> Result<String, PresetError> {
        let preset = self.decode(&read_limited(path)?)?;
        self.write(preset, false)
    }

    fn write(&mut self, mut preset: Preset, replace: bool) -> Result<String, PresetError> {
        preset.info.name = preset.info.name.trim().to_owned();
        let name = preset.info.name.clone();
        if name.is_empty() {
            return Err(PresetError::NoName);
        }
        let file = format!("{}.{PRESET_EXTENSION}", safe_file_name(&name));
        let path = self.user_folder.join(&file);
        if !replace && path.exists() {
            return Err(PresetError::Exists(name));
        }
        fs::create_dir_all(&self.user_folder)?;
        write_atomic(&path, self.encode(&preset).as_bytes())?;
        self.refresh()?;
        let written = self.entries.iter().find(|entry| match &entry.source {
            Source::File(other) => !entry.is_factory && *other == path,
            Source::Embedded(_) => false,
        });
        Ok(written.map_or_else(|| format!("user/{file}"), |entry| entry.id.clone()))
    }

    /// Deletes a user preset.
    pub fn delete(&mut self, id: &str) -> Result<(), PresetError> {
        let path = match self.entry(id)? {
            PresetEntry {
                is_factory: false,
                source: Source::File(path),
                ..
            } => path.clone(),
            _ => return Err(PresetError::ReadOnly),
        };
        fs::remove_file(path)?;
        self.set_favorite(id, false)?;
        Ok(self.refresh()?)
    }

    pub fn is_favorite(&self, id: &str) -> bool {
        self.favorites.contains(id)
    }

    /// Marks or unmarks a favorite, for every instance of the plugin.
    pub fn set_favorite(&mut self, id: &str, is_favorite: bool) -> io::Result<()> {
        let mut favorites = self.read_favorites()?;
        let has_changed = if is_favorite {
            favorites.insert(id.to_owned())
        } else {
            favorites.remove(id)
        };
        if has_changed {
            if let Some(folder) = self.favorites_file.parent() {
                fs::create_dir_all(folder)?;
            }
            write_atomic(&self.favorites_file, to_text(&json!(favorites)).as_bytes())?;
        }
        self.favorites = favorites;
        Ok(())
    }

    fn read_favorites(&self) -> io::Result<BTreeSet<String>> {
        let text = match fs::read(&self.favorites_file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
            text => text?,
        };
        let list = parse(&text, Limits::default()).map_err(io::Error::other)?;
        let ids = list.as_array().into_iter().flatten();
        Ok(ids
            .filter_map(|id| id.as_str().map(str::to_owned))
            .collect())
    }

    /// Takes back the last preset load. Returns `false` if there is none.
    pub fn undo(&mut self, host: &dyn EditorHost) -> bool {
        let Some(before) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.snapshot(host.params()));
        self.restore(before, host);
        true
    }

    /// Repeats a load that [`PresetManager::undo`] took back.
    pub fn redo(&mut self, host: &dyn EditorHost) -> bool {
        let Some(after) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.snapshot(host.params()));
        self.restore(after, host);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The side of the A/B comparison in use.
    pub fn slot(&self) -> Slot {
        self.slot
    }

    /// Keeps the current sound and changes to the other side, which starts as a copy.
    pub fn switch_slot(&mut self, host: &dyn EditorHost) {
        let now = self.snapshot(host.params());
        if let Some(other) = self.other_slot.replace(now) {
            self.restore(other, host);
        }
        self.slot = match self.slot {
            Slot::A => Slot::B,
            Slot::B => Slot::A,
        };
    }

    /// Makes the other side the same as the current sound.
    pub fn copy_to_other_slot(&mut self, params: &ParamStore) {
        self.other_slot = Some(self.snapshot(params));
    }
}
