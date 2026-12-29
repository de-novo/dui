use super::*;
use dui_core::{
    action_replay::{ActionEffects, ActionKind, ActionOutcome, ReplayEvidence, ReplayStep},
    state_machine::recorded::{
        Control, ControlKind, Facts, MAX_CONTROLS, MAX_REQUESTS, Request, RequestOutcome,
        RequestSource,
    },
};

fn seed() -> Trace {
    let controls = ["left", "right", "blocked"].map(|target| Control {
        scoped: false,
        access: None,
        gestures: Default::default(),
        form_member: false,
        selection: None,
        target_id: target.into(),
        kind: ControlKind::Button,
        focused: false,
        disabled: target == "blocked",
        read_only: false,
    });
    Trace {
        replay: None,
        pages: vec![Facts {
            history: None,
            markup_sha256: "a".repeat(64),
            time_ms: 0,
            controls: controls.into(),
            omissions: vec![],
            omitted_controls: 0,
            requests: vec![],
        }],
    }
}

fn next(parent: &Trace, action: &Action) -> Trace {
    let mut child = parent.clone();
    child
        .replay
        .get_or_insert_with(|| ReplayEvidence {
            id: "case".into(),
            initial_state: "default".into(),
            steps: vec![],
        })
        .steps
        .push(ReplayStep {
            click_target: None,
            keyboard: None,
            navigation: Vec::new(),
            motion: None,
            scoped: false,
            stroke: None,
            gesture: None,
            selection: None,
            option_id: None,
            kind: action.kind,
            target_id: action.target_id.clone(),
            sample_id: None,
            outcome: ActionOutcome::Unchanged,
            effects: Some(ActionEffects {
                markup: false,
                focus: false,
                control: false,
                requests: false,
            }),
        });
    child.pages.push(parent.pages[0].clone());
    child
}

fn ready() -> Result<Duration, &'static str> {
    Ok(Duration::from_secs(1))
}

#[test]
fn breadth_first_keeps_identical_pages_and_exposes_every_limit() {
    let search = explore(
        (seed(), ()),
        Limits { runs: 6, depth: 2 },
        ready,
        |parent, action, _| Ok(Attempt::Observed(next(parent, action), ())),
    )
    .expect("search");
    assert_eq!(search.steps, 6);
    assert_eq!(search.attempts, 6);
    let parents: Vec<_> = search.runs.iter().map(|run| run.parent).collect();
    assert_eq!(parents, [None, Some(0), Some(0), Some(0), Some(0), Some(1)]);
    for reason in ["disabled", "run-limit", "depth-limit"] {
        assert!(search.unvisited.iter().any(|u| u.reason == reason));
    }
    assert_eq!(search.runs[1].trace.steps()[0].target_id, "left");
    assert_eq!(search.runs[2].trace.steps()[0].target_id, "right");
    assert_eq!(search.runs[3].trace.steps()[0].kind, ActionKind::Focus);
}

#[test]
fn reject_changed_prefix_and_do_not_follow_unverified_runs() {
    let mut tries = 0;
    let search = explore(
        (seed(), ()),
        Limits::default(),
        ready,
        |parent, action, _| {
            tries += 1;
            let mut child = next(parent, action);
            child.pages[0].controls.clear();
            Ok(match tries {
                1 => Attempt::Observed(child, ()),
                2 => Attempt::Unverified,
                _ => Attempt::Failed,
            })
        },
    )
    .expect("search");
    assert_eq!(search.runs.len(), 1);
    assert_eq!(search.failed.len(), 4);
    assert_eq!(search.failed[0].reason, "prefix-mismatch");
    assert_eq!(search.failed[1].reason, "unverified-repeat");
    assert_eq!(search.failed[2].reason, "execution-failed");
}

#[test]
fn a_deadline_during_execution_distinguishes_the_attempt_from_the_remaining_choices() {
    let search = explore((seed(), ()), Limits::default(), ready, |_, _, _| {
        Ok(Attempt::TimeLimit)
    })
    .expect("bounded search");
    assert_eq!(search.attempts, 2);
    assert_eq!(search.runs.len(), 1);
    assert_eq!(search.failed.len(), 1);
    assert_eq!(search.failed[0].reason, "time-limit");
    let pending: Vec<_> = search
        .unvisited
        .iter()
        .filter(|item| item.reason == "time-limit")
        .collect();
    assert_eq!(pending.len(), 3);
    assert!(
        pending
            .iter()
            .all(|item| item.action != search.failed[0].action)
    );
}

