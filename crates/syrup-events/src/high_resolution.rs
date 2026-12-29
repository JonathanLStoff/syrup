use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle, ThreadId};
use std::time::{Duration, Instant};

use syrup_core::threads::{Priority, spawn};

const LONGEST_SLEEP: Duration = Duration::from_millis(2);

struct Job {
    interval: Duration,
    stopped: AtomicBool,
    run: Mutex<Box<dyn FnMut() + Send>>,
}

#[derive(Default)]
struct Shared {
    jobs: Vec<(Arc<Job>, Instant)>,
    running: bool,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    jobs: Vec::new(),
    running: false,
});
static SHARED_THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs a job if it is due, and returns when it is due next.
fn step(job: &Job, due: Instant) -> Instant {
    let now = Instant::now();
    if now < due {
        return due;
    }
    let mut run = lock(&job.run);
    if !job.stopped.load(Ordering::Acquire) {
        crate::manager::contain(&mut *run);
    }
    (due + job.interval).max(now)
}

fn run_shared() {
    loop {
        let jobs = {
            let mut shared = lock(&SHARED);
            shared
                .jobs
                .retain(|(job, _)| !job.stopped.load(Ordering::Acquire));
            if shared.jobs.is_empty() {
                shared.running = false;
                return;
            }
            shared.jobs.clone()
        };
        let mut next = Instant::now() + LONGEST_SLEEP;
        for (job, due) in jobs {
            let due = step(&job, due);
            next = next.min(due);
            let mut shared = lock(&SHARED);
            if let Some(entry) = shared
                .jobs
                .iter_mut()
                .find(|(other, _)| Arc::ptr_eq(other, &job))
            {
                entry.1 = due;
            }
        }
        thread::sleep(next.saturating_duration_since(Instant::now()));
    }
}

/// Calls a function on a background thread at steady times until dropped.
///
/// All of these timers in one binary share a thread, so keep the functions short. A call that
/// comes late is not made up for.
pub struct HighResolutionTimer {
    job: Arc<Job>,
    own_thread: Option<JoinHandle<()>>,
    thread: Option<ThreadId>,
}

impl std::fmt::Debug for HighResolutionTimer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HighResolutionTimer")
            .field("interval", &self.job.interval)
            .finish_non_exhaustive()
    }
}

impl HighResolutionTimer {
    fn job(interval: Duration, run: impl FnMut() + Send + 'static) -> Arc<Job> {
        Arc::new(Job {
            interval: interval.max(Duration::from_micros(100)),
            stopped: AtomicBool::new(false),
            run: Mutex::new(Box::new(run)),
        })
    }

    /// Starts a timer on the shared thread. Intervals below 0.1 milliseconds are raised to it.
    pub fn start(interval: Duration, run: impl FnMut() + Send + 'static) -> io::Result<Self> {
        let job = Self::job(interval, run);
        let mut thread = lock(&SHARED_THREAD);
        let start_thread = {
            let mut shared = lock(&SHARED);
            shared
                .jobs
                .push((Arc::clone(&job), Instant::now() + job.interval));
            !std::mem::replace(&mut shared.running, true)
        };
        if start_thread {
            if let Some(finished) = thread.take() {
                let _ = finished.join();
            }
            match spawn("syrup-timers", Priority::High, run_shared) {
                Ok(started) => *thread = Some(started),
                Err(error) => {
                    let mut shared = lock(&SHARED);
                    shared.running = false;
                    shared.jobs.clear();
                    return Err(error);
                }
            }
        }
        let thread = thread.as_ref().map(|thread| thread.thread().id());
        Ok(Self {
            job,
            own_thread: None,
            thread,
        })
    }

    /// Starts a timer on a thread of its own, for work that must not wait for other timers.
    pub fn start_alone(interval: Duration, run: impl FnMut() + Send + 'static) -> io::Result<Self> {
        let job = Self::job(interval, run);
        let target = Arc::clone(&job);
        let own_thread = spawn("syrup-timer", Priority::High, move || {
            let mut due = Instant::now() + target.interval;
            while !target.stopped.load(Ordering::Acquire) {
                due = step(&target, due);
                let left = due.saturating_duration_since(Instant::now());
                thread::sleep(left.min(LONGEST_SLEEP));
            }
        })?;
        Ok(Self {
            job,
            thread: Some(own_thread.thread().id()),
            own_thread: Some(own_thread),
        })
    }
}

impl Drop for HighResolutionTimer {
    /// Waits for a running call to end, unless the call itself drops the timer.
    fn drop(&mut self) {
        self.job.stopped.store(true, Ordering::Release);
        if self.thread == Some(thread::current().id()) {
            return;
        }
        if let Some(thread) = self.own_thread.take() {
            let _ = thread.join();
            return;
        }
        drop(lock(&self.job.run));
        let mut thread = lock(&SHARED_THREAD);
        let is_last = {
            let shared = lock(&SHARED);
            shared
                .jobs
                .iter()
                .all(|(job, _)| job.stopped.load(Ordering::Acquire))
        };
        if is_last {
            if let Some(thread) = thread.take() {
                let _ = thread.join();
            }
        }
    }
}
