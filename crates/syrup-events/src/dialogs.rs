//! The system's own windows for choosing files and for messages.
//!
//! They never block. The answer arrives later on the message thread, where the call must be made
//! as well.
//!
//! ```no_run
//! use syrup_events::dialogs::FileChooser;
//!
//! # fn main() -> Result<(), syrup_events::EventError> {
//! FileChooser::new("Load an impulse response")
//!     .filter("Audio", &["wav", "flac", "aiff"])
//!     .open_file(|file| {
//!         if let Some(file) = file {
//!             println!("{}", file.display());
//!         }
//!     })
//! # }
//! ```

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::Thread;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle, WindowHandle,
};

use crate::{EventError, call_async, is_message_thread};

/// A window for choosing files or folders.
#[derive(Clone, Debug, Default)]
#[must_use = "it shows nothing until you call a method such as `open_file`"]
pub struct FileChooser {
    title: String,
    folder: Option<PathBuf>,
    file_name: Option<String>,
    filters: Vec<(String, Vec<String>)>,
    parent: Option<RawWindowHandle>,
}

impl FileChooser {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// The folder to start in.
    pub fn folder(mut self, folder: impl AsRef<Path>) -> Self {
        self.folder = Some(folder.as_ref().to_owned());
        self
    }

    /// The name that [`FileChooser::save_file`] suggests.
    pub fn file_name(mut self, name: impl Into<String>) -> Self {
        self.file_name = Some(name.into());
        self
    }

    /// Offers files with these extensions, written without a dot. The first filter is active.
    pub fn filter(mut self, name: impl Into<String>, extensions: &[&str]) -> Self {
        let extensions = extensions.iter().map(|&text| text.to_owned()).collect();
        self.filters.push((name.into(), extensions));
        self
    }

    /// Keeps the chooser in front of this window. It must stay open until the call returns.
    pub fn parent(mut self, window: RawWindowHandle) -> Self {
        self.parent = Some(window);
        self
    }

    fn dialog(self) -> rfd::AsyncFileDialog {
        let mut dialog = rfd::AsyncFileDialog::new().set_title(self.title);
        if let Some(folder) = self.folder {
            dialog = dialog.set_directory(folder);
        }
        if let Some(name) = self.file_name {
            dialog = dialog.set_file_name(name);
        }
        for (name, extensions) in self.filters {
            dialog = dialog.add_filter(name, &extensions);
        }
        match self.parent {
            Some(window) => dialog.set_parent(&Parent(window)),
            None => dialog,
        }
    }

    /// Asks for a file that exists. The answer is `None` if the user cancels.
    pub fn open_file(
        self,
        answer: impl FnOnce(Option<PathBuf>) + 'static,
    ) -> Result<(), EventError> {
        ask(
            move || self.dialog().pick_file(),
            |file| file.map(path),
            answer,
        )
    }

    /// Asks for one or more files that exist. The answer is empty if the user cancels.
    pub fn open_files(self, answer: impl FnOnce(Vec<PathBuf>) + 'static) -> Result<(), EventError> {
        ask(
            move || self.dialog().pick_files(),
            |files| files.into_iter().flatten().map(path).collect(),
            answer,
        )
    }

    /// Asks for a folder. The answer is `None` if the user cancels.
    pub fn open_folder(
        self,
        answer: impl FnOnce(Option<PathBuf>) + 'static,
    ) -> Result<(), EventError> {
        ask(
            move || self.dialog().pick_folder(),
            |folder| folder.map(path),
            answer,
        )
    }

    /// Asks where to save. The system asks before it lets the user choose a file that exists. The
    /// answer is `None` if the user cancels.
    pub fn save_file(
        self,
        answer: impl FnOnce(Option<PathBuf>) + 'static,
    ) -> Result<(), EventError> {
        ask(
            move || self.dialog().save_file(),
            |file| file.map(path),
            answer,
        )
    }
}

fn path(file: rfd::FileHandle) -> PathBuf {
    file.path().to_owned()
}

/// The picture beside a message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageLevel {
    #[default]
    Info,
    Warning,
    Error,
}

/// The buttons under a message. The system writes them in the user's language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageButtons {
    #[default]
    Ok,
    OkCancel,
    YesNo,
    YesNoCancel,
}

/// The button that the user pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageAnswer {
    Ok,
    Yes,
    No,
    /// Also when the user closed the window.
    Cancel,
}

/// A message in a window of its own.
#[derive(Clone, Debug, Default)]
#[must_use = "it shows nothing until you call `show`"]
pub struct NativeMessageBox {
    title: String,
    text: String,
    level: MessageLevel,
    buttons: MessageButtons,
    parent: Option<RawWindowHandle>,
}