#[test]
fn expiration_records_work_left_and_cancellation_publishes_nothing() {
    let expired = explore(
        (seed(), ()),
        Limits::default(),
        || Ok(Duration::ZERO),
        |_, _, _| unreachable!(),
    )
    .expect("search");
    assert_eq!(expired.attempts, 1);
    assert_eq!(
        expired
            .unvisited
            .iter()
            .filter(|u| u.reason == "time-limit")
            .count(),
        4
    );
    let canceled = explore(
        (seed(), ()),
        Limits::default(),
        || Err("canceled"),
        |_, _, _| unreachable!(),
    );
    assert!(matches!(canceled, Err("canceled")));
    let stale = explore((seed(), ()), Limits::default(), ready, |_, _, _| {
        Err("stale")
    });
    assert!(matches!(stale, Err("stale")));
}

#[test]
fn steps_charge_the_replayed_prefix_and_never_exceed_the_total_limit() {
    let mut initial = seed();
    let click = Action {
        scoped: false,
        stroke: None,
        gesture: None,
        option_id: None,
        kind: ActionKind::Click,
        target_id: "left".into(),
    };
    for _ in 0..12 {
        initial = next(&initial, &click);
    }
    let search = explore(
        (initial, ()),
        Limits {
            runs: MAX_RUNS,
            depth: MAX_ACTIONS,
        },
        ready,
        |parent, action, _| Ok(Attempt::Observed(next(parent, action), ())),
    )
    .expect("search");
    assert_eq!(search.steps, 12 + 4 * 13 + 13 * 14);
    assert!(search.steps <= MAX_STEPS);
    assert!(
        search
            .unvisited
            .iter()
            .any(|item| item.reason == "step-limit")
    );
    assert!(search.failed.is_empty());
}

#[test]
fn a_large_trace_stops_growth_without_losing_the_frontier() {
    let mut initial = seed();
    initial.pages[0].controls = (0..MAX_CONTROLS)
        .map(|i| Control {
            scoped: false,
            access: None,
            gestures: Default::default(),
            form_member: false,
            selection: None,
            target_id: format!("{i:0128}"),
            kind: ControlKind::Button,
            focused: false,
            disabled: false,
            read_only: false,
        })
        .collect();
    initial.pages[0].requests = (0..MAX_REQUESTS)
        .map(|_| Request {
            source: RequestSource::Declared,
            outcome: RequestOutcome::Pending,
            ledger_index: None,
            http_status: None,
        })
        .collect();
    let search = explore(
        (initial, ()),
        Limits {
            runs: MAX_RUNS,
            depth: 2,
        },
        ready,
        |parent, action, _| Ok(Attempt::Observed(next(parent, action), ())),
    )
    .expect("search");
    assert!(search.trace_bytes <= MAX_TRACE_BYTES);
    assert_eq!(search.failed.len(), 1);
    assert_eq!(search.failed[0].reason, "memory-limit");
    assert!(
        search
            .unvisited
            .iter()
            .any(|item| item.reason == "memory-limit")
    );
}

#[test]
fn reusing_a_path_requires_its_own_inputs_and_an_unbroken_chain_of_parents() {
    let left = Action {
        scoped: false,
        stroke: None,
        gesture: None,
        option_id: None,
        kind: ActionKind::Click,
        target_id: "left".into(),
    };
    let right = Action {
        scoped: false,
        stroke: None,
        gesture: None,
        option_id: None,
        kind: ActionKind::Click,
        target_id: "right".into(),
    };
    let root = seed();
    let a = next(&root, &left);
    let b = next(&root, &right);
    let paths = || {
        vec![
            Run {
                parent: None,
                trace: root.clone(),
                provenance: "entry",
            },
            Run {
                parent: Some(0),
                trace: a.clone(),
                provenance: "changed",
            },
            Run {
                parent: Some(0),
                trace: b.clone(),
                provenance: "right",
            },
            Run {
                parent: Some(1),
                trace: next(&a, &right),
                provenance: "unchanged",
            },
        ]
    };
    assert!(Retained::from_runs(paths(), [false, true, true, true]).is_empty());
    let mut saved = Retained::from_runs(paths(), [true, false, true, true]);
    assert_eq!(saved.len(), 2);
    assert_eq!(saved.seed().expect("seed").trace, root);
    assert!(saved.child(&root, &left).is_none());
    assert!(saved.child(&a, &right).is_none());
    let mut divergent = root.clone();
    divergent.pages[0].time_ms += 1;
    assert!(saved.child(&divergent, &right).is_none());
    assert_eq!(saved.child(&root, &right).expect("sibling").trace, b);
    assert!(saved.child(&root, &right).is_none());
}
