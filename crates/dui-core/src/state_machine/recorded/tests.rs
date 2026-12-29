use super::*;
use crate::action_replay::{ActionEffects, ReplayEvidence, ReplayStep};
use serde_json::json;

mod deliveries;

fn sample() -> Trace {
    let mut page = Facts {
        history: None,
        markup_sha256: "a".repeat(64),
        time_ms: 12,
        omissions: vec![],
        omitted_controls: 0,
        controls: vec![Control {
            scoped: false,
            access: None,
            gestures: Default::default(),
            form_member: false,
            selection: None,
            target_id: "note".into(),
            kind: ControlKind::Text,
            focused: true,
            disabled: false,
            read_only: true,
        }],
        deliveries: None,
        requests: vec![Request {
            outcome: RequestOutcome::Answered,
            source: RequestSource::State,
            ledger_index: Some(0),
            http_status: Some(200),
        }],
    };
    let first = page.clone();
    page.requests.clear();
    let step = ReplayStep {
        click_target: None,
        keyboard: None,
        navigation: Vec::new(),
        motion: None,
        scoped: false,
        stroke: None,
        gesture: None,
        selection: None,
        option_id: None,
        kind: ActionKind::Focus,
        target_id: "note".into(),
        sample_id: None,
        outcome: ActionOutcome::Unchanged,
        effects: Some(ActionEffects {
            markup: false,
            focus: false,
            control: false,
            requests: false,
        }),
    };
    Trace {
        replay: Some(ReplayEvidence {
            id: "case".into(),
            initial_state: "default".into(),
            steps: vec![step],
            departure: None,
        }),
        pages: vec![first, page],
    }
}

#[test]
fn simultaneous_selections_reference_the_same_observation() {
    let mut trace = sample();
    trace.pages[0].controls[0].focused = false;
    let step = &mut trace.replay.as_mut().expect("case").steps[0];
    step.outcome = ActionOutcome::Changed;
    step.effects.as_mut().expect("dispatched").focus = true;
    trace.pages[1].controls.push(Control {
        scoped: false,
        access: None,
        gestures: Default::default(),
        form_member: false,
        selection: None,
        target_id: "submit".into(),
        kind: ControlKind::Button,
        focused: false,
        disabled: true,
        read_only: false,
    });
    let got = replay("r0".into(), "v1", "mobile", &trace).expect("observed");
    assert_eq!(got.observations["pages/0"].regions[1].active_path, None);
    let observed = &got.observations["pages/1"];
    assert!(observed.available_actions.is_empty());
    let paths = &observed.regions;
    assert_eq!(paths[0].region, "control note");
    assert_eq!(paths[0].origin, "pages/1/controls/0");
    assert_eq!(
        paths[0].active_path.as_ref().expect("text"),
        &["text", "enabled", "readOnly"]
    );
    assert_eq!(
        paths[1].active_path.as_ref().expect("button"),
        &["button", "disabled"]
    );
    assert_eq!(paths[2].active_path.as_ref().expect("focus"), &["note"]);
    assert!(
        choices(&trace.pages[1])
            .iter()
            .any(|c| c.blocked == Some("read-only"))
    );
}

#[test]
fn traces_reject_missing_extra_and_out_of_order_observations() {
    let mut trace = sample();
    assert!(trace.validate().is_ok());
    trace.pages[1].time_ms = 11;
    assert_eq!(trace.validate(), Err("replay time moved backwards"));
    trace.pages[1] = trace.pages[0].clone();
    assert_eq!(trace.validate(), Err("replay ledger out of order"));
    trace.pages[1].requests[0].ledger_index = Some(1);
    assert!(trace.validate().is_ok());
    trace.pages[1].requests[0].http_status = Some(600);
    assert!(trace.validate().is_err());
    trace.pages[1].requests.clear();
    trace.pages.pop();
    assert!(trace.validate().is_err());
    trace.replay = None;
    assert!(trace.validate().is_ok());
    trace.pages.push(trace.pages[0].clone());
    assert!(trace.validate().is_err());
}

