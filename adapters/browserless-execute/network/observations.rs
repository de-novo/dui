//! One document's network observations. The host owns request identity,
//! stream callbacks, digest computation and the append-only recovery file.
use std::{collections::BTreeMap, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Answered,
    Failed,
    Pending,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub outcome: Outcome,
    pub source: &'static str,
    pub ledger_index: Option<usize>,
    pub http_status: Option<u16>,
}

#[derive(Default)]
pub struct Replay(Vec<Request>);

impl Replay {
    /// Pass the live ledger's length before each push, including entries
    /// outside the replay feed. Pending positions change when a request aborts.
    pub fn observe(
        &mut self,
        kind: &str,
        outcome: Outcome,
        source: Option<&str>,
        length: usize,
        status: Option<u16>,
    ) {
        if !matches!(kind, "fetch" | "XMLHttpRequest") {
            return;
        }
        let source = match source {
            Some("declared") => "declared",
            Some("state") => "state",
            Some("local-file") => "local-file",
            _ => "other",
        };
        self.0.push(Request {
            outcome,
            source,
            ledger_index: (outcome != Outcome::Pending).then_some(length),
            http_status: if outcome == Outcome::Answered {
                status
            } else {
                None
            },
        });
    }
    pub fn snapshot(&self) -> Vec<Request> {
        self.0.clone()
    }
    pub fn advance(&mut self) {
        self.0.clear();
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Abort<Id> {
    Reject(Id),
    KeepLatest { forget: Option<Id> },
}

#[derive(Default)]
pub struct DeferredAborts<Id>(BTreeMap<(String, String, String), Id>);

impl<Id: Copy + Eq> DeferredAborts<Id> {
    /// Id is an opaque identity supplied by the realm. The host removes
    /// only its last identical entry, never another request to the same URL.
    pub fn abort(
        &mut self,
        deferred: bool,
        id: Id,
        kind: &str,
        method: Option<&str>,
        url: &str,
    ) -> Abort<Id> {
        if !deferred {
            return Abort::Reject(id);
        }
        let key = (
            kind.to_owned(),
            method.unwrap_or_default().to_owned(),
            url.to_owned(),
        );
        let earlier = self.0.insert(key, id);
        Abort::KeepLatest {
            forget: earlier.filter(|previous| *previous != id),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServedInput {
    pub destination: Rc<str>,
    pub url: Rc<str>,
    pub sha256: Option<Rc<str>>,
}

/// Replacing an answer moves it to the end. Keep one live record per
/// (destination, URL), even when followed pages receive many thousands of saves.
#[derive(Default)]
pub struct ServedInputs {
    positions: BTreeMap<(Rc<str>, Rc<str>), u64>,
    ordered: BTreeMap<u64, ServedInput>,
    next: u64,
}

impl ServedInputs {
    /// The returned observation is also appended to the recovery file on
    /// every answer, including repeated digests and refusals.
    pub fn note(&mut self, destination: &str, url: &str, digest: Option<&str>) -> ServedInput {
        let input = ServedInput {
            destination: destination.into(),
            url: url.into(),
            sha256: digest.map(Into::into),
        };
        let key = (input.destination.clone(), input.url.clone());
        if let Some(old) = self.positions.insert(key, self.next) {
            self.ordered.remove(&old);
        }
        self.ordered.insert(self.next, input.clone());
        self.next += 1;
        input
    }
    pub fn snapshot(&self) -> Vec<ServedInput> {
        self.ordered.values().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_ledgers_preserve_append_order_and_original_positions() {
        let mut replay = Replay::default();
        replay.observe("img", Outcome::Answered, None, 0, Some(200));
        replay.observe("fetch", Outcome::Pending, None, 17, Some(500));
        replay.observe(
            "XMLHttpRequest",
            Outcome::Answered,
            Some("declared"),
            1,
            Some(404),
        );
        replay.observe("fetch", Outcome::Failed, Some("state"), 0, Some(401));
        replay.observe("fetch", Outcome::Answered, Some("local-file"), 2, None);
        replay.observe(
            "fetch",
            Outcome::Answered,
            Some("remote-resource"),
            3,
            Some(200),
        );
        let rows = replay.snapshot();
        assert_eq!(
            rows.iter()
                .map(|r| (r.outcome, r.source, r.ledger_index, r.http_status))
                .collect::<Vec<_>>(),
            [
                (Outcome::Pending, "other", None, None),
                (Outcome::Answered, "declared", Some(1), Some(404)),
                (Outcome::Failed, "state", Some(0), None),
                (Outcome::Answered, "local-file", Some(2), None),
                (Outcome::Answered, "other", Some(3), Some(200)),
            ]
        );
        assert_eq!(rows, replay.snapshot());
        replay.advance();
        assert!(replay.snapshot().is_empty());
        assert_eq!(rows.len(), 5);
    }

    #[test]
    fn late_aborts_forget_only_the_previous_identity_in_the_same_group() {
        let mut deferred = DeferredAborts::default();
        let keep = Abort::KeepLatest { forget: None };
        for (id, kind, method, url) in [
            (1, "fetch", Some("GET"), "/a"),
            (2, "fetch", Some("POST"), "/a"),
            (3, "XMLHttpRequest", Some("GET"), "/a"),
            (4, "fetch", Some("GET"), "/b"),
            (5, "fetch", None, "/a"),
            (1, "fetch", Some("GET"), "/a"),
        ] {
            assert_eq!(deferred.abort(true, id, kind, method, url), keep);
        }
        assert_eq!(
            deferred.abort(false, 6, "fetch", Some("GET"), "/a"),
            Abort::Reject(6)
        );
        assert_eq!(
            deferred.abort(true, 7, "fetch", Some("GET"), "/a"),
            Abort::KeepLatest { forget: Some(1) }
        );
        assert_eq!(
            deferred.abort(true, 8, "fetch", Some(""), "/a"),
            Abort::KeepLatest { forget: Some(5) }
        );
        assert_eq!(deferred.0.len(), 5);
    }

    #[test]
    fn latest_answer_moves_to_end_without_rewriting_prior_snapshots() {
        let mut inputs = ServedInputs::default();
        let first = inputs.note("script", "/a", Some("first"));
        let style = inputs.note("style", "/a", Some("style"));
        let second = inputs.note("script", "/b", Some("second"));
        let initial = inputs.snapshot();
        let refusal = inputs.note("script", "/a", None);
        assert_eq!(initial, [first, style.clone(), second.clone()]);
        assert_eq!(
            inputs.snapshot(),
            [style.clone(), second.clone(), refusal.clone()]
        );
        assert_eq!(inputs.note("style", "/a", Some("style")), style);
        assert_eq!(inputs.snapshot(), [second, refusal, style]);
    }

    #[test]
    fn repeated_saves_do_not_accumulate_history() {
        let mut inputs = ServedInputs::default();
        for i in 0..10_000 {
            inputs.note("script", "/main.js", Some(&i.to_string()));
        }
        assert_eq!(inputs.positions.len(), 1);
        assert_eq!(inputs.ordered.len(), 1);
        assert_eq!(inputs.snapshot()[0].sha256.as_deref(), Some("9999"));
    }
}
