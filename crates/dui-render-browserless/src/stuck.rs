//! A page of a running server that never comes to rest: an endless loop, or one that fills the
//! memory. It is ended from outside and reports nothing, but its worker noted what it loaded.

use crate::budget::{ProcessBudget, exceeded, resource_limit_of, tree_usage};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

/// From when on a piece of work is long. The developer may have saved again by then.
const LONG: Duration = Duration::from_secs(2);

/// The report of a page that was ended for `reason`; nothing when the end can have another cause
/// than the page: a busy machine makes a process wait.
pub(crate) fn report(reason: &str, folder: &Path) -> Option<Value> {
    let (code, message) = reason.split_once(": ")?;
    let by_the_page = matches!(resource_limit_of(reason), Some("cpu-time" | "memory"));
    by_the_page.then(|| {
        json!({
            "failure": { "code": code, "error": message },
            "served": { "inputs": loaded(folder) },
        })
    })
}

/// What a page that still computes loaded.
pub(crate) fn loaded_so_far(folder: &Path) -> Value {
    json!({ "served": { "inputs": loaded(folder) } })
}

/// What the worker in `folder` loaded so far. A line that is not whole yet is left out.
fn loaded(folder: &Path) -> Vec<Value> {
    let lines = fs::read_to_string(folder.join("execution.json.inputs")).unwrap_or_default();
    let inputs = lines.lines().map(serde_json::from_str);
    inputs.filter_map(Result::ok).collect()
}

/// What a page that stays open computes at a time: when it opens, and after each word of the
/// server. While it waits it may take as long as it likes.
pub(crate) struct Work {
    budget: ProcessBudget,
    /// The processor time of the worker when the page began; nothing while it waits.
    began: Option<Duration>,
    /// Set when the present piece of work is over; nothing when that is told already.
    over: Arc<AtomicBool>,
    is_told: bool,
}

/// What a look at a page that computes finds.
pub(crate) enum Found {
    /// It must end, for this reason.
    Excess(String),
    /// Opening or updating took long enough to check for a repair. The flag marks its end.
    Long(Arc<AtomicBool>),
}

impl Work {
    /// The work of a page that opens in a worker that just started.
    pub(crate) fn opening(budget: Duration) -> Self {
        Self {
            budget: ProcessBudget::cpu(budget),
            began: Some(Duration::ZERO),
            over: Arc::default(),
            is_told: false,
        }
    }

    pub(crate) fn begin(&mut self, worker: u32) {
        self.end();
        self.began = tree_usage(worker).map(|usage| usage.cpu);
        self.over = Arc::default();
        self.is_told = false;
    }

    pub(crate) fn end(&mut self) {
        self.began = None;
        self.over.store(true, Ordering::SeqCst);
    }

    pub(crate) fn look(&mut self, worker: u32) -> Option<Found> {
        self.sample(tree_usage(worker)?)
    }

    pub(crate) fn sample(&mut self, mut usage: crate::budget::Usage) -> Option<Found> {
        usage.cpu = usage.cpu.saturating_sub(self.began?);
        // Only what it computed counts, however long that took on a busy machine.
        if let Some(hit) = exceeded(&usage, self.budget, Duration::ZERO) {
            return Some(Found::Excess(hit.to_string()));
        }
        if self.is_told || usage.cpu < LONG {
            return None;
        }
        self.is_told = true;
        Some(Found::Long(Arc::clone(&self.over)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_end_that_the_page_caused_is_reported_with_what_it_loaded() {
        let folder = tempfile::tempdir().expect("folder");
        let line = r#"{"url":"http://localhost/a.js","destination":"script","sha256":"1"}"#;
        let noted = format!("{line}\n{{\"url\":\"http://loc");
        fs::write(folder.path().join("execution.json.inputs"), noted).expect("inputs");
        let reason = "timeout-exceeded: cpu time 9 ms exceeds the 5 ms work budget";
        let output = report(reason, folder.path()).expect("report");
        assert_eq!(output["failure"]["code"], "timeout-exceeded");
        assert_eq!(output["served"]["inputs"].as_array().map(Vec::len), Some(1));
        for other in [
            "timeout-exceeded: wall-clock backstop 9 ms reached with 5 ms cpu time",
            "execution-crashed: worker exited with 1",
            "execution-cancelled: stale hot-reload generation",
        ] {
            assert_eq!(report(other, folder.path()), None, "{other}");
        }
    }

    #[test]
    fn a_page_that_waits_has_no_limit() {
        let own = std::process::id();
        let mut work = Work::opening(Duration::from_nanos(1));
        // A test process has computed little so far.
        let found = std::iter::repeat_with(|| work.look(own)).find_map(|found| found);
        assert!(matches!(found, Some(Found::Excess(it)) if it.starts_with("timeout-exceeded")));
        work.end();
        assert!(work.look(own).is_none());
        // What the worker computed before does not count again.
        let mut work = Work::opening(Duration::from_secs(60));
        work.begin(own);
        assert!(work.began.is_some_and(|began| began > Duration::ZERO));
        assert!(work.look(own).is_none());
    }

    #[test]
    fn a_slow_opening_can_finish_after_a_single_repair_check() {
        let mut work = Work::opening(LONG * 3);
        let sample = |cpu| crate::budget::Usage { cpu, rss: None };
        assert!(work.sample(sample(LONG / 2)).is_none());
        let Some(Found::Long(over)) = work.sample(sample(LONG)) else {
            panic!("no repair check while opening");
        };
        assert!(!over.load(Ordering::SeqCst));
        assert!(work.sample(sample(LONG * 2)).is_none());
        work.end();
        assert!(over.load(Ordering::SeqCst));
        assert!(work.sample(sample(LONG * 4)).is_none());
    }

    #[test]
    fn a_long_piece_of_work_is_told_once_and_until_it_is_over() {
        let own = std::process::id();
        let mut work = Work::opening(Duration::from_secs(60));
        work.begin(own);
        assert!(work.look(own).is_none(), "what was before does not count");
        // As if all that the test process ever computes were this piece of work.
        work.began = Some(Duration::ZERO);
        let found = std::iter::repeat_with(|| {
            std::hint::black_box((0..1_000_000_u64).fold(0, u64::wrapping_add));
            work.look(own)
        });
        let Some(Found::Long(over)) = found.flatten().next() else {
            panic!("not told");
        };
        assert!(work.look(own).is_none(), "told again");
        assert!(!over.load(Ordering::SeqCst));
        work.end();
        assert!(over.load(Ordering::SeqCst));
    }
}
