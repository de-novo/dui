//! Offline acceptance matrix for #1041. The workflow always compares afresh.
use serde_json::{Value, json};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
struct Pair<'a> {
    number: u64,
    base_ref: &'a str,
    base: &'a str,
    head: &'a str,
    verifier: &'a str,
}
impl Pair<'_> {
    fn valid(&self) -> bool {
        self.number > 0
            && !self.base_ref.is_empty()
            && [self.base, self.head, self.verifier]
                .iter()
                .all(|id| id.len() == 40 && id.bytes().all(|c| matches!(c,b'0'..=b'9'|b'a'..=b'f')))
    }
}
#[derive(Clone, Copy)]
struct Prior<'a> {
    pair: Pair<'a>,
    trusted: bool,
    superseded: bool,
    status: &'a str,
}
#[derive(Debug, Eq, PartialEq)]
enum Decision<'a> {
    Compare(String),
    Block(&'static str),
    Reuse(Pair<'a>),
}
use Decision::*;

fn metadata(event: &Value) -> Result<Vec<&str>, String> {
    match event["action"].as_str() {
        Some("edited") => (),
        Some(action @ ("opened" | "reopened" | "synchronize")) => {
            return Err(format!("event-action:{action}"));
        }
        _ => return Err("unexpected-action".into()),
    }
    let changes = event["changes"]
        .as_object()
        .ok_or("missing-or-invalid-changes")?;
    if changes.is_empty() {
        return Err("empty-changes".into());
    }
    if !event["changes"]["base"].is_null() {
        return Err("base-retarget".into());
    }
    let mut fields = vec![];
    for (key, value) in changes {
        if !matches!(key.as_str(), "title" | "body") {
            return Err(format!("unknown-change-field:{key}"));
        }
        if !value.is_null() {
            fields.push(key.as_str())
        }
    }
    if fields.is_empty() {
        return Err("uncertain-metadata-changes".into());
    }
    fields.sort_unstable();
    Ok(fields)
}

fn decide<'a>(
    event: &Value,
    current: Option<Pair<'a>>,
    atomic: bool,
    prior: Option<Prior<'a>>,
) -> Decision<'a> {
    let Some(pair) = current.filter(Pair::valid) else {
        return Block("missing-comparison-inputs");
    };
    if let Err(reason) = metadata(event) {
        return Compare(reason);
    }
    if !atomic {
        return Compare("no-atomic-trusted-verdict-store".into());
    }
    let Some(old) = prior else {
        return Compare("no-prior-verdict".into());
    };
    if !old.trusted {
        return Compare("untrusted-or-incomplete-provenance".into());
    }
    if old.superseded {
        return Compare("superseding-attempt-exists".into());
    }
    if pair != old.pair {
        return Compare("comparison-inputs-changed".into());
    }
    match old.status {
        "queued" | "pending" | "in_progress" => Block("prior-attempt-active"),
        "success" => Reuse(pair),
        status => Compare(format!("prior-attempt-{status}")),
    }
}
const PAIR: Pair = Pair {
    number: 1041,
    base_ref: "main",
    base: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    head: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    verifier: "cccccccccccccccccccccccccccccccccccccccc",
};
const PASS: Prior = Prior {
    pair: PAIR,
    status: "success",
    trusted: true,
    superseded: false,
};
fn edit(changes: Value) -> Value {
    json!({"action":"edited","changes":changes})
}

