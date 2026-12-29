//! Finds the installed plugins without risk to the program that asks.
//!
//! Plugins run in worker processes while they are scanned, so one that crashes or hangs is only
//! blocked. The worker is the program itself, started again:
//!
//! ```no_run
//! use syrup_audio_processors_headless::hosting::AudioPluginFormatManager;
//! use syrup_audio_processors_headless::scanning::{PluginScanner, run_scan_worker};
//!
//! run_scan_worker();
//! let mut scanner = PluginScanner::new(AudioPluginFormatManager::new(), "plugins.json".into());
//! scanner.scan(|file| println!("{}", file.display()))?;
//! for plugin in scanner.plugins() {
//!     println!("{} by {}", plugin.name, plugin.vendor);
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, UNIX_EPOCH};

use syrup_core::files::write_atomic;
use syrup_core::json::{Limits, Value, json, parse, to_text};

use crate::hosting::{AudioPluginFormatManager, PluginDescription, PluginFormat};

const WORKER: &str = "--syrup-scan-plugin";
const TIME_LIMIT: Duration = Duration::from_secs(30);
const WORKERS: usize = 4;
const VERSION: u64 = 1;
const LIMITS: Limits = Limits {
    bytes: 64 << 20,
    depth: 16,
};
const BUNDLE_DEPTH: usize = 8;

static HAS_WORKER: AtomicBool = AtomicBool::new(false);

#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    #[error("call run_scan_worker first thing in main, or scan in this process")]
    NoWorker,
    #[error("the list of plugins cannot be saved: {0}")]
    Save(#[from] std::io::Error),
}

/// Call this first thing in `main`. In a worker process it scans one plugin file and never
/// returns.
pub fn run_scan_worker() {
    HAS_WORKER.store(true, Ordering::Release);
    let mut arguments = std::env::args_os().skip(1);
    if arguments.next().as_deref() != Some(OsStr::new(WORKER)) {
        return;
    }
    let (Some(mark), Some(file)) = (arguments.next(), arguments.next()) else {
        std::process::exit(2);
    };
    let outcome = Outcome::of(&AudioPluginFormatManager::default(), Path::new(&file));
    println!("\n{}{}", mark.to_string_lossy(), outcome.to_json());
    std::process::exit(0);
}

/// Where the code of plugins runs during a scan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Isolation {
    /// In worker processes. The program must call [`run_scan_worker`].
    #[default]
    Workers,
    /// In this process, for systems without worker processes. A plugin that crashes takes the
    /// program with it, and is blocked when the program scans again.
    None,
}

/// Why a plugin file has no plugins to offer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The file did not load, for this reason.
    Failed(String),
    Crashed,
    /// It was still busy after 30 seconds.
    TimedOut,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Outcome {
    Plugins(Vec<PluginDescription>),
    Problem(Problem),
}

/// Changes whenever a file or anything in a bundle does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Stamp {
    bytes: u64,
    files: u64,
    newest: u64,
}

#[derive(Clone, Debug)]
struct Entry {
    stamp: Stamp,
    outcome: Outcome,
}

/// Keeps the list of installed plugins in a file, and scans only what changed.
#[derive(Debug)]
pub struct PluginScanner {
    manager: AudioPluginFormatManager,
    list: PathBuf,
    isolation: Isolation,
    entries: BTreeMap<PathBuf, Entry>,
}

impl PluginScanner {
    /// Reads the list of earlier scans, if there is one. A damaged list is made again.
    pub fn new(manager: AudioPluginFormatManager, list: PathBuf) -> Self {
        let entries = std::fs::read(&list).ok().and_then(|text| read_list(&text));
        Self {
            manager,
            list,
            isolation: Isolation::default(),
            entries: entries.unwrap_or_default(),
        }
    }

    pub fn isolation(mut self, isolation: Isolation) -> Self {
        self.isolation = isolation;
        self
    }

    /// Every plugin that works.
    pub fn plugins(&self) -> impl Iterator<Item = &PluginDescription> {
        self.entries
            .values()
            .flat_map(|entry| match &entry.outcome {
                Outcome::Plugins(plugins) => plugins.as_slice(),
                Outcome::Problem(_) => &[],
            })
    }

    /// The files that did not work. They stay out until they change or you call
    /// [`PluginScanner::retry`].
    pub fn problems(&self) -> impl Iterator<Item = (&Path, &Problem)> {
        self.entries
            .iter()
            .filter_map(|(file, entry)| match &entry.outcome {
                Outcome::Problem(problem) => Some((file.as_path(), problem)),
                Outcome::Plugins(_) => None,
            })
    }

    /// Scans a file again in the next [`PluginScanner::scan`], even if it did not change.
    pub fn retry(&mut self, file: &Path) {
        self.entries.remove(file);
    }