#[test]
fn ambiguous_controls_and_invalid_request_references_do_not_reach_the_graph() {
    let mut trace = sample();
    let control = trace.pages[0].controls[0].clone();
    trace.pages[0].controls.push(control);
    assert!(trace.validate().is_err());
    trace.pages[0].controls[1].target_id = "other".into();
    assert!(trace.validate().is_err());
    trace.pages[0].controls[1].focused = false;
    assert!(trace.validate().is_ok());
    trace.pages[1].controls[0].kind = ControlKind::Button;
    assert!(trace.validate().is_err());
    trace.pages[1].controls.clear();
    trace.pages[0].requests[0].outcome = RequestOutcome::Pending;
    trace.pages[0].requests[0].http_status = None;
    assert!(trace.validate().is_err());
    trace.pages[0].requests[0].ledger_index = None;
    assert!(trace.validate().is_ok());
}

#[test]
fn an_option_is_part_of_the_path_and_selection_must_match_the_visit() {
    let choice = |selected: bool| {
        json!({"kind":"select","multiple":true,"omitted":0,
        "options":[{"targetId":"red","disabled":false,"selected":selected}]})
    };
    let page = |selected| {
        json!({"markupSha256":"c".repeat(64),"timeMs":0,"requests":[],"omittedControls":0,
        "controls":[{"targetId":"tags","kind":"choice","disabled":false,"focused":false,"readOnly":false,
            "selection":choice(selected)}]})
    };
    let mut trace: Trace = serde_json::from_value(json!({
        "replay":{"id":"test","initialState":"start","steps":[{
            "kind":"select","targetId":"tags","optionId":"red","outcome":"changed",
            "effects":{"markup":false,"control":true,"focus":false,"requests":false},
            "selection":{"before":choice(false),"after":choice(true)}
        }]},
        "pages":[page(false),page(true)]
    }))
    .expect("trace");
    trace.validate().expect("checked");
    let parent = Trace {
        replay: None,
        pages: vec![trace.pages[0].clone()],
    };
    let mut action = Action::from(&trace.steps()[0]);
    assert!(trace.extends(&parent, &action));
    action.option_id = Some("blue".into());
    assert!(!trace.extends(&parent, &action));
    assert_eq!(
        choices(&trace.pages[1])[0].action.kind,
        ActionKind::Deselect
    );
    trace.pages[1] = trace.pages[0].clone();
    assert!(trace.validate().is_err());
}

#[test]
fn reject_impossible_hit_evidence_and_a_dispatch_in_another_tree() {
    let mut trace = sample();
    let target = TargetAccess {
        focus: Access::Eligible,
        pointer: Access::Occluded,
        slotted: true,
        point: Some([17, 28]),
    };
    trace.pages[0].controls[0].access = Some(target.clone());
    trace.validate().expect("focus through an overlay");
    let mut missing_point = target.clone();
    missing_point.point = None;
    trace.pages[0].controls[0].access = Some(missing_point);
    assert!(trace.validate().is_err());
    trace.pages[0].controls[0].access = Some(target);
    trace.pages[0].omissions = vec![OmittedTarget {
        reason: Omission::Hidden,
        count: 1,
    }];
    assert!(trace.validate().is_err());
    trace.pages[0].omitted_controls = 1;
    let action = &mut trace.replay.as_mut().expect("case").steps[0];
    action.scoped = true;
    action.target_id = "@1.2.s.2~1".into();
    assert!(trace.validate().is_err());
    trace.pages[0].controls[0].target_id = "@1.2.s.2~1".into();
    assert!(trace.validate().is_err());
    trace.pages[0].controls[0].scoped = true;
    trace.validate().expect("exact scoped action");
}

