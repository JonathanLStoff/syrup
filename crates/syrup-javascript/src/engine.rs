use std::io;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use syrup_core::json::Value;

use crate::interpreter;

/// Boa needs much room for nested scripts. The system gives out only the part that is used.
const STACK: usize = 256 << 20;
/// How long a script on time may take to hand over its result.
const GRACE: Duration = Duration::from_millis(200);

pub(crate) type Native = Box<dyn FnMut(&[Value]) -> Result<Value, String> + Send>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// How long each run may take.
    pub time: Duration,
    /// How many turns all loops of one function call may take together. This also ends loops inside
    /// of callbacks, such as those of `forEach`, which the time limit cannot reach.
    pub loops: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            time: Duration::from_secs(1),
            loops: 10_000_000,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ScriptError {
    /// The script has a mistake or threw an error, in the words of JavaScript.
    #[error("{0}")]
    Script(String),
    /// The script ran for too long. Its variables and functions are gone, but everything from
    /// [`JavascriptEngine::register`] and [`JavascriptEngine::set`] is still there.
    #[error("the script took too long")]
    TimedOut,
    /// A script that ran for too long has not ended yet.
    #[error("the last script is still ending")]
    Busy,
    #[error("`{0}` is not a name such as `gain` or `synth.gain`")]
    Name(String),
    #[error("the script engine stopped")]
    Stopped,
}

pub(crate) enum Command {
    Register(String, Native),
    Set(String, Value),
    Run(String, Sender<Result<Value, ScriptError>>),
}

/// Runs scripts on a thread of its own. Scripts reach nothing but the language itself and what you
/// give them: no files, no network and no timers.
///
/// Values travel as JSON, so functions and `undefined` arrive as `null`. A promise arrives as its
/// result. The variables of a script stay for the next one.
///
/// Never use this on the audio thread. There is no memory limit, so a script can use up the memory
/// of the computer. Working with lists that nest tens of thousands of levels deep, for example with
/// `JSON.stringify`, can overflow the stack and end the whole app. Run only scripts that the user
/// trusts.
pub struct JavascriptEngine {
    settings: Settings,
    commands: Option<Sender<Command>>,
    late: Option<Receiver<Result<Value, ScriptError>>>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for JavascriptEngine {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("JavascriptEngine")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

fn check_name(name: &str) -> Result<(), ScriptError> {
    let is_word = |word: &str| {
        let is_letter = |letter: char| letter.is_ascii_alphabetic() || "_$".contains(letter);
        word.starts_with(is_letter)
            && word
                .chars()
                .all(|letter| is_letter(letter) || letter.is_ascii_digit())
    };
    if name.split('.').all(is_word) && !name.split('.').any(|word| word == "__proto__") {
        Ok(())
    } else {
        Err(ScriptError::Name(name.to_owned()))
    }
}

impl JavascriptEngine {
    pub fn new(settings: Settings) -> io::Result<Self> {
        let (commands, receiver) = channel();
        let thread = thread::Builder::new()
            .name("syrup-javascript".to_owned())
            .stack_size(STACK)
            .spawn(move || interpreter::serve(settings, &receiver))?;
        Ok(Self {
            settings,
            commands: Some(commands),
            late: None,
            thread: Some(thread),
        })
    }

    fn send(&self, command: Command) -> Result<(), ScriptError> {
        let commands = self.commands.as_ref().ok_or(ScriptError::Stopped)?;
        commands.send(command).map_err(|_| ScriptError::Stopped)
    }

    /// Gives scripts a function, such as `mute` or `synth.mute`. It runs on the thread of the
    /// engine, and an error reaches the script as an exception.
    pub fn register(
        &mut self,
        name: &str,
        function: impl FnMut(&[Value]) -> Result<Value, String> + Send + 'static,
    ) -> Result<(), ScriptError> {
        check_name(name)?;
        self.send(Command::Register(name.to_owned(), Box::new(function)))
    }

    /// Gives scripts a value, such as `tempo` or `song.tempo`.
    pub fn set(&mut self, name: &str, value: Value) -> Result<(), ScriptError> {
        check_name(name)?;
        self.send(Command::Set(name.to_owned(), value))
    }

    /// Runs a script and returns the value of its last statement.
    pub fn run(&mut self, script: &str) -> Result<Value, ScriptError> {
        if let Some(late) = &self.late {
            if late.try_recv() == Err(TryRecvError::Empty) {
                return Err(ScriptError::Busy);
            }
            self.late = None;
        }
        let (sender, result) = channel();
        self.send(Command::Run(script.to_owned(), sender))?;
        match result.recv_timeout(self.settings.time.saturating_add(GRACE)) {
            Ok(result) => result,
            Err(RecvTimeoutError::Disconnected) => Err(ScriptError::Stopped),
            Err(RecvTimeoutError::Timeout) => {
                self.late = Some(result);
                Err(ScriptError::TimedOut)
            }
        }
    }

    /// Calls a function of a script, such as `onNote` or `macros.start`.
    pub fn call(&mut self, function: &str, values: &[Value]) -> Result<Value, ScriptError> {
        check_name(function)?;
        let values = Value::from(values.to_vec()).to_string();
        let text = Value::from(values);
        self.run(&format!("{function}(...JSON.parse({text}))"))
    }
}

impl Drop for JavascriptEngine {
    /// Waits for a script that still runs, because a plugin must not leave a thread behind.
    fn drop(&mut self) {
        self.commands = None;
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}
