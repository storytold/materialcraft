use std::sync::atomic::{AtomicUsize, Ordering};

/// Tracks reads of results or memory use from the graphics device. An app waits for this work for a limited time before
/// it exits to give reads time to finish before unloading the graphics driver.
pub static READBACKS: ReadbackThreads = ReadbackThreads::new();

/// Counts running readback threads.
pub struct ReadbackThreads {
    running: AtomicUsize,
}

/// One running readback; dropping it reports the end.
struct Running(&'static ReadbackThreads);

impl ReadbackThreads {
    const fn new() -> Self {
        Self { running: AtomicUsize::new(0) }
    }

    /// Runs `work` on a new thread called `name` that [`ReadbackThreads::idle`] counts until it ends.
    pub fn spawn(&'static self, name: &'static str, work: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
        self.running.fetch_add(1, Ordering::Relaxed);
        let running = Running(self);
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let _running = running;
                work();
            })
            .map(drop)
    }

    /// True once the work of the last read ends, which can be just before its thread ends.
    pub fn idle(&self) -> bool {
        self.running.load(Ordering::Acquire) == 0
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.running.fetch_sub(1, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    #[test]
    fn the_threads_are_idle_once_the_last_readback_ends() {
        static THREADS: ReadbackThreads = ReadbackThreads::new();
        const HANG_LIMIT: Duration = Duration::from_secs(60);

        let (release, held) = mpsc::channel::<()>();
        let read = move || {
            let _ = held.recv();
        };
        THREADS.spawn("held", read).unwrap();
        assert!(!THREADS.idle());

        drop(release);
        let start = Instant::now();
        while !THREADS.idle() {
            assert!(start.elapsed() < HANG_LIMIT, "the ended readback still counts");
            std::thread::yield_now();
        }
    }
}
