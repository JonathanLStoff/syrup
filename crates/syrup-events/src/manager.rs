use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, PoisonError};

use syrup_core::rt::is_rt_section;

use crate::{native, updates};

type Message = Box<dyn FnOnce() + Send>;

static MESSAGE_THREAD: AtomicU64 = AtomicU64::new(0);
static SENDER: Mutex<Option<Sender<Message>>> = Mutex::new(None);

thread_local! {
    static THREAD_ID: u64 = {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        NEXT.fetch_add(1, Ordering::Relaxed)
    };
    static ATTACHMENTS: Cell<usize> = const { Cell::new(0) };
    static MESSAGES: RefCell<Option<Rc<Receiver<Message>>>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EventError {
    #[error("another thread is already the message thread")]
    OtherThread,
    #[error("there is no message thread, or it stopped before answering")]
    NotRunning,
    #[error("the audio thread must not wait for the message thread")]
    AudioThread,
    #[error("the system refused to create the message loop")]
    System,
}

/// Keeps the message thread's queue alive. When the last one is dropped, unsent messages are
/// discarded.
#[derive(Debug)]
#[must_use = "messages stop as soon as this is dropped"]
pub struct Attachment(PhantomData<*const ()>);

/// Makes the calling thread the message thread, or joins it if it already is.
///
/// On Windows and Apple systems, messages then arrive through the system's own loop, whoever
/// runs it. On other systems the owner of the loop calls [`pump`] about 60 times a second.
pub fn attach() -> Result<Attachment, EventError> {
    let id = THREAD_ID.with(|id| *id);
    match MESSAGE_THREAD.compare_exchange(0, id, Ordering::AcqRel, Ordering::Acquire) {
        Ok(_) => {
            if !native::start() {
                MESSAGE_THREAD.store(0, Ordering::Release);
                return Err(EventError::System);
            }
            let (sender, receiver) = mpsc::channel();
            MESSAGES.set(Some(Rc::new(receiver)));
            *SENDER.lock().unwrap_or_else(PoisonError::into_inner) = Some(sender);
        }
        Err(owner) if owner == id => {}
        Err(_) => return Err(EventError::OtherThread),
    }
    ATTACHMENTS.set(ATTACHMENTS.get() + 1);
    Ok(Attachment(PhantomData))
}

impl Drop for Attachment {
    fn drop(&mut self) {
        let left = ATTACHMENTS.get() - 1;
        ATTACHMENTS.set(left);
        if left == 0 {
            native::stop();
            *SENDER.lock().unwrap_or_else(PoisonError::into_inner) = None;
            drop(MESSAGES.take());
            MESSAGE_THREAD.store(0, Ordering::Release);
        }
    }
}

/// Whether this is the message thread. It never locks.
pub fn is_message_thread() -> bool {
    MESSAGE_THREAD.load(Ordering::Acquire) == THREAD_ID.with(|id| *id)
}

/// Runs `message` on the message thread soon, after the ones sent before it.
///
/// This allocates, so the audio thread uses [`crate::AsyncTrigger`] instead.
pub fn call_async(message: impl FnOnce() + Send + 'static) -> Result<(), EventError> {
    let sent = {
        let sender = SENDER.lock().unwrap_or_else(PoisonError::into_inner);
        let sender = sender.as_ref().ok_or(EventError::NotRunning)?;
        sender.send(Box::new(message))
    };
    sent.map_err(|_| EventError::NotRunning)?;
    native::wake();
    Ok(())
}

/// Runs `message` on the message thread and waits for its result.
///
/// On the message thread it runs at once. On the audio thread it fails without running.
pub fn call_sync<R: Send + 'static>(
    message: impl FnOnce() -> R + Send + 'static,
) -> Result<R, EventError> {
    if is_rt_section() {
        return Err(EventError::AudioThread);
    }
    if is_message_thread() {
        return Ok(message());
    }
    let (answer, result) = mpsc::sync_channel(1);
    call_async(move || {
        let _ = answer.send(message());
    })?;
    result.recv().map_err(|_| EventError::NotRunning)
}

/// Runs a callback and logs a panic instead of letting it reach the system or the host, which
/// would end the whole program.
pub fn contain(run: impl FnOnce()) {
    if catch_unwind(AssertUnwindSafe(run)).is_err() {
        syrup_core::tracing::error!("a message callback panicked");
    }
}

/// Runs everything that is due. It does nothing on other threads.
pub fn pump() {
    if !is_message_thread() {
        return;
    }
    if let Some(messages) = MESSAGES.with_borrow(Clone::clone) {
        let mut budget = 1000;
        while let Ok(message) = messages.try_recv() {
            contain(message);
            budget -= 1;
            if budget == 0 {
                native::wake();
                break;
            }
        }
    }
    updates::run_due();
}

/// Runs the message loop of a standalone application until [`quit`].
/// Never call this in a plugin, where the host runs the loop.
pub fn run() -> Result<(), EventError> {
    let _attachment = attach()?;
    native::run();
    Ok(())
}

/// Ends [`run`]. Any thread may call it.
pub fn quit() -> Result<(), EventError> {
    call_async(native::quit)
}
