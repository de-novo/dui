//! A page of a running server that never comes to rest: an endless loop, or one that fills the
//! memory. It is ended from outside and reports nothing, but its worker noted what it loaded.

use crate::budget::{ProcessBudget, exceeded, resource_limit_of, tree_usage};
use serde_json::{Value, json};
use std::{fs, path::Path, time::Duration};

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
}

impl Work {
    /// The work of a page that opens in a worker that just started.
    pub(crate) fn opening(budget: Duration) -> Self {
        Self {
            budget: ProcessBudget::cpu(budget),
            began: Some(Duration::ZERO),
        }
    }

    pub(crate) fn begin(&mut self, worker: u32) {
        self.began = tree_usage(worker).map(|usage| usage.cpu);
    }

    pub(crate) fn end(&mut self) {
        self.began = None;
    }

    /// Why the page must end, when it computed for too long.
    pub(crate) fn excess(&self, worker: u32) -> Option<String> {
        let mut usage = tree_usage(worker)?;
        usage.cpu = usage.cpu.saturating_sub(self.began?);
        // Only what it computed counts, however long that took on a busy machine.
        exceeded(&usage, self.budget, Duration::ZERO).map(|hit| hit.to_string())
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
        let reason = std::iter::repeat_with(|| work.excess(own)).find_map(|reason| reason);
        assert!(reason.is_some_and(|it| it.starts_with("timeout-exceeded")));
        work.end();
        assert_eq!(work.excess(own), None);
        // What the worker computed before does not count again.
        let mut work = Work::opening(Duration::from_secs(60));
        work.begin(own);
        assert!(work.began.is_some_and(|began| began > Duration::ZERO));
        assert_eq!(work.excess(own), None);
    }
}
