use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::manager::contain;

struct Update {
    pending: Arc<AtomicBool>,
    run: Box<dyn Fn()>,
}

struct Scheduled {
    interval: Duration,
    due: Cell<Instant>,
    run: Box<dyn Fn()>,
}

thread_local! {
    static UPDATES: RefCell<Vec<Weak<Update>>> = const { RefCell::new(Vec::new()) };
    static TIMERS: RefCell<Vec<Weak<Scheduled>>> = const { RefCell::new(Vec::new()) };
}

fn live<T: ?Sized>(list: &RefCell<Vec<Weak<T>>>) -> Vec<Weak<T>> {
    let mut list = list.borrow_mut();
    list.retain(|item| item.strong_count() > 0);
    list.clone()
}

pub(crate) fn run_due() {
    for update in UPDATES.with(live) {
        if let Some(update) = update.upgrade() {
            if update.pending.swap(false, Ordering::Acquire) {
                contain(|| (update.run)());
            }
        }
    }
    for timer in TIMERS.with(live) {
        if let Some(timer) = timer.upgrade() {
            let now = Instant::now();
            if now >= timer.due.get() {
                timer.due.set((timer.due.get() + timer.interval).max(now));
                contain(|| (timer.run)());
            }
        }
    }
}

/// Calls a function on the message thread after any thread asks for it.
/// Several requests before the call become one. Create it on the message thread.
pub struct AsyncUpdater {
    update: Rc<Update>,
}

impl std::fmt::Debug for AsyncUpdater {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AsyncUpdater")
            .field("pending", &self.update.pending)
            .finish_non_exhaustive()
    }
}

/// Requests a call from an [`AsyncUpdater`]. It never locks, allocates or calls the system, so
/// the audio thread can use it. The call follows within about 15 milliseconds.
#[derive(Clone, Debug)]
pub struct AsyncTrigger(Arc<AtomicBool>);

impl AsyncTrigger {
    pub fn trigger(&self) {
        self.0.store(true, Ordering::Release);
    }
}

impl AsyncUpdater {
    pub fn new(run: impl Fn() + 'static) -> Self {
        let update = Rc::new(Update {
            pending: Arc::default(),
            run: Box::new(run),
        });
        UPDATES.with_borrow_mut(|updates| updates.push(Rc::downgrade(&update)));
        Self { update }
    }

    pub fn trigger(&self) -> AsyncTrigger {
        AsyncTrigger(Arc::clone(&self.update.pending))
    }

    /// Forgets a request that has not been answered yet.
    pub fn cancel(&self) {
        self.update.pending.store(false, Ordering::Release);
    }
}

/// Calls a function on the message thread again and again until dropped.
///
/// A busy message thread skips calls instead of catching up. Intervals under about 15
/// milliseconds need a [`crate::HighResolutionTimer`].
pub struct Timer {
    timer: Rc<Scheduled>,
}

impl std::fmt::Debug for Timer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Timer")
            .field("interval", &self.timer.interval)
            .finish_non_exhaustive()
    }
}

impl Timer {
    /// Starts a timer. Call this on the message thread.
    pub fn start(interval: Duration, run: impl Fn() + 'static) -> Self {
        let timer = Rc::new(Scheduled {
            interval,
            due: Cell::new(Instant::now() + interval),
            run: Box::new(run),
        });
        TIMERS.with_borrow_mut(|timers| timers.push(Rc::downgrade(&timer)));
        Self { timer }
    }
}

type Listeners = Rc<RefCell<Vec<Weak<dyn Fn()>>>>;

/// Tells any number of listeners that something changed, once for each burst of changes.
#[derive(Debug)]
pub struct ChangeBroadcaster {
    updater: AsyncUpdater,
    listeners: Listeners,
}

/// Keeps a listener active until it is dropped.
#[must_use = "the listener stops as soon as this is dropped"]
pub struct ChangeListener {
    _run: Rc<dyn Fn()>,
}

impl std::fmt::Debug for ChangeListener {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ChangeListener")
            .finish_non_exhaustive()
    }
}

impl Default for ChangeBroadcaster {
    fn default() -> Self {
        Self::new()
    }
}

impl ChangeBroadcaster {
    pub fn new() -> Self {
        let listeners = Listeners::default();
        let targets = Rc::clone(&listeners);
        let updater = AsyncUpdater::new(move || {
            for listener in live(&targets) {
                if let Some(listener) = listener.upgrade() {
                    listener();
                }
            }
        });
        Self { updater, listeners }
    }

    pub fn listen(&self, run: impl Fn() + 'static) -> ChangeListener {
        let run: Rc<dyn Fn()> = Rc::new(run);
        self.listeners.borrow_mut().push(Rc::downgrade(&run));
        ChangeListener { _run: run }
    }

    /// Announces a change from any thread, including the audio thread.
    pub fn trigger(&self) -> AsyncTrigger {
        self.updater.trigger()
    }
}