impl NativeMessageBox {
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
            ..Self::default()
        }
    }

    pub fn level(mut self, level: MessageLevel) -> Self {
        self.level = level;
        self
    }

    pub fn buttons(mut self, buttons: MessageButtons) -> Self {
        self.buttons = buttons;
        self
    }

    /// Keeps the message in front of this window. It must stay open until the call returns.
    pub fn parent(mut self, window: RawWindowHandle) -> Self {
        self.parent = Some(window);
        self
    }

    pub fn show(self, answer: impl FnOnce(MessageAnswer) + 'static) -> Result<(), EventError> {
        let level = match self.level {
            MessageLevel::Info => rfd::MessageLevel::Info,
            MessageLevel::Warning => rfd::MessageLevel::Warning,
            MessageLevel::Error => rfd::MessageLevel::Error,
        };
        let buttons = match self.buttons {
            MessageButtons::Ok => rfd::MessageButtons::Ok,
            MessageButtons::OkCancel => rfd::MessageButtons::OkCancel,
            MessageButtons::YesNo => rfd::MessageButtons::YesNo,
            MessageButtons::YesNoCancel => rfd::MessageButtons::YesNoCancel,
        };
        let start = move || {
            let dialog = rfd::AsyncMessageDialog::new()
                .set_title(self.title)
                .set_description(self.text)
                .set_level(level)
                .set_buttons(buttons);
            match self.parent {
                Some(window) => dialog.set_parent(&Parent(window)),
                None => dialog,
            }
            .show()
        };
        let translate = |result| match result {
            rfd::MessageDialogResult::Ok => MessageAnswer::Ok,
            rfd::MessageDialogResult::Yes => MessageAnswer::Yes,
            rfd::MessageDialogResult::No => MessageAnswer::No,
            _ => MessageAnswer::Cancel,
        };
        ask(start, translate, answer)
    }
}

struct Parent(RawWindowHandle);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: the caller of `parent` promises that the window is open while the dialog starts.
        Ok(unsafe { WindowHandle::borrow_raw(self.0) })
    }
}

impl HasDisplayHandle for Parent {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Err(HandleError::NotSupported)
    }
}

type Answer = Box<dyn FnOnce(Box<dyn std::any::Any>)>;

thread_local! {
    /// The closures that wait for an answer. They stay on this thread, so they may hold anything.
    static WAITING: RefCell<HashMap<u64, Answer>> = RefCell::default();
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// Starts a dialog here, waits for it on another thread, and brings the result back.
fn ask<F, R>(
    start: impl FnOnce() -> F,
    translate: impl FnOnce(F::Output) -> R + Send + 'static,
    answer: impl FnOnce(R) + 'static,
) -> Result<(), EventError>
where
    F: Future + Send + 'static,
    R: Send + 'static,
{
    if !is_message_thread() {
        return Err(EventError::OtherThread);
    }
    stay_loaded();
    let number = NEXT.replace(NEXT.get() + 1);
    let answer: Answer = Box::new(move |result| {
        if let Ok(result) = result.downcast::<R>() {
            answer(*result);
        }
    });
    WAITING.with_borrow_mut(|waiting| waiting.insert(number, answer));
    let dialog = start();
    let wait = move || {
        let result = translate(block_on(dialog));
        // Without a message thread, the program or plugin is gone and nobody needs the answer.
        let _ = call_async(move || {
            let answer = WAITING.with_borrow_mut(|waiting| waiting.remove(&number));
            if let Some(answer) = answer {
                answer(Box::new(result));
            }
        });
    };
    let thread = std::thread::Builder::new().name("dialog".to_owned());
    if thread.spawn(wait).is_err() {
        WAITING.with_borrow_mut(|waiting| waiting.remove(&number));
        return Err(EventError::System);
    }
    Ok(())
}

struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

fn block_on<F: Future>(future: F) -> F::Output {
    let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        if let Poll::Ready(result) = future.as_mut().poll(&mut context) {
            return result;
        }
        std::thread::park();
    }
}

/// Keeps a plugin's library in memory, because a host may unload it while a dialog still runs its
/// code on another thread.
#[cfg(windows)]
fn stay_loaded() {
    use windows_sys::Win32::System::LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN, GetModuleHandleExW,
    };
    let mut module = std::ptr::null_mut();
    let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN;
    // SAFETY: the address is inside this library, and there is room for the result.
    unsafe {
        GetModuleHandleExW(
            flags,
            (stay_loaded as fn() as *const ()).cast(),
            &raw mut module,
        )
    };
}

/// The other systems do not unload a library with a running Rust thread.
#[cfg(not(windows))]
fn stay_loaded() {}
