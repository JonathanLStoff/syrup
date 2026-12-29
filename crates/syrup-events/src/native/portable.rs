use std::cell::Cell;
use std::sync::{Mutex, PoisonError};
use std::thread::{self, Thread};
use std::time::Duration;

static RUNNER: Mutex<Option<Thread>> = Mutex::new(None);

thread_local! {
    static QUIT: Cell<bool> = const { Cell::new(false) };
}

fn set_runner(thread: Option<Thread>) {
    *RUNNER.lock().unwrap_or_else(PoisonError::into_inner) = thread;
}

pub(crate) fn start() -> bool {
    QUIT.set(false);
    true
}

pub(crate) fn stop() {}

pub(crate) fn wake() {
    if let Some(thread) = &*RUNNER.lock().unwrap_or_else(PoisonError::into_inner) {
        thread.unpark();
    }
}

pub(crate) fn run() {
    set_runner(Some(thread::current()));
    while !QUIT.get() {
        crate::pump();
        if !QUIT.get() {
            thread::park_timeout(Duration::from_millis(15));
        }
    }
    set_runner(None);
}

pub(crate) fn quit() {
    QUIT.set(true);
}
