use super::{ReplayEvidence, ReplayPlan};
use serde_json::{Value, json};

fn click() -> Value {
    json!({"kind":"click","targetId":"more"})
}

fn dispatch(index: usize, changed: bool) -> Value {
    json!({"index":index,"result":"dispatched","effects":{"markup":changed,"focus":false,"control":false,"requests":false}})
}

#[test]
fn only_an_explicit_bounded_sample_can_supply_text() {
    let steps = vec![click(); 16];
    assert!(ReplayPlan::parse(&json!({"id":"a","steps":steps})).is_ok());
    for steps in [
        json!([]),
        json!(vec![click(); 17]),
        json!([{"kind":"click","targetId":".x y"}]),
        json!([{"kind":"click","targetId":"x","script":"no"}]),
        json!([{"kind":"focus","targetId":"x","value":"no"}]),
        json!([{"kind":"focus","targetId":"x","value":null}]),
        json!([{"kind":"click","targetId":"x","sampleId":null}]),
        json!([{"kind":"click","targetId":"文".repeat(129)}]),
        json!([{"kind":"input","targetId":"x","value":"no"}]),
        json!([{"kind":"input","targetId":"x","sampleId":"x","value":"😀".repeat(257)}]),
        json!([{"kind":"submit","targetId":"x"}]),
    ] {
        assert!(ReplayPlan::parse(&json!({"id":"a","steps":steps})).is_err());
    }
}

#[test]
fn identical_pictures_preserve_the_order_and_the_unvisited_suffix() {
    let raw = json!({"id":"search","steps":[
        {"kind":"input","targetId":"q","sampleId":"example","value":"sample-private-92"},
        click(),click(),click(),click()
    ]});
    let plan = ReplayPlan::parse(&raw).expect("case");
    let observed = plan
        .observe(
            "guest",
            &json!([
                dispatch(0,true),dispatch(1,false),dispatch(2,true),{"index":3,"result":"ambiguous"}
            ]),
        )
        .expect("observations");
    let trace = serde_json::to_value(&observed).expect("trace");
    assert!(!trace.to_string().contains("sample-private-92"));
    assert_eq!(trace["steps"][0]["sampleId"], "example");
    assert_eq!(trace["steps"][1]["outcome"], "unchanged");
    assert_eq!(trace["steps"][2]["outcome"], "changed");
    assert_eq!(trace["steps"][3]["outcome"], "ambiguous");
    assert_eq!(trace["steps"][4]["outcome"], "unvisited");
    let copy: ReplayEvidence = serde_json::from_value(trace).expect("round trip");
    assert_eq!(copy, observed);
    copy.validate().expect("valid");
}

#[test]
fn missing_reordered_or_spurious_observations_are_never_promoted() {
    let plan = ReplayPlan::parse(&json!({"id":"search","steps":[click(),click()]})).expect("case");
    for observations in [
        json!([]),
        json!([dispatch(0, false)]),
        json!([dispatch(1, false), dispatch(0, true)]),
        json!([{"index":0,"result":"dispatched"},dispatch(1,false)]),
        json!([{"index":0,"result":"missing"},dispatch(1,false)]),
        json!([{"index":0,"result":"readOnly"},dispatch(1,false)]),
        json!([{"index":0,"result":"disabled","value":"secret"},dispatch(1,false)]),
        json!([dispatch(0, true), dispatch(1, false), dispatch(2, false)]),
    ] {
        assert!(
            plan.observe("default", &observations).is_err(),
            "{observations}"
        );
    }
}

#[test]
fn loaded_evidence_must_match_its_effects_and_stop_reason() {
    let plan = ReplayPlan::parse(&json!({"id":"a","steps":[click(),click()]})).expect("case");
    let evidence = plan
        .observe(
            "default",
            &json!([dispatch(0,false),{"index":1,"result":"disabled"}]),
        )
        .expect("observations");
    let mut raw = serde_json::to_value(evidence).expect("json");
    raw["steps"][0]["outcome"] = json!("changed");
    let invalid: ReplayEvidence = serde_json::from_value(raw.clone()).expect("structure");
    assert!(invalid.validate().is_err());
    raw["steps"][0]["outcome"] = json!("unchanged");
    raw["steps"][1]["outcome"] = json!("unvisited");
    let invalid: ReplayEvidence = serde_json::from_value(raw.clone()).expect("structure");
    assert!(invalid.validate().is_err());
    raw["steps"][0]["value"] = json!("secret");
    assert!(serde_json::from_value::<ReplayEvidence>(raw).is_err());
}

