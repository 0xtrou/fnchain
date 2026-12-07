//! The threads that run calls. A request thread hands the call to this pool and waits for it
//! until the call's deadline, so a call that runs too long answers `upstream_unavailable` and
//! frees its request thread. The work itself cannot be stopped; it keeps one pool thread busy
//! until it ends, and the pool has a fixed size, so runaway work cannot pile up threads.
//!
//! The pool threads live as long as the process, so each keeps its node health memory
//! (ADR-042) across calls, as the request threads did before.

use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

type Work = Box<dyn FnOnce() + Send>;

pub struct Pool {
    tx: SyncSender<(Instant, Work)>,
}

/// Why a call got no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missed {
    /// Every thread is busy and the queue is full.
    Busy,
    /// The deadline passed before the answer came.
    TimedOut,
    /// The call panicked.
    Failed,
}

impl Pool {
    /// `threads` workers and room for `queue` waiting calls.
    pub fn new(threads: usize, queue: usize) -> Pool {
        let (tx, rx) = sync_channel::<(Instant, Work)>(queue);
        let rx: Arc<Mutex<Receiver<(Instant, Work)>>> = Arc::new(Mutex::new(rx));
        for _ in 0..threads.max(1) {
            let rx = rx.clone();
            std::thread::spawn(move || {
                loop {
                    let next = match rx.lock() {
                        Ok(r) => r.recv(),
                        Err(_) => return,
                    };
                    let Ok((deadline, work)) = next else { return };
                    // Nobody waits for a call whose deadline passed in the queue.
                    if Instant::now() < deadline {
                        // A panic is caught here so the thread keeps serving.
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
                    }
                }
            });
        }
        Pool { tx }
    }

    /// Run `f` on the pool and wait for its result until `deadline`.
    pub fn run<T: Send + 'static>(
        &self,
        deadline: Instant,
        f: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, Missed> {
        let (rtx, rrx) = sync_channel::<T>(1);
        let work: Work = Box::new(move || {
            let _ = rtx.send(f());
        });
        match self.tx.try_send((deadline, work)) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {
                return Err(Missed::Busy);
            }
        }
        let wait = deadline.saturating_duration_since(Instant::now());
        rrx.recv_timeout(wait).map_err(|e| match e {
            RecvTimeoutError::Timeout => Missed::TimedOut,
            RecvTimeoutError::Disconnected => Missed::Failed,
        })
    }
}

/// The pool of this process: as many threads as request threads, and a queue of four calls per
/// thread. The first caller decides the size.
pub fn shared(threads: usize) -> &'static Pool {
    static POOL: OnceLock<Pool> = OnceLock::new();
    POOL.get_or_init(|| Pool::new(threads, threads.max(1) * 4))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_call_answers_or_times_out_and_the_pool_keeps_working() {
        let p = Pool::new(1, 4);
        let soon = || Instant::now() + Duration::from_secs(5);
        assert_eq!(p.run(soon(), || 7), Ok(7));
        let slow = p.run(Instant::now() + Duration::from_millis(50), || {
            std::thread::sleep(Duration::from_millis(300));
            1
        });
        assert_eq!(slow, Err(Missed::TimedOut));
        // The one thread is still busy with the slow call; the next one waits its turn.
        assert_eq!(p.run(soon(), || 8), Ok(8));
        let panicked = p.run(Instant::now() + Duration::from_secs(5), || -> u8 {
            panic!("boom")
        });
        assert_eq!(panicked, Err(Missed::Failed));
        assert_eq!(p.run(soon(), || 9), Ok(9));
    }

    #[test]
    fn a_full_queue_is_busy_at_once() {
        let p = Pool::new(1, 1);
        let later = Instant::now() + Duration::from_millis(400);
        let block = || std::thread::sleep(Duration::from_millis(300));
        let p = Arc::new(p);
        let a = {
            let p = p.clone();
            std::thread::spawn(move || p.run(later, block))
        };
        std::thread::sleep(Duration::from_millis(50));
        let b = {
            let p = p.clone();
            std::thread::spawn(move || p.run(later, block))
        };
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(p.run(later, || 1), Err(Missed::Busy));
        let _ = (a.join(), b.join());
    }
}
