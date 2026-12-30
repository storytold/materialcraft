//! The app's background threads that may use the graphics device. The app waits for them for a limited time when it
//! exits.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::{Builder, JoinHandle};
use std::time::{Duration, Instant};

/// How long leaving the app waits for running threads in all. A graphics driver call that hangs must not keep the app
/// open.
const EXIT_WAIT: Duration = Duration::from_secs(3);

/// Cancels the work of `app` that uses the graphics device and waits for its threads to end, up to [`EXIT_WAIT`] after
/// the first call. A thread that takes longer keeps running.
pub(crate) fn finish_graphics_work(app: &mut crate::MaterialCraftApp) {
    app.cooker.stop();
    app.view3d.cancel_frame();
    app.workers.finish();
    if !app.workers.wait_for(|| materialcraft_engine::nodes::atomic::READBACKS.idle()) {
        log::warn!("a graphics device read is still running at exit");
    }
}

/// Running worker threads. Dropping it waits for them as [`WorkerThreads::finish`] does, so a graphics driver is not
/// unloaded under a worker that still uses it, unless the worker outlasts [`EXIT_WAIT`].
pub(crate) struct WorkerThreads {
    running: Mutex<Vec<JoinHandle<()>>>,
    closing: Arc<AtomicBool>,
    /// When the app stops waiting. The first wait sets it for all of them.
    deadline: OnceLock<Instant>,
    now: fn() -> Instant,
    sleep: fn(Duration),
}

impl Default for WorkerThreads {
    fn default() -> Self {
        Self::with_clock(Instant::now, std::thread::sleep)
    }
}

impl WorkerThreads {
    fn with_clock(now: fn() -> Instant, sleep: fn(Duration)) -> Self {
        Self { running: Mutex::default(), closing: Arc::default(), deadline: OnceLock::new(), now, sleep }
    }

    /// Runs `work` on a new thread called `name` and keeps its handle until it ends.
    pub(crate) fn spawn(&self, name: &str, work: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
        let worker = Builder::new().name(name.into()).spawn(work)?;
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        running.retain(|worker| !worker.is_finished());
        running.push(worker);
        Ok(())
    }

    /// Set once the app waits for its workers, for work without a cancel flag of its own.
    pub(crate) fn closing(&self) -> Arc<AtomicBool> {
        self.closing.clone()
    }

    /// Waits for the running workers to end, up to the deadline all waits share. The others keep running unattended.
    /// Cancel their work first.
    pub(crate) fn finish(&self) {
        self.closing.store(true, Ordering::Relaxed);
        let workers = std::mem::take(&mut *self.running.lock().unwrap_or_else(PoisonError::into_inner));
        for worker in workers {
            if self.wait_for(|| worker.is_finished()) {
                // A panic in a worker was reported when its result channel closed
                let _ = worker.join();
            } else {
                log::warn!("the worker `{}` is still running at exit", worker.thread().name().unwrap_or_default());
            }
        }
    }

    /// Whether `ended` holds before the deadline, which is [`EXIT_WAIT`] after the first wait began.
    fn wait_for(&self, ended: impl Fn() -> bool) -> bool {
        const POLL_INTERVAL: Duration = Duration::from_millis(1);

        let deadline = *self.deadline.get_or_init(|| (self.now)() + EXIT_WAIT);
        while !ended() {
            if (self.now)() >= deadline {
                return false;
            }

            (self.sleep)(POLL_INTERVAL);
        }
        true
    }
}

impl Drop for WorkerThreads {
    fn drop(&mut self) {
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::mpsc;

    #[test]
    fn dropping_the_workers_tells_a_running_one_and_waits_for_it() {
        let workers = WorkerThreads::default();
        let (closing, ended) = (workers.closing(), Arc::new(AtomicBool::new(false)));
        let flag = ended.clone();
        let work = move || {
            while !closing.load(Ordering::Relaxed) {
                std::thread::yield_now();
            }
            flag.store(true, Ordering::Relaxed);
        };
        workers.spawn("held", work).unwrap();

        drop(workers);
        assert!(ended.load(Ordering::Relaxed));
    }

    /// The exit callback and drop share one wait limit. A drawing error can unwind straight to drop.
    #[test]
    fn threads_that_hang_hold_the_whole_exit_for_one_limit() {
        thread_local! {
            static START: Instant = Instant::now();
            static WAITED: Cell<Duration> = const { Cell::new(Duration::ZERO) };
        }

        for (case, hung_worker, hung_read, on_exit) in [
            ("worker only", true, false, true),
            ("read only", false, true, true),
            ("worker and read", true, true, true),
            ("read on drop alone", false, true, false),
        ] {
            let mut app = crate::MaterialCraftApp::headless(materialcraft_engine::new_session(), crate::UiState::default());
            app.workers = Arc::new(WorkerThreads::with_clock(|| START.with(|start| *start) + WAITED.get(), |pause| WAITED.set(WAITED.get() + pause)));
            let hold = || {
                let (release, held) = mpsc::channel::<()>();
                (release, move || {
                    let _ = held.recv();
                })
            };
            let (release_worker, worker) = hold();
            let (release_read, read) = hold();
            if hung_worker {
                app.workers.spawn("worker", worker).unwrap();
            }
            if hung_read {
                materialcraft_engine::nodes::atomic::READBACKS.spawn("read", read).unwrap();
            }

            let mut app = crate::display_recovery_app::DisplayRecoveryApp::new(app);
            WAITED.set(Duration::ZERO);
            if on_exit {
                eframe::App::on_exit(&mut app);
            }
            drop(app);
            let waited = WAITED.get();
            drop((release_worker, release_read));

            assert_eq!(waited, EXIT_WAIT, "{case}");
        }
    }
}
