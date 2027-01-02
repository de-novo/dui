//! The cache belongs to one explicit follow command. Never trust a graph
//! file as proof, and keep the previous file on an interrupted refresh.
use super::{
    PrepareModelRequest, Reply, report,
    revision::{Check, Proof, Revision},
};
use crate::served_inputs::{ServedInput, ServedInputs};
use dui_app::explorer::{Exploration, Retained, Run};
use dui_core::source_model::ExecutionDeterminismEvidence;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    ffi::OsString,
    io::Write as _,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

const INTERVAL: Duration = Duration::from_secs(1);
pub(super) const MAX_EVIDENCE: usize = 8 * 1024 * 1024;

#[derive(Default)]
pub(in crate::cli::expand) struct Session {
    previous: Option<Previous>,
    uncached: Option<Uncached>,
    /// What the server answered for the last published graph. It stays after a pass that
    /// publishes nothing.
    answered: Vec<ServedInput>,
    /// What changed during a pass since the last graph without a failed path.
    changed: BTreeSet<ServedInput>,
}

/// The last graph whose paths all run again in the next pass.
#[derive(PartialEq)]
struct Uncached {
    digest: [u8; 32],
    revision: String,
    /// The time of the page of a running server.
    time: Option<i64>,
}

struct Previous {
    model: String,
    component: String,
    inputs: String,
    clock: ExecutionDeterminismEvidence,
    environment: Value,
    paths: Vec<Run<Proof>>,
}

pub(super) enum Start {
    Clean,
    Unchanged,
    Refresh(Retained<Proof>, ExecutionDeterminismEvidence),
}

impl Session {
    pub(super) fn start(
        &mut self,
        request: &PrepareModelRequest<'_>,
        revision: &Revision,
    ) -> Result<Start, &'static str> {
        let Some(previous) = self.previous.take() else {
            return Ok(Start::Clean);
        };
        if request.model_sha256 != Some(previous.model.as_str())
            || request.component != previous.component
            || report::input_digest(request)? != previous.inputs
            || report::environment(request, &previous.clock) != previous.environment
        {
            return Ok(Start::Clean);
        }
        let mut check = Check::new(revision);
        let valid: Vec<_> = previous
            .paths
            .iter()
            .map(|run| check.current(&run.provenance))
            .collect();
        if valid.iter().all(|ok| *ok) {
            self.previous = Some(previous);
            return Ok(Start::Unchanged);
        }
        if !valid.first().copied().unwrap_or(false) {
            return Ok(Start::Clean);
        }
        let retained = Retained::from_runs(previous.paths, valid);
        Ok(Start::Refresh(retained, previous.clock))
    }

    /// The next pass runs every path again.
    fn start_over(&mut self) {
        self.previous = None;
        self.uncached = None;
    }

    pub(super) fn note_published(&mut self, revision: &Revision, has_failed: bool) {
        self.answered = revision.answered();
        if !has_failed {
            self.changed.clear();
        }
    }

    /// Whether something changed during this pass that did not do so in one before. An answer
    /// that is another one each time says nothing about a save.
    pub(super) fn is_new_change(&mut self, changed: &[ServedInput]) -> bool {
        let known = self.changed.len();
        self.changed.extend(changed.iter().cloned());
        self.changed.len() > known
    }

    /// Whether the server refuses something that it gave for the last published graph, as while
    /// a build is being written.
    pub(super) fn misses(&self, asked: &ServedInputs) -> bool {
        let mut refused = asked.iter().filter(|(_, answer)| answer.is_none());
        refused.any(|(input, _)| {
            let mut before = self.answered.iter();
            before.any(|known| known.is_version_of(input))
        })
    }

    /// The time at which a full retry runs. At its own one it would be another result each time,
    /// although nothing changed.
    pub(super) fn time(&self) -> Option<i64> {
        self.uncached.as_ref().and_then(|last| last.time)
    }

    /// A full retry may still yield an identical report when its evidence
    /// exceeds the cache limit. Do not announce or replace that file again.
    /// After a change, the next pass searches at the time of the new document.
    pub(super) fn duplicate(
        &mut self,
        graph: &Value,
        cacheable: bool,
        time: Option<i64>,
    ) -> Result<bool, &'static str> {
        let revision = graph["revision"].as_str().unwrap_or_default();
        let last = self.uncached.take();
        if (last.as_ref()).is_some_and(|last| last.time.is_some() && last.revision != revision) {
            return Ok(true);
        }
        if cacheable {
            return Ok(false);
        }
        let mut hash = Sha256::new();
        serde_json::to_writer(&mut hash, graph).map_err(|_| "cannot identify replay")?;
        let now = Uncached {
            digest: hash.finalize().into(),
            revision: revision.to_owned(),
            time,
        };
        let is_same = last.as_ref() == Some(&now);
        self.uncached = Some(now);
        Ok(is_same)
    }

    pub(super) fn remember(
        &mut self,
        graph: &Value,
        clock: ExecutionDeterminismEvidence,
        exploration: Exploration<Proof>,
    ) {
        self.previous = Some(Previous {
            model: graph["sourceModelSha256"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            component: graph["component"].as_str().unwrap_or_default().to_owned(),
            inputs: graph["inputsSha256"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            environment: graph["environment"].clone(),
            paths: exploration.runs,
            clock,
        });
    }
}

/// Stop an obsolete worker as soon as a known disk input changes. Server
/// answers and newly discovered dependencies are checked again at commit.
pub(super) fn guarded<T>(
    cancel: &AtomicBool,
    current: impl Fn() -> bool + Send,
    run: impl FnOnce() -> T,
) -> Result<T, &'static str> {
    std::thread::scope(|scope| {
        let (finished, waiting) = mpsc::channel::<()>();
        let watch = scope.spawn(move || {
            while let Err(mpsc::RecvTimeoutError::Timeout) =
                waiting.recv_timeout(Duration::from_millis(350))
            {
                if !current() {
                    cancel.store(true, Ordering::Release);
                    return false;
                }
            }
            true
        });
        let result = run();
        drop(finished);
        if watch.join().unwrap_or(false) {
            Ok(result)
        } else {
            Err("exploration-stale: cancelled after an input changed during replay")
        }
    })
}