    /// Looks for new, changed and removed plugins. This takes a while, so keep it off the
    /// interface thread unless you scan in this process.
    ///
    /// `progress` runs before each file that is scanned.
    pub fn scan(&mut self, mut progress: impl FnMut(&Path)) -> Result<(), ScanError> {
        if self.isolation == Isolation::Workers && !HAS_WORKER.load(Ordering::Acquire) {
            return Err(ScanError::NoWorker);
        }
        let files: BTreeMap<PathBuf, Stamp> = self
            .manager
            .files()
            .into_iter()
            .map(|file| {
                let stamp = Stamp::of(&file);
                (file, stamp)
            })
            .collect();
        self.entries.retain(|file, _| files.contains_key(file));
        let is_new = |(file, stamp): &(PathBuf, Stamp)| {
            self.entries
                .get(file)
                .is_none_or(|entry| entry.stamp != *stamp)
        };
        let new: Vec<(PathBuf, Stamp)> = files.into_iter().filter(is_new).collect();
        match self.isolation {
            Isolation::None => self.scan_here(new, &mut progress)?,
            Isolation::Workers => self.scan_in_workers(&new, &mut progress)?,
        }
        self.save()
    }

    fn scan_here(
        &mut self,
        files: Vec<(PathBuf, Stamp)>,
        progress: &mut dyn FnMut(&Path),
    ) -> Result<(), ScanError> {
        for (file, stamp) in files {
            progress(&file);
            let outcome = Outcome::Problem(Problem::Crashed);
            self.entries.insert(file.clone(), Entry { stamp, outcome });
            self.save()?;
            let outcome = Outcome::of(&self.manager, &file);
            self.entries.insert(file, Entry { stamp, outcome });
        }
        Ok(())
    }

    fn scan_in_workers(
        &mut self,
        files: &[(PathBuf, Stamp)],
        progress: &mut dyn FnMut(&Path),
    ) -> Result<(), ScanError> {
        let program = std::env::current_exe()?;
        let next = AtomicUsize::new(0);
        let (sender, receiver) = mpsc::channel();
        std::thread::scope(|scope| {
            for _ in 0..WORKERS.min(files.len()) {
                let (sender, next, program) = (sender.clone(), &next, &program);
                scope.spawn(move || {
                    while let Some((file, stamp)) = files.get(next.fetch_add(1, Ordering::Relaxed))
                    {
                        let is_wanted = sender.send((file, *stamp, None)).is_ok();
                        let outcome = is_wanted.then(|| scan_in_worker(program, file));
                        if !is_wanted || sender.send((file, *stamp, outcome)).is_err() {
                            return;
                        }
                    }
                });
            }
            drop(sender);
            for (file, stamp, outcome) in receiver {
                match outcome {
                    None => progress(file),
                    Some(outcome) => {
                        self.entries.insert(file.clone(), Entry { stamp, outcome });
                        self.save()?;
                    }
                }
            }
            Ok(())
        })
    }

    fn save(&self) -> Result<(), ScanError> {
        let entry = |(file, entry): (&PathBuf, &Entry)| {
            let stamp = entry.stamp;
            Some(json!({
                "file": file.to_str()?,
                "stamp": [stamp.bytes, stamp.files, stamp.newest],
                "outcome": entry.outcome.to_json(),
            }))
        };
        let files: Vec<Value> = self.entries.iter().filter_map(entry).collect();
        let list = json!({ "version": VERSION, "files": files });
        write_atomic(&self.list, to_text(&list).as_bytes())?;
        Ok(())
    }
}

fn read_list(text: &[u8]) -> Option<BTreeMap<PathBuf, Entry>> {
    let list = parse(text, LIMITS).ok()?;
    if list["version"].as_u64() != Some(VERSION) {
        return None;
    }
    let entry = |entry: &Value| {
        let stamp = Stamp {
            bytes: entry["stamp"][0].as_u64()?,
            files: entry["stamp"][1].as_u64()?,
            newest: entry["stamp"][2].as_u64()?,
        };
        let file = PathBuf::from(entry["file"].as_str()?);
        let outcome = Outcome::from_json(&entry["outcome"], &file)?;
        Some((file, Entry { stamp, outcome }))
    };
    Some(list["files"].as_array()?.iter().filter_map(entry).collect())
}

impl Stamp {
    fn of(file: &Path) -> Self {
        let mut stamp = Self::default();
        stamp.add(file, BUNDLE_DEPTH);
        stamp
    }

