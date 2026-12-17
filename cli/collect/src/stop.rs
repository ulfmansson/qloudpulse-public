//! Stopping `run` and `ui` when asked: SIGTERM, which `docker stop` and Kubernetes send, or SIGINT (Ctrl-C).
//!
//! In a container the client is PID 1, and Linux delivers no signal to PID 1 that it has no handler for. Without
//! one, `docker stop` and the deletion of a pod would wait out their grace period and then kill the process with
//! SIGKILL. With [`listen`]:
//!
//! - While the loop waits for its next cycle, it stops at once.
//! - While a cycle runs, the cycle finishes first, so its bundle is packed and delivered, and the loop stops after
//!   it. A pod's `terminationGracePeriodSeconds` is how long that may take before Kubernetes sends SIGKILL.
//! - A second signal ends the process at once, as a second Ctrl-C does at a terminal.
//!
//! A bundle is written to a `.partial` file and renamed once whole, so even a SIGKILL leaves no half bundle behind.

use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Whether a stop was asked, and by which signal.
pub struct Stop {
    asked: Mutex<Option<&'static str>>,
    changed: Condvar,
}

/// The process's own: what [`listen`] sets and the loops of `run` and `ui` read.
pub static STOP: Stop = Stop::new();

impl Stop {
    pub const fn new() -> Stop {
        Stop {
            asked: Mutex::new(None),
            changed: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<&'static str>> {
        self.asked.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Asks the loop to stop. True the first time, false when a stop was asked already.
    pub fn ask(&self, by: &'static str) -> bool {
        self.ask_with(by, |_| ())
    }

    /// [`Stop::ask`], with `say(first)` run before anything waiting on the stop wakes. What it logs is written before
    /// the loop can end, and with it the process: logged after the ask, the line why it stopped was sometimes lost.
    pub fn ask_with(&self, by: &'static str, say: impl FnOnce(bool)) -> bool {
        let mut asked = self.lock();
        let first = asked.is_none();
        say(first);
        if first {
            *asked = Some(by);
        }
        self.changed.notify_all();
        first
    }

    /// The signal that asked for a stop, if one did.
    pub fn asked(&self) -> Option<&'static str> {
        *self.lock()
    }

    /// Sleeps for `duration`, or less when a stop is asked meanwhile. True when a stop was asked.
    ///
    /// The time a machine is suspended may not count (it does not on macOS and Linux), so a wait for a time of day
    /// sleeps in short steps and reads the clock between them, as `run::wait_until_due` does.
    pub fn sleep(&self, duration: Duration) -> bool {
        let until = Instant::now() + duration;
        let mut asked = self.lock();
        while asked.is_none() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            asked = self
                .changed
                .wait_timeout(asked, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        true
    }

    /// Waits until a stop is asked.
    pub fn wait(&self) {
        let mut asked = self.lock();
        while asked.is_none() {
            asked = self.changed.wait(asked).unwrap_or_else(|e| e.into_inner());
        }
    }
}

impl Default for Stop {
    fn default() -> Stop {
        Stop::new()
    }
}

/// Handles SIGTERM and SIGINT from now on, for [`STOP`]: the first asks for a stop, a second ends the process at once
/// (exit status 128 + the signal's number, as a shell reports a process the signal ended). Returns once both handlers
/// are in place. Elsewhere than on Unix it does nothing, and Ctrl-C ends the process as it always has.
pub fn listen() -> anyhow::Result<()> {
    #[cfg(unix)]
    {
        use anyhow::Context as _;
        let (ready, handlers) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("signals".into())
            .spawn(move || signals(ready))
            .context("starting the signal handler")?;
        handlers
            .recv()
            .context("the signal handler stopped")?
            .context("handling SIGTERM and SIGINT")?;
    }
    Ok(())
}

#[cfg(unix)]
fn signals(ready: std::sync::mpsc::Sender<std::io::Result<()>>) {
    use std::task::Poll;
    use tokio::signal::unix::{SignalKind, signal};

    let runtime = match tokio::runtime::Builder::new_current_thread().enable_io().build() {
        Ok(r) => r,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    runtime.block_on(async move {
        let (mut term, mut int) =
            match signal(SignalKind::terminate()).and_then(|t| Ok((t, signal(SignalKind::interrupt())?))) {
                Ok(handlers) => handlers,
                Err(e) => {
                    let _ = ready.send(Err(e));
                    return;
                }
            };
        let _ = ready.send(Ok(()));
        loop {
            let (name, status) = std::future::poll_fn(|cx| {
                if term.poll_recv(cx).is_ready() {
                    Poll::Ready(("SIGTERM", 128 + 15))
                } else if int.poll_recv(cx).is_ready() {
                    Poll::Ready(("SIGINT", 128 + 2))
                } else {
                    Poll::Pending
                }
            })
            .await;
            let first = STOP.ask_with(name, |first| {
                if first {
                    crate::log::info(
                        "stopping: at once if waiting, else when the running cycle ends; a second signal stops at once",
                        &[("signal", name.to_string())],
                    );
                }
            });
            if !first {
                crate::log::warn("stopped at once: a second signal", &[("signal", name.to_string())]);
                std::process::exit(status);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn sleep_runs_its_time_when_nothing_asks() {
        let stop = Stop::new();
        let start = Instant::now();
        assert!(!stop.sleep(Duration::from_millis(30)));
        assert!(start.elapsed() >= Duration::from_millis(30));
        assert_eq!(stop.asked(), None);
    }

    #[test]
    fn a_stop_ends_the_sleep_at_once() {
        let stop = Arc::new(Stop::new());
        let asker = {
            let stop = stop.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(20));
                stop.ask("SIGTERM")
            })
        };
        let start = Instant::now();
        assert!(stop.sleep(Duration::from_secs(60)), "the stop wakes the sleeper");
        assert!(start.elapsed() < Duration::from_secs(30));
        assert!(asker.join().unwrap(), "the first ask is the first");
        assert_eq!(stop.asked(), Some("SIGTERM"));
    }

    #[test]
    fn what_the_asker_says_comes_before_a_waiter_wakes() {
        // The UI's `wait` returns as soon as it is woken, and the process ends with it; a slow `say` stands for the
        // log line. Whenever the waiter gets to wait, before or during the ask, it wakes only after the line.
        let stop = Arc::new(Stop::new());
        let order = Arc::new(Mutex::new(Vec::new()));
        let waiter = {
            let (stop, order) = (stop.clone(), order.clone());
            std::thread::spawn(move || {
                stop.wait();
                order.lock().unwrap().push("woke");
            })
        };
        std::thread::sleep(Duration::from_millis(20));
        assert!(stop.ask_with("SIGTERM", |first| {
            assert!(first, "the first ask is told it is the first");
            std::thread::sleep(Duration::from_millis(50));
            order.lock().unwrap().push("said");
        }));
        waiter.join().unwrap();
        assert_eq!(*order.lock().unwrap(), ["said", "woke"]);
    }

    #[test]
    fn once_asked_it_stays_asked() {
        let stop = Stop::new();
        assert!(stop.ask("SIGINT"));
        assert!(!stop.ask("SIGTERM"), "a second ask is not the first");
        assert!(
            !stop.ask_with("SIGTERM", |first| assert!(!first, "a second ask is told so")),
            "nor is a third"
        );
        assert_eq!(stop.asked(), Some("SIGINT"), "the first signal is the one kept");
        assert!(
            stop.sleep(Duration::from_secs(60)),
            "a sleep after the ask ends at once"
        );
        stop.wait();
    }
}
