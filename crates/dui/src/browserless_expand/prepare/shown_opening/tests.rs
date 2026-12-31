//! The steps of a page are given by hand, so that no clock decides which one comes first.

use super::{
    super::super::request::{ExecuteOptions, ExecutionPreparation},
    Arc, FollowEnd, PrepareModelRequest, ServedStep, SourceModel, Take, run_shown,
};
use dui_ports::FollowQueue;
use serde_json::{Value, json};
use std::{borrow::Cow, path::Path, sync::atomic::AtomicBool};

const EDGE: &str = "it draws only pieces at the edge";

fn model() -> SourceModel {
    let location = json!({"file":"a.html","line":1,"column":1,"start":0,"end":1});
    serde_json::from_value(json!({
        "schemaVersion":1,
        "extractor":{"name":"test","version":"0"},
        "files":[],
        "components":[{"id":"page","name":"page","location":location,"root":{
            "kind":"element","id":"body@0","tag":"body","location":location,"children":[]
        }}]
    }))
    .expect("model")
}

fn settled(evidence: Value, failure: Option<&str>) -> ServedStep<'static> {
    let page = ExecutionPreparation {
        dependencies: Default::default(),
        cache_reads: Default::default(),
        model: Cow::Owned(model()),
        evidence: Some(evidence),
        failure: failure.map(str::to_owned),
        expanded: None,
        runtime_fonts: Default::default(),
        served: Default::default(),
    };
    ServedStep::Settled(Box::new(page), Value::Null, None)
}

fn picture() -> ServedStep<'static> {
    settled(json!({}), None)
}

/// The default, which waits for its server.
fn waiting() -> ServedStep<'static> {
    settled(
        json!({ "drawsNothing": EDGE, "requestStates": ["default@empty", "default@error"] }),
        None,
    )
}

fn computing() -> ServedStep<'static> {
    ServedStep::Computing {
        inputs: Default::default(),
        over: Arc::new(AtomicBool::new(false)),
    }
}

fn opened() -> ServedStep<'static> {
    ServedStep::Opened(None, FollowQueue::default().batch())
}

fn name(step: &ServedStep<'_>) -> &'static str {
    match step {
        ServedStep::Settled(page, ..) if page.failure.is_some() => "failure",
        ServedStep::Settled(..) => "picture",
        ServedStep::Opened(..) => "opened",
        ServedStep::Quiet => "quiet",
        ServedStep::Computing { .. } => "computing",
        ServedStep::Refused { .. } => "refused",
        ServedStep::Heard(_)
        | ServedStep::Early(..)
        | ServedStep::Unchanged { .. }
        | ServedStep::Listens(_) => "other",
    }
}

/// What the viewer got, and how the run ended.
struct Run {
    taken: Vec<&'static str>,
    /// The states whose page was opened, in their order.
    asked: Vec<String>,
    end: FollowEnd,
    state: Option<String>,
    is_outdated: bool,
}

/// Runs a screen whose default waits. `steps` gives those of the page of another state, which ends
/// with `end` when nobody stops it. The viewer has enough at the step called `enough`.
fn run(
    steps: impl Fn(&str) -> Vec<ServedStep<'static>>,
    end: FollowEnd,
    enough: Option<&str>,
) -> Run {
    let options = ExecuteOptions::default();
    let request = PrepareModelRequest {
        model_path: Path::new("model.json"),
        component: "page",
        inputs: None,
        state: None,
        width: None,
        height: None,
        model_sha256: None,
        options: &options,
        expand_options: None,
    };
    let mut taken = Vec::new();
    let asked = std::cell::RefCell::new(Vec::new());
    let mut take = |step: ServedStep<'_>| {
        taken.push(name(&step));
        enough != Some(name(&step))
    };
    let page = |request: &PrepareModelRequest<'_>, take: Take<'_>| {
        let steps = match request.state {
            Some(state) => {
                asked.borrow_mut().push(state.to_owned());
                steps(state)
            }
            None => vec![waiting()],
        };
        for step in steps {
            if !take(step) {
                return Ok(FollowEnd::Stopped);
            }
        }
        Ok(end)
    };
    let shown = run_shown(&request, &mut take, page).expect("an end");
    Run {
        taken,
        asked: asked.into_inner(),
        end: shown.end,
        state: shown.state.map(|state| state.name),
        is_outdated: shown.is_outdated,
    }
}

#[test]
fn the_first_picture_leaves_the_page_open_whatever_came_before() {
    for before in [
        Vec::new as fn() -> Vec<_>,
        || vec![ServedStep::Quiet],
        || vec![computing()],
        || vec![ServedStep::Quiet, computing(), ServedStep::Quiet],
    ] {
        let mut expected: Vec<_> = before().iter().map(name).collect();
        expected.extend(["picture", "opened"]);
        let steps = |_: &str| before().into_iter().chain([picture(), opened()]).collect();
        let run = run(steps, FollowEnd::Closed, None);
        assert_eq!(run.taken, expected);
        assert!(!run.is_outdated, "{expected:?}");
        assert_eq!(run.end, FollowEnd::Closed);
        assert_eq!(run.state.as_deref(), Some("default@empty"));
    }
}

#[test]
fn a_later_picture_is_taken_and_ends_the_page() {
    let steps = |_: &str| {
        vec![
            ServedStep::Quiet,
            picture(),
            opened(),
            ServedStep::Quiet,
            picture(),
            ServedStep::Quiet,
        ]
    };
    let run = run(steps, FollowEnd::Closed, None);
    assert_eq!(
        run.taken,
        ["quiet", "picture", "opened", "quiet", "picture"]
    );
    assert!(run.is_outdated);
}

/// The picture of a page that was kept is there before the page opens again, which gives none.
#[test]
fn the_picture_after_a_kept_one_is_a_later_one() {
    let steps = |_: &str| vec![ServedStep::Quiet, opened(), picture(), ServedStep::Quiet];
    let run = run(steps, FollowEnd::Closed, None);
    assert_eq!(run.taken, ["quiet", "opened", "picture"]);
    assert!(run.is_outdated);
}

#[test]
fn a_state_that_draws_nothing_gives_way_also_after_a_quiet_time() {
    let steps = |state: &str| match state {
        "default@empty" => vec![ServedStep::Quiet, waiting()],
        _ => vec![ServedStep::Quiet, picture(), opened()],
    };
    let run = run(steps, FollowEnd::Closed, None);
    assert_eq!(run.asked, ["default@empty", "default@error"]);
    assert_eq!(run.taken, ["quiet", "quiet", "picture", "opened"]);
    assert_eq!(run.state.as_deref(), Some("default@error"));
}

/// Another state would only do the same, or hide why this one ended.
#[test]
fn a_page_that_ends_before_its_picture_is_the_end_of_the_run() {
    let refused = |_: &str| {
        vec![
            ServedStep::Quiet,
            ServedStep::Refused {
                reason: "sizes".to_owned(),
                unconfirmed: None,
            },
        ]
    };
    for (steps, end, enough) in [
        (refused as fn(&str) -> Vec<_>, FollowEnd::Renewed, None),
        (|_| vec![ServedStep::Quiet], FollowEnd::Reload, None),
        (|_| vec![computing()], FollowEnd::Stopped, Some("computing")),
    ] {
        let run = run(steps, end, enough);
        assert_eq!(run.asked, ["default@empty"]);
        assert_eq!(run.end, end);
        assert!(!run.is_outdated);
    }
}