#[test]
fn viewer_keys_keep_identical_visits_distinct_and_require_observed_edges() {
    use crate::state_machine::viewer::{GraphView, SourceProof, VisitKey, VisitResult};
    let mut trace = sample();
    trace.pages[0].requests.clear();
    let revision = "b".repeat(64);
    let projected = GraphView::project("example", &revision, vec![], &[&trace], 1, vec![], vec![])
        .expect("project");
    assert_eq!(projected.configurations.len(), 2);
    let first = projected.key(&projected.configurations[0].id);
    let second = projected.key(&projected.configurations[1].id);
    assert_ne!(first, second);
    assert_eq!(projected.visit(&second).expect("destination").id.visit, 1);
    assert!(
        projected
            .visit(&VisitKey {
                revision: "a".repeat(64),
                ..first.clone()
            })
            .is_err()
    );
    for path in ["r00", "r-1", "R1", "r+1", "r64", "r 1"] {
        assert!(
            !VisitKey {
                replay: path.into(),
                ..first.clone()
            }
            .valid(),
            "{path}"
        );
    }
    let mut graph = json!(projected);
    graph["inputsSha256"] = json!("c".repeat(64));
    graph["sourceModelSha256"] = json!("d".repeat(64));
    graph["replays"] = json!([{"id":"r0","verification":"matched","explicitSteps":1,"trace":trace,"artifactsSha256":"a".repeat(64)}]);
    assert_eq!(
        GraphView::from_graph(&graph).expect("checked view"),
        projected
    );
    graph["transitions"][0]["effects"] = json!(["inferred"]);
    assert!(GraphView::from_graph(&graph).is_err());
    for source in [
        SourceProof::Missing,
        SourceProof::Stale,
        SourceProof::Unsupported,
    ] {
        let result = VisitResult::Matched {
            selection: first.clone(),
            source,
        };
        let read = serde_json::from_value::<VisitResult>(json!(result)).expect("wire result");
        assert_eq!(read.selection(), &first);
    }
}

#[test]
fn a_stopped_action_is_a_gap_without_a_destination() {
    use crate::state_machine::viewer::GraphView;
    let mut trace = sample();
    trace.pages.pop();
    let step = &mut trace.replay.as_mut().expect("replay").steps[0];
    step.outcome = ActionOutcome::Missing;
    step.effects = None;
    let view = GraphView::project(
        "example",
        &"a".repeat(64),
        vec![],
        &[&trace],
        1,
        vec![],
        vec![],
    )
    .expect("project gap");
    assert_eq!(view.configurations.len(), 1);
    assert_eq!(view.gaps[0].reason, "missing");
    assert!(view.transitions.is_empty());
}

#[test]
fn a_step_that_leaves_the_screen_has_no_page_in_its_trace() {
    let mut raw = serde_json::to_value(sample()).expect("json");
    let mut leaving = raw["replay"]["steps"][0].clone();
    leaving["kind"] = json!("click");
    leaving["outcome"] = json!("changed");
    let at =
        |entry: u32, index: u32| json!({"document":1,"entry":entry,"index":index,"length":entry});
    leaving["navigation"] = json!([{"kind":"push","from":at(1, 0),"to":at(2, 1),
        "pathChanged":true,"queryChanged":false,"fragmentChanged":false}]);
    let mut later = leaving.clone();
    later["outcome"] = json!("unvisited");
    for field in ["navigation", "effects"] {
        later.as_object_mut().expect("step").remove(field);
    }
    let steps = raw["replay"]["steps"].as_array_mut().expect("steps");
    steps.extend([leaving, later]);
    raw["replay"]["departure"] = json!({"step":1,"route":"/orders",
        "to":{"kind":"screen","screen":"route:/orders"},
        "inputs":{"queryKeys":[],"storage":[],"sessionStorage":[],"cookies":[]}});
    let trace: Trace = serde_json::from_value(raw).expect("trace");
    trace.validate().expect("no page for the step that left");
    assert!(!trace.can_continue());
    let mut extra = trace.clone();
    extra.pages.push(extra.pages[1].clone());
    assert!(extra.validate().is_err());

    let before = trace.through_visit(1).expect("the last page of the screen");
    assert_eq!(before.steps().len(), 1);
    assert!(before.can_continue());
    assert!(trace.through_visit(2).is_err());

    let graph = crate::state_machine::viewer::GraphView::project(
        "page",
        &"a".repeat(64),
        vec![],
        &[&trace],
        3,
        vec![],
        vec![],
    )
    .expect("graph");
    assert_eq!(graph.transitions.len(), 1);
    let gaps: Vec<_> = (graph.gaps.iter())
        .map(|gap| (gap.at.visit, gap.step.as_str(), gap.reason.as_str()))
        .collect();
    assert_eq!(
        gaps,
        [
            (1, "replay/steps/1", "departure"),
            (1, "replay/steps/2", "unvisited")
        ]
    );
}