/// Each pass reads the model, archive and selected inputs again. Serializing
/// replacement and rechecking at commit avoids out-of-order publication.
pub(in crate::cli::expand) fn watch(tail: &[OsString], language: Option<String>) -> Reply {
    let mut session = Session::default();
    let mut published = 0usize;
    let mut last_error = None;
    loop {
        let (path, args) = super::super::ExpandArguments::parse(tail)?;
        if !args.out.is_some_and(|path| path.is_file()) {
            session = Session::default();
        }
        let event = match super::super::expand_once(
            path,
            args,
            || language.clone(),
            Some(&mut session),
        ) {
            Ok(value) if value["status"] == "unchanged" => None,
            Ok(mut value) => {
                published += 1;
                value["number"] = json!(published);
                last_error = None;
                Some(value)
            }
            Err(err) if err.0 == 2 && published == 0 => return Err(err),
            Err((_, error)) => {
                // Failure or a refused input can hide changes beyond the old
                // dependency set. The repair always starts from a fresh page.
                session.start_over();
                if last_error.as_ref() == Some(&error) {
                    None
                } else {
                    last_error = Some(error.clone());
                    Some(json!({"status":"waiting","published":published,"reason":error["reason"]}))
                }
            }
        };
        if let Some(event) = event {
            let mut out = std::io::stdout().lock();
            if writeln!(out, "{event}").and_then(|_| out.flush()).is_err() {
                return Ok(json!({"status":"ended","results":published}));
            }
        }
        std::thread::sleep(INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changing_an_input_cancels_in_flight_work_and_discards_the_result() {
        let cancel = AtomicBool::new(false);
        let (send, received) = mpsc::channel();
        let result = guarded(
            &cancel,
            move || {
                let _ = send.send(());
                false
            },
            || {
                received
                    .recv_timeout(Duration::from_secs(10))
                    .expect("revision check");
                "obsolete"
            },
        );
        assert!(cancel.load(Ordering::Acquire));
        assert!(result.is_err());
    }

    #[test]
    fn an_uncacheable_graph_is_published_once_and_rechecked_after_an_edit() {
        let mut session = Session::default();
        let graph = json!({"version":1});
        assert_eq!(session.duplicate(&graph, false, None), Ok(false));
        assert_eq!(session.duplicate(&graph, false, None), Ok(true));
        let edited = json!({"version":2});
        assert_eq!(session.duplicate(&edited, false, None), Ok(false));
        assert_eq!(session.duplicate(&graph, true, None), Ok(false));
        assert!(session.uncached.is_none());
    }

    #[test]
    fn a_retry_keeps_its_time_until_something_changed() {
        let mut session = Session::default();
        let [first, edited] = ["a", "b"].map(|revision| json!({"revision": revision}));
        assert_eq!(session.time(), None);
        assert_eq!(session.duplicate(&first, false, Some(1)), Ok(false));
        assert_eq!(session.time(), Some(1));
        assert_eq!(session.duplicate(&first, false, Some(1)), Ok(true));
        assert_eq!(session.time(), Some(1));
        // This one ran at the old time. The next one has its own.
        assert_eq!(session.duplicate(&edited, true, Some(1)), Ok(true));
        assert_eq!(session.time(), None);
        assert_eq!(session.duplicate(&edited, true, Some(2)), Ok(false));
    }
}