#[test]
fn choice_plans_require_literal_references_and_a_checked_boundary() {
    let action = json!({"kind":"select","targetId":"plan","optionId":"basic"});
    let checked = |step: &Value| ReplayPlan::parse(&json!({"id":"case","steps":[step]}));
    for invalid in [
        json!({"kind":"select","targetId":"plan"}),
        json!({"kind":"deselect","targetId":"plan","optionId":null}),
        json!({"kind":"click","targetId":"plan","optionId":"one"}),
        json!({"kind":"select","targetId":"plan","optionId":"two ids"}),
        json!({"kind":"select","targetId":"plan","optionId":"one","value":"hidden"}),
    ] {
        assert!(checked(&invalid).is_err());
    }
    let plan = checked(&action).expect("plan");
    let mut fact = dispatch(0, false);
    assert!(plan.observe("s", &json!([fact])).is_err());
    let state = json!({"kind":"select","multiple":false,"omitted":0,
        "options":[{"targetId":"basic","disabled":false,"selected":true}]});
    fact["selection"] = json!({"before":state,"after":state});
    let trace = plan.observe("s", &json!([fact])).expect("unchanged");
    assert_eq!(trace.steps[0].option_id.as_deref(), Some("basic"));
    for scenario in 0..4 {
        let mut invalid = state.clone();
        let opts = &mut invalid["options"];
        match scenario {
            0 => opts[0]["disabled"] = json!(true),
            1 => opts[0]["targetId"] = json!("other"),
            2 => opts[0]["value"] = json!("private value"),
            _ => *opts = json!([opts[0],{"targetId":"second","disabled":false,"selected":true}]),
        }
        fact["selection"]["before"] = invalid;
        assert!(plan.observe("s", &json!([fact])).is_err());
    }
}

#[test]
fn key_commands_require_a_bounded_stroke_and_dispatched_evidence() {
    let key = |stroke: Value| json!({"kind":"key","targetId":"save","stroke":stroke});
    let parse = |step: Value| ReplayPlan::parse(&json!({"id":"keys","steps":[step]}));
    for stroke in [
        json!({"key":"a"}),
        json!({"key":"enter"}),
        json!({"key":"Space","shift":true}),
        json!({"key":"Ctrl+k"}),
        json!({"key":"Tab","ctrl":true}),
        json!({"key":"Enter","value":"raw"}),
        Value::Null,
    ] {
        assert!(parse(key(stroke)).is_err());
    }
    assert!(parse(json!({"kind":"click","targetId":"save","stroke":{"key":"Enter"}})).is_err());
    assert!(parse(json!({"kind":"key","targetId":"save"})).is_err());
    let plan = parse(key(json!({"key":"Enter"}))).expect("keyboard plan");
    let mut event = dispatch(0, false);
    assert!(plan.observe("guest", &json!([event])).is_err());
    event["keyboard"] = json!({"focusBefore":"save","focusAfter":"save","trusted":false,
    "defaultAction":"activate","events":[
        {"kind":"keydown","targetId":"save","prevented":false},
        {"kind":"keypress","targetId":"save","prevented":false},
        {"kind":"click","targetId":"save","prevented":false},
        {"kind":"submit","targetId":"form","submitterId":"save","prevented":false,"submissionBlocked":true},
        {"kind":"keyup","targetId":"save","prevented":false}
    ]});
    let evidence = plan
        .observe("guest", &json!([event]))
        .expect("uncancelled default");
    evidence.validate().expect("form navigation contained");
    let invalid = |item: Value| assert!(plan.observe("guest", &json!([item])).is_err());
    for (field, value) in [
        ("trusted", json!(true)),
        ("focusBefore", json!("other")),
        ("defaultAction", json!("cancelled")),
        ("events", json!([])),
    ] {
        let mut bad = event.clone();
        bad["keyboard"][field] = value;
        invalid(bad);
    }
    for (at, field, value) in [
        (0, "kind", json!("keypress")),
        (2, "submitterId", json!("other")),
        (1, "submissionBlocked", json!(true)),
        (3, "prevented", json!(true)),
    ] {
        let mut bad = event.clone();
        bad["keyboard"]["events"][at][field] = value;
        invalid(bad);
    }
    let blocked = json!([{"index":0,"result":"notFocused"}]);
    assert!(plan.observe("guest", &blocked).is_ok());
    assert!(
        parse(click())
            .expect("click")
            .observe("guest", &blocked)
            .is_err()
    );
}
