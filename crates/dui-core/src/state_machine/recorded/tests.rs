use super::*;
use crate::action_replay::{ActionEffects, ReplayEvidence, ReplayStep};
use serde_json::json;

fn sample() -> Trace {
    let mut page = Facts {
        markup_sha256: "a".repeat(64),
        time_ms: 12,
        omitted_controls: 0,
        controls: vec![Control {
            form_member: false,
            selection: None,
            target_id: "note".into(),
            kind: ControlKind::Text,
            focused: true,
            disabled: false,
            read_only: true,
        }],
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
        keyboard: None,
        stroke: None,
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