#[test]
fn always_compare_new_events_and_retargets() {
    for action in ["opened", "reopened", "synchronize"] {
        assert_eq!(
            decide(&json!({"action":action}), Some(PAIR), true, Some(PASS)),
            Compare(format!("event-action:{action}"))
        );
    }
    for changes in [
        json!({"base":{"sha":{"from":PAIR.base}}}),
        json!({"base":{"ref":{"from":"dev"}},"title":{},"body":{}}),
    ] {
        assert_eq!(
            decide(&edit(changes), Some(PAIR), true, Some(PASS)),
            Compare("base-retarget".into())
        );
    }
}
#[test]
fn metadata_requires_atomic_current_proof() {
    for (changes, fields) in [
        (json!({"title":{}}), vec!["title"]),
        (json!({"body":{}}), vec!["body"]),
        (json!({"title":{},"body":{}}), vec!["body", "title"]),
    ] {
        let event = edit(changes);
        assert_eq!(metadata(&event), Ok(fields));
        assert_eq!(decide(&event, Some(PAIR), true, Some(PASS)), Reuse(PAIR));
        assert_eq!(
            decide(&event, Some(PAIR), false, Some(PASS)),
            Compare("no-atomic-trusted-verdict-store".into())
        );
    }
}
#[test]
fn every_input_is_bound() {
    let event = edit(json!({"body":{}}));
    for changed in [
        Pair {
            base: PAIR.head,
            ..PAIR
        },
        Pair {
            head: PAIR.base,
            ..PAIR
        },
        Pair {
            verifier: PAIR.head,
            ..PAIR
        },
        Pair {
            number: 1042,
            ..PAIR
        },
        Pair {
            base_ref: "dev",
            ..PAIR
        },
    ] {
        assert_eq!(
            decide(&event, Some(changed), true, Some(PASS)),
            Compare("comparison-inputs-changed".into())
        );
    }
    for missing in [
        None,
        Some(Pair {
            base: "not-a-sha",
            ..PAIR
        }),
        Some(Pair { number: 0, ..PAIR }),
        Some(Pair {
            base_ref: "",
            ..PAIR
        }),
    ] {
        for input in [&event, &json!({"action":"synchronize"})] {
            assert_eq!(
                decide(input, missing, true, None),
                Block("missing-comparison-inputs")
            );
        }
    }
}
#[test]
fn preserve_active_and_failed_attempts() {
    let event = edit(json!({"title":{},"body":{}}));
    for status in ["queued", "pending", "in_progress"] {
        assert_eq!(
            decide(&event, Some(PAIR), true, Some(Prior { status, ..PASS })),
            Block("prior-attempt-active")
        );
    }
    for status in [
        "regression",
        "inconclusive",
        "setup_failure",
        "timeout",
        "cancelled",
        "unknown",
    ] {
        assert_eq!(
            decide(&event, Some(PAIR), true, Some(Prior { status, ..PASS })),
            Compare(format!("prior-attempt-{status}"))
        );
    }
}
#[test]
fn unknown_events_and_untrusted_evidence_never_pass() {
    for e in [
        json!({"action":"edited"}),
        edit(Value::Null),
        edit(json!([])),
        edit(json!({})),
        edit(json!({"title":null})),
        edit(json!({"body":{},"draft":true})),
        json!({"action":"ready_for_review"}),
    ] {
        assert!(metadata(&e).is_err());
        assert!(matches!(
            decide(&e, Some(PAIR), true, Some(PASS)),
            Compare(_)
        ));
    }
    let event = edit(json!({"body":{}}));
    for (prior, reason) in [
        (None, "no-prior-verdict"),
        (
            Some(Prior {
                trusted: false,
                ..PASS
            }),
            "untrusted-or-incomplete-provenance",
        ),
        (
            Some(Prior {
                superseded: true,
                ..PASS
            }),
            "superseding-attempt-exists",
        ),
    ] {
        assert_eq!(
            decide(&event, Some(PAIR), true, prior),
            Compare(reason.into())
        );
    }
}

fn section<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    text.lines()
        .skip_while(|s| *s != key)
        .skip(1)
        .take_while(|s| s.is_empty() || s.starts_with([' ', '#']))
        .filter(|s| !s.trim().is_empty() && !s.trim().starts_with('#'))
        .collect()
}
fn check(text: &str) -> Result<(), &'static str> {
    let on = section(text, "on:");
    if !on.contains(&"  pull_request:") {
        return Err("pull_request");
    }
    let types = on
        .iter()
        .find_map(|line| line.strip_prefix("    types: [")?.strip_suffix(']'))
        .ok_or("types")?;
    for action in ["opened", "reopened", "synchronize", "edited"] {
        if !types.split(',').any(|s| s.trim() == action) {
            return Err("missing event");
        }
    }
    if section(text, "permissions:") != ["  contents: read"] {
        return Err("permissions");
    }
    let concurrency = section(text, "concurrency:");
    if !concurrency
        .contains(&"  group: dui-pr-verification-${{ github.event.pull_request.number }}")
        || !concurrency.contains(&"  cancel-in-progress: true")
    {
        return Err("concurrency");
    }
    let jobs = section(text, "jobs:");
    if jobs.first() != Some(&"  verify:") || jobs.iter().skip(1).any(|s| !s.starts_with("    ")) {
        return Err("verify job");
    }
    let header = &jobs[..jobs
        .iter()
        .position(|s| *s == "    steps:")
        .ok_or("steps")?];
    if !header.contains(&"    name: Compare base and head captures") {
        return Err("verify job name");
    }
    if header.iter().any(|line| line.starts_with("    if:")) {
        return Err("skipped verify");
    }
    for (key, part) in [("BASE_SHA", "base"), ("HEAD_SHA", "head")] {
        let line = format!("      {key}: ${{{{ github.event.pull_request.{part}.sha }}}}");
        if !header.contains(&line.as_str()) {
            return Err("comparison SHA");
        }
    }
    Ok(())
}
#[test]
fn actual_workflow_and_unsafe_mutations() {
    let yaml = include_str!("../../../../.github/workflows/pr-verification.yml");
    assert_eq!(check(yaml), Ok(()));
    for (from, to) in [
        (", edited]", "]"),
        ("contents: read", "contents: read\n  actions: read"),
        ("  verify:", "  verify:\n    if: false"),
        ("cancel-in-progress: true", "cancel-in-progress: false"),
        ("pull_request.number", "pull_request.id"),
        ("pull_request.base.sha", "sha"),
        ("pull_request.head.sha", "sha"),
        ("  verify:", "  other:"),
        ("Compare base and head captures", "Different job"),
    ] {
        assert!(check(&yaml.replace(from, to)).is_err(), "{from}");
    }
}