    fn add(&mut self, path: &Path, depth: usize) {
        let Ok(metadata) = std::fs::metadata(path) else {
            return;
        };
        if metadata.is_dir() {
            let entries = std::fs::read_dir(path).ok().filter(|_| depth > 0);
            for entry in entries.into_iter().flatten().flatten() {
                self.add(&entry.path(), depth - 1);
            }
            return;
        }
        let changed = metadata.modified().ok();
        let changed = changed.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
        let changed = changed.and_then(|time| u64::try_from(time.as_nanos()).ok());
        self.bytes = self.bytes.wrapping_add(metadata.len());
        self.files += 1;
        self.newest = self.newest.max(changed.unwrap_or(0));
    }
}

impl Outcome {
    fn of(manager: &AudioPluginFormatManager, file: &Path) -> Self {
        match manager.list(file) {
            Ok(plugins) => Self::Plugins(plugins),
            Err(error) => Self::Problem(Problem::Failed(error.to_string())),
        }
    }

    fn to_json(&self) -> Value {
        let plugin = |plugin: &PluginDescription| {
            json!({
                "id": plugin.id,
                "name": plugin.name,
                "vendor": plugin.vendor,
                "version": plugin.version,
                "instrument": plugin.is_instrument,
                "kinds": plugin.kinds,
            })
        };
        match self {
            Self::Plugins(plugins) => {
                json!({ "plugins": plugins.iter().map(plugin).collect::<Vec<_>>() })
            }
            Self::Problem(Problem::Failed(reason)) => json!({ "failed": reason }),
            Self::Problem(Problem::Crashed) => json!("crashed"),
            Self::Problem(Problem::TimedOut) => json!("timed out"),
        }
    }

    fn from_json(value: &Value, file: &Path) -> Option<Self> {
        match value.as_str() {
            Some("crashed") => return Some(Self::Problem(Problem::Crashed)),
            Some("timed out") => return Some(Self::Problem(Problem::TimedOut)),
            _ => {}
        }
        if let Some(reason) = value["failed"].as_str() {
            return Some(Self::Problem(Problem::Failed(reason.to_owned())));
        }
        let format = PluginFormat::of(file)?;
        let plugin = |plugin: &Value| {
            let text = |name: &str| plugin[name].as_str().map(str::to_owned);
            let kinds = plugin["kinds"].as_array()?.iter();
            Some(PluginDescription {
                format,
                file: file.to_owned(),
                id: text("id")?,
                name: text("name")?,
                vendor: text("vendor")?,
                version: text("version")?,
                is_instrument: plugin["instrument"].as_bool()?,
                kinds: kinds
                    .filter_map(|kind| kind.as_str().map(str::to_owned))
                    .collect(),
            })
        };
        let plugins = value["plugins"].as_array()?.iter().map(plugin);
        plugins.collect::<Option<_>>().map(Self::Plugins)
    }
}

fn scan_in_worker(program: &Path, file: &Path) -> Outcome {
    static NUMBER: AtomicUsize = AtomicUsize::new(0);
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    let mark = format!("syrup-scan-{}-{number}:", std::process::id());
    let mut command = Command::new(program);
    command
        .args([OsStr::new(WORKER), OsStr::new(&mark), file.as_os_str()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    match command.spawn() {
        Ok(worker) => wait(worker, &mark, file),
        Err(error) => Outcome::Problem(Problem::Failed(error.to_string())),
    }
}

/// Waits for the marked line of a worker. Plugins may print other text around it.
fn wait(mut worker: Child, mark: &str, file: &Path) -> Outcome {
    let (sender, receiver) = mpsc::channel();
    if let Some(output) = worker.stdout.take() {
        let (mark, file) = (mark.to_owned(), file.to_owned());
        std::thread::spawn(move || {
            let mut output = BufReader::new(output);
            let mut line = Vec::new();
            while let Ok(1..) = output
                .by_ref()
                .take(LIMITS.bytes as u64)
                .read_until(b'\n', &mut line)
            {
                if let Some(outcome) = answer(&line, &mark, &file) {
                    let _ = sender.send(outcome);
                    return;
                }
                line.clear();
            }
        });
    }
    let outcome = receiver.recv_timeout(TIME_LIMIT).unwrap_or_else(|error| {
        Outcome::Problem(match error {
            mpsc::RecvTimeoutError::Timeout => Problem::TimedOut,
            mpsc::RecvTimeoutError::Disconnected => Problem::Crashed,
        })
    });
    let _ = worker.kill();
    let _ = worker.wait();
    outcome
}

fn answer(line: &[u8], mark: &str, file: &Path) -> Option<Outcome> {
    let start = line
        .windows(mark.len())
        .position(|part| part == mark.as_bytes())?
        + mark.len();
    Outcome::from_json(&parse(&line[start..], LIMITS).ok()?, file)
}
