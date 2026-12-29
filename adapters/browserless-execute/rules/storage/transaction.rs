//! A transaction's pending count and the effects of one host callback.
//! JavaScript dispatches events only after committing the returned state.
use super::utf16;
use std::cell::Cell;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Step {
    pending: f64,
    completed: bool,
    aborted: bool,
    check: bool,
}

impl Step {
    fn apply(mut self, event: &str) -> Self {
        match event {
            "request" => self.pending += 1.,
            "settled" => {
                self.pending -= 1.;
                // A success handler can enqueue another request before this check runs.
                self.check = self.pending <= 0.;
            }
            _ if self.completed || self.aborted => {}
            "initial" => self.completed = self.pending == 0.,
            "idle" => self.completed = self.pending <= 0.,
            "commit" => self.completed = true,
            "abort" => self.aborted = true,
            _ => {}
        }
        self
    }
}

// The host copies these four numbers before any listener can reenter.
thread_local! {
    static RESULT: Cell<[f64; 4]> = const { Cell::new([0.; 4]) };
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_idb_transaction(pending: f64, completed: bool, aborted: bool) -> *const f64 {
    let next = utf16::read(|event| {
        Step {
            pending,
            completed,
            aborted,
            check: false,
        }
        .apply(&String::from_utf16_lossy(event))
    });
    RESULT.with(|out| {
        out.set([
            next.pending,
            next.completed.into(),
            next.aborted.into(),
            next.check.into(),
        ]);
        out.as_ptr().cast()
    })
}

/// Resolve the default version without coercing an omitted argument to NaN.
#[unsafe(no_mangle)]
pub extern "C" fn dui_idb_version(
    exists: bool,
    current: f64,
    supplied: bool,
    requested: f64,
) -> f64 {
    if supplied {
        requested
    } else if exists {
        current
    } else {
        1.
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_idb_upgrade(exists: bool, current: f64, target: f64) -> bool {
    !exists || target > current
}

/// Ask for live properties lazily. Each observation can run user code.
/// 0 = DataError, 1 = supplied key, 2 = read path, 3 = path key,
/// 4 = read autoIncrement, 5 = allocate the next key.
#[unsafe(no_mangle)]
pub extern "C" fn dui_idb_key_action(observation: u32, available: bool) -> u32 {
    match (observation, available) {
        (0, true) => 1,
        (0, false) => 2,
        (2, true) => 3,
        (2, false) => 4,
        (4, true) => 5,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn step(state: Step, event: &str) -> Step {
        utf16::write(event);
        dui_idb_transaction(state.pending, state.completed, state.aborted);
        let [pending, done, abort, check] = RESULT.get();
        Step {
            pending,
            completed: done != 0.,
            aborted: abort != 0.,
            check: check != 0.,
        }
    }
    #[test]
    fn idle_rechecks_after_listeners_and_new_requests() {
        let empty = Step::default();
        assert!(step(empty, "initial").completed);
        let first = step(empty, "request");
        assert!(!step(first, "initial").completed);
        let nested = step(first, "request");
        assert_eq!(step(nested, "settled"), first);
        let waiting = step(first, "settled");
        assert!(waiting.check && !waiting.completed);
        assert_eq!(step(step(waiting, "request"), "idle"), first);
        assert!(step(waiting, "idle").completed);
    }
    #[test]
    fn commit_and_abort_are_terminal_even_with_queued_work() {
        let busy = step(Step::default(), "request");
        for event in ["commit", "abort"] {
            let terminal = step(busy, event);
            assert_eq!(terminal.aborted, event == "abort");
            assert_eq!(terminal.completed, event == "commit");
            for again in ["abort", "commit", "idle", "initial"] {
                assert_eq!(step(terminal, again), terminal);
            }
            let idle = step(step(terminal, "settled"), "idle");
            assert_eq!(
                (idle.completed, idle.aborted),
                (terminal.completed, terminal.aborted)
            );
        }
    }
    #[test]
    fn version_and_key_precedence() {
        assert_eq!(dui_idb_version(false, 0., false, f64::NAN), 1.);
        assert_eq!(dui_idb_version(true, 3., false, 0.), 3.);
        assert!(dui_idb_upgrade(false, 0., 0.));
        for n in [1., 3., 4., f64::NAN] {
            let target = dui_idb_version(true, 3., true, n);
            assert_eq!(target.to_bits(), n.to_bits());
            assert_eq!(dui_idb_upgrade(true, 3., target), n > 3.);
        }
        assert_eq!(dui_idb_key_action(0, true), 1);
        assert_eq!(dui_idb_key_action(0, false), 2);
        assert_eq!(dui_idb_key_action(2, true), 3);
        assert_eq!(dui_idb_key_action(2, false), 4);
        assert_eq!(dui_idb_key_action(4, true), 5);
        assert_eq!(dui_idb_key_action(4, false), 0);
    }
}
