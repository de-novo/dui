//! Holds that keep a new waiting worker from starting while something goes first, such as the
//! shown screen taking in a save. A worker wanted while one is held starts when the last one is
//! released, on a thread of its own: taking and releasing a hold never waits and starts nothing.

use std::{
    sync::{Condvar, Mutex, OnceLock},
    thread,
};

/// How many holds there are, and the worker wanted meanwhile, if any.
#[derive(Debug)]
pub(super) struct Gate<Wanted> {
    holds: usize,
    wanted: Option<Wanted>,
}

impl<Wanted> Default for Gate<Wanted> {
    fn default() -> Self {
        Self {
            holds: 0,
            wanted: None,
        }
    }
}

impl<Wanted> Gate<Wanted> {
    /// The worker `wanted` back when it may start now; else it is kept for later, in place of an
    /// earlier wish.
    pub(super) fn want(&mut self, wanted: Wanted) -> Option<Wanted> {
        if self.holds == 0 {
            return Some(wanted);
        }
        self.wanted = Some(wanted);
        None
    }

    fn hold(&mut self) {
        self.holds += 1;
    }

    /// Releases one hold; whether a kept wish may start now.
    fn release(&mut self) -> bool {
        self.holds = self.holds.saturating_sub(1);
        self.holds == 0 && self.wanted.is_some()
    }

    /// The kept wish, once no hold is left.
    fn free(&mut self) -> Option<Wanted> {
        if self.holds == 0 {
            self.wanted.take()
        } else {
            None
        }
    }
}

/// The gate of the waiting worker and the starter that a release wakes.
pub(super) struct Gated<Wanted> {
    pub(super) gate: Mutex<Gate<Wanted>>,
    woken: Condvar,
    starter: OnceLock<()>,
}

impl<Wanted: Send + 'static> Gated<Wanted> {
    pub(super) const fn new() -> Self {
        Self {
            gate: Mutex::new(Gate {
                holds: 0,
                wanted: None,
            }),
            woken: Condvar::new(),
            starter: OnceLock::new(),
        }
    }

    /// Takes one hold. `start` is what starts a wish kept meanwhile, on the starter's thread.
    pub(super) fn hold(&'static self, start: fn(Wanted)) -> Hold {
        self.starter.get_or_init(|| {
            // Without its starter a kept wish only waits until the next page asks again.
            let _ = thread::Builder::new()
                .name("dui-waiting-worker".into())
                .spawn(move || self.start_freed(start));
        });
        if let Ok(mut gate) = self.gate.lock() {
            gate.hold();
        }
        Hold {
            release: Some(Box::new(move || self.release())),
        }
    }

    fn release(&self) {
        let Ok(mut gate) = self.gate.lock() else {
            return;
        };
        if gate.release() {
            self.woken.notify_one();
        }
    }

    fn start_freed(&self, start: fn(Wanted)) {
        loop {
            let Ok(gate) = self.gate.lock() else { return };
            let Ok(mut gate) = self
                .woken
                .wait_while(gate, |gate| gate.holds > 0 || gate.wanted.is_none())
            else {
                return;
            };
            let wanted = gate.free();
            drop(gate);
            if let Some(wanted) = wanted {
                start(wanted);
            }
        }
    }
}

/// While it lives, no new waiting worker starts. Released when dropped.
#[must_use = "the hold ends when it is dropped"]
pub struct Hold {
    release: Option<Box<dyn FnOnce() + Send>>,
}

impl Drop for Hold {
    fn drop(&mut self) {
        if let Some(release) = self.release.take() {
            release();
        }
    }
}

impl std::fmt::Debug for Hold {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Hold")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::mpsc::{Sender, channel},
        time::Duration,
    };

    #[test]
    fn a_wish_without_a_hold_starts_at_once() {
        let mut gate = Gate::default();
        assert_eq!(gate.want(1), Some(1));
        assert_eq!(gate.free(), None);
    }

    #[test]
    fn a_wish_under_holds_waits_for_the_last_release_and_the_latest_wish_wins() {
        let mut gate = Gate::default();
        gate.hold();
        gate.hold();
        assert_eq!(gate.want(1), None);
        assert_eq!(gate.want(2), None);
        assert!(!gate.release());
        assert_eq!(gate.free(), None);
        assert!(gate.release());
        assert_eq!(gate.free(), Some(2));
        assert_eq!(gate.free(), None);
    }

    #[test]
    fn releasing_without_a_wish_wakes_nobody() {
        let mut gate: Gate<u8> = Gate::default();
        gate.hold();
        assert!(!gate.release());
    }

    static STARTED: Mutex<Option<Sender<u8>>> = Mutex::new(None);
    static GATED: Gated<u8> = Gated::new();

    fn record(wanted: u8) {
        if let Ok(started) = STARTED.lock()
            && let Some(sender) = started.as_ref()
        {
            let _ = sender.send(wanted);
        }
    }

    #[test]
    fn the_last_dropped_hold_starts_the_kept_wish_on_another_thread() {
        let (sender, started) = channel();
        if let Ok(mut slot) = STARTED.lock() {
            *slot = Some(sender);
        }
        fn assert_send<T: Send + 'static>(_: &T) {}
        let first = GATED.hold(record);
        let second = GATED.hold(record);
        assert_send(&first);
        let kept = GATED.gate.lock().map(|mut gate| gate.want(7));
        assert!(matches!(kept, Ok(None)));
        drop(first);
        assert!(started.recv_timeout(Duration::from_millis(200)).is_err());
        drop(second);
        assert_eq!(started.recv_timeout(Duration::from_secs(5)), Ok(7));
    }
}
