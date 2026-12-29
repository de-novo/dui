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

#[test]
fn gestures_are_bounded_and_cannot_smuggle_other_action_data() {
    let action = |g: Value| json!({"kind":"gesture","targetId":"a","gesture":g});
    for invalid in [
        action(json!({"kind":"hover","to":"x"})),
        action(json!({"kind":"drag","to":"a","moves":1})),
        action(json!({"kind":"drag","to":"b","moves":0})),
        action(json!({"kind":"drag","to":"b","moves":9})),
        action(json!({"kind":"drag","to":"#x [1]","moves":2})),
        action(json!({"kind":"scroll","delta":-4097})),
        action(json!({"kind":"scroll","delta":0})),
        action(json!({"kind":"resize","width":0,"height":600})),
        action(json!({"kind":"resize","width":300,"height":8193})),
        json!({"kind":"click","targetId":"a","gesture":{"kind":"touch"}}),
        json!({"kind":"gesture","targetId":"a","gesture":null}),
        json!({"kind":"gesture","targetId":"a","value":"raw","gesture":{"kind":"touch"}}),
    ] {
        assert!(
            ReplayPlan::parse(&json!({"id":"trial","steps":[invalid]})).is_err(),
            "{invalid}"
        );
    }
    assert!(
        ReplayPlan::parse(&json!({"id":"trial","steps":[
            action(json!({"kind":"drag","to":"dest","moves":8})),
            action(json!({"kind":"scroll","delta":4096})),
            action(json!({"kind":"resize","width":1,"height":8192})),
        ]}))
        .is_ok()
    );
}

#[test]
fn a_recorded_gesture_requires_synthetic_ordered_evidence_in_its_viewport() {
    let cmd = |kind: &str| json!({"kind":"gesture","targetId":"tile","gesture":{"kind":kind}});
    let event = |kind: &str| json!({"kind":kind,"targetId":"tile","point":[5,6],"prevented":false});
    let fact = |i: usize, events: Value| {
        let mut f = dispatch(i, false);
        f["motion"] =
            json!({"viewport":[20,30],"finalViewport":[20,30],"trusted":false,"events":events});
        f
    };
    let down = fact(0, json!([event("pointerdown"), event("mousedown")]));
    let up = fact(
        1,
        json!([
            event("gotpointercapture"),
            event("pointerup"),
            event("lostpointercapture"),
            event("mouseup"),
            event("click")
        ]),
    );
    let plan = ReplayPlan::parse(&json!({"id":"test","steps":[cmd("press"),cmd("release")]}))
        .expect("valid plan");
    let observed = plan
        .observe("initial", &json!([down, up]))
        .expect("valid contact");
    let value = serde_json::to_value(&observed).expect("serialized evidence");
    for (key, bad) in [
        ("/steps/0/motion/trusted", json!(true)),
        ("/steps/0/motion/events/0/point", json!([20, 6])),
        ("/steps/0/motion/events/0/targetId", json!("other")),
        ("/steps/1/motion/events/2/kind", json!("pointerup")),
        ("/steps/1/motion/events/0/targetId", json!("other")),
        ("/steps/1/motion/viewport", json!([21, 30])),
    ] {
        let mut copy = value.clone();
        *copy.pointer_mut(key).expect("field") = bad;
        let replay: ReplayEvidence = serde_json::from_value(copy).expect("typed motion");
        assert!(replay.validate().is_err(), "{key}");
    }
    let release =
        ReplayPlan::parse(&json!({"id":"test","steps":[cmd("release")]})).expect("command");
    assert!(
        release
            .observe("initial", &json!([fact(0, json!([event("pointerup")]))]))
            .is_err()
    );
    let missed = plan
        .observe("initial", &json!([{"index":0,"result":"missed"}]))
        .expect("gap");
    assert_eq!(
        serde_json::to_value(missed).expect("gap")["steps"][1]["outcome"],
        "unvisited"
    );
}

#[test]
fn scroll_and_resize_can_change_the_observation_without_changing_markup() {
    let plan = ReplayPlan::parse(&json!({"id":"resize","steps":[
        {"kind":"gesture","targetId":"port","gesture":{"kind":"scroll","delta":-8}},
        {"kind":"gesture","targetId":"root","gesture":{"kind":"resize","width":300,"height":400}}
    ]}))
    .expect("plan");
    let mut scroll = dispatch(0, false);
    scroll["motion"] = json!({"trusted":false,"viewport":[640,480],"finalViewport":[640,480],"scroll":[8,0],
        "events":[{"kind":"wheel","targetId":"port","point":[5,6],"prevented":false}]});
    let mut resize = dispatch(1, false);
    resize["motion"] = json!({"trusted":false,"viewport":[640,480],"finalViewport":[300,400],
        "events":[{"kind":"resize","targetId":"root","prevented":false}]});
    let report = plan
        .observe("initial", &json!([scroll, resize]))
        .expect("measurements");
    assert!(
        report
            .steps
            .iter()
            .all(|step| step.outcome == super::ActionOutcome::Changed)
    );
    resize["motion"]["finalViewport"] = json!([301, 400]);
    assert!(plan.observe("initial", &json!([scroll, resize])).is_err());
}

#[test]
fn reject_fabricated_traversals_and_keep_state_values_out_of_history() {
    let back = json!({"kind":"back","targetId":"history"});
    for action in [
        json!({"kind":"forward","targetId":"other"}),
        json!({"kind":"back","targetId":"history","value":"extra"}),
        json!({"kind":"back","targetId":"history","scoped":true}),
    ] {
        assert!(ReplayPlan::parse(&json!({"id":"navigate","steps":[action]})).is_err());
    }
    let plan = ReplayPlan::parse(&json!({"id":"navigate","steps":[click(),back]})).expect("plan");
    let root = json!({"document":1,"entry":1,"index":0,"length":1});
    let next = json!({"document":1,"entry":2,"index":1,"length":2});
    let prior = json!({"document":1,"entry":1,"index":0,"length":2});
    let mut facts = json!([dispatch(0, false), dispatch(1, false)]);
    let event = |kind: &str, from: Value, to: Value| {
        json!({"kind":kind,"from":from,"to":to,
        "pathChanged":false,"queryChanged":true,"fragmentChanged":false})
    };
    facts[0]["navigation"] = json!([event("push", root, next.clone())]);
    facts[1]["navigation"] = json!([event("back", next, prior)]);
    let trace = plan.observe("default", &facts).expect("observed");
    trace.validate().expect("valid traversal");
    let raw = json!(trace);
    assert_eq!(raw["steps"][1]["outcome"], "changed");
    for (path, bad) in [
        ("/steps/1/navigation", json!([])),
        ("/steps/1/navigation/0/kind", json!("forward")),
        ("/steps/1/navigation/0/from/index", json!(2)),
        ("/steps/1/navigation/0/to/entry", json!(3)),
        ("/steps/0/navigation/0/to/length", json!(257)),
        ("/steps/0/navigation/0/to/document", json!(2)),
        ("/steps/0/outcome", json!("unchanged")),
    ] {
        let mut copy = raw.clone();
        *copy.pointer_mut(path).expect("field") = bad;
        let invalid: ReplayEvidence = serde_json::from_value(copy).expect("structure");
        assert!(invalid.validate().is_err(), "{path}");
    }
    for name in ["url", "state", "query"] {
        let mut copy = raw.clone();
        copy["steps"][0]["navigation"][0][name] = json!("unexpected");
        assert!(serde_json::from_value::<ReplayEvidence>(copy).is_err());
    }
}

fn moved(index: usize) -> Value {
    let at =
        |entry: u32, index: u32| json!({"document":1,"entry":entry,"index":index,"length":entry});
    let mut fact = dispatch(index, true);
    fact["navigation"] = json!([{"kind":"push","from":at(1, 0),"to":at(2, 1),
        "pathChanged":true,"queryChanged":false,"fragmentChanged":false}]);
    fact
}

fn departure(step: usize, route: &str, to: &Value) -> Value {
    json!({"step":step,"route":route,"to":to,
        "inputs":{"queryKeys":["page"],"storage":[],"sessionStorage":["token"],"cookies":[]}})
}

#[test]
fn a_replay_that_stays_is_written_as_before() {
    let plan = ReplayPlan::parse(&json!({"id":"a","steps":[click(),click()]})).expect("case");
    let evidence = plan
        .observe("default", &json!([dispatch(0, true), dispatch(1, false)]))
        .expect("observations");
    let step = |outcome: &str, markup: bool| {
        format!(
            r#"{{"kind":"click","targetId":"more","outcome":"{outcome}","effects":{{"markup":{markup},"focus":false,"control":false,"requests":false}}}}"#
        )
    };
    assert_eq!(
        serde_json::to_string(&evidence).expect("json"),
        format!(
            r#"{{"id":"a","initialState":"default","steps":[{},{}]}}"#,
            step("changed", true),
            step("unchanged", false)
        )
    );
}

#[test]
fn nothing_after_a_departure_is_credited_to_the_screen() {
    let steps = json!([click(), click(), click()]);
    let plan = ReplayPlan::parse(&json!({"id":"a","steps":steps})).expect("case");
    let there = departure(1, "/orders/42", &json!({"kind":"screen","screen":"order"}));
    let parsed = || serde_json::from_value(there.clone()).expect("departure");
    let facts = json!([dispatch(0, false), moved(1)]);
    let evidence = plan
        .observe_until("default", &facts, Some(parsed()))
        .expect("observations");
    let raw = serde_json::to_value(&evidence).expect("json");
    assert_eq!(raw["departure"], there);
    assert_eq!(raw["steps"][1]["outcome"], "changed");
    assert_eq!(raw["steps"][2]["outcome"], "unvisited");
    // The host reports the steps up to the departure, no more and no fewer.
    for facts in [
        json!([dispatch(0, false)]),
        json!([dispatch(0, false), moved(1), dispatch(2, true)]),
        json!([dispatch(0, false), dispatch(1, true)]),
    ] {
        assert!(
            plan.observe_until("default", &facts, Some(parsed()))
                .is_err()
        );
    }
}

#[test]
fn a_departure_needs_its_step_and_an_address_without_private_parts() {
    let plan = ReplayPlan::parse(&json!({"id":"a","steps":[click()]})).expect("case");
    let screen = json!({"kind":"screen","screen":"order"});
    let unresolved = |reason: &str| json!({"kind":"unresolved","reason":reason});
    let refused = json!([{"index":0,"result":"blockedNavigation"}]);
    let holds = |facts: &Value, there: Value| {
        serde_json::from_value(there)
            .is_ok_and(|there| plan.observe_until("default", facts, Some(there)).is_ok())
    };
    let moves = json!([moved(0)]);
    assert!(holds(&moves, departure(0, "/orders", &screen)));
    assert!(holds(
        &moves,
        departure(0, "/nowhere", &unresolved("unmapped"))
    ));
    let external = |route: &str| departure(0, route, &unresolved("external"));
    for route in ["https://other.test/buy", "https://[::1]:80/", "mailto:"] {
        assert!(holds(&refused, external(route)), "{route}");
        assert!(!holds(&moves, external(route)), "{route}");
    }
    for route in [
        "https://a:b@other.test/",
        "https://other.test/?a",
        "https://other.test",
        "mailto:a@b.test",
        "/orders",
    ] {
        assert!(!holds(&refused, external(route)), "{route}");
    }
    for route in [
        "orders",
        "//other.test",
        "/a?b=c",
        "/a#b",
        "/a b",
        "/a/../b",
        "",
    ] {
        assert!(!holds(&moves, departure(0, route, &screen)), "{route}");
    }
    assert!(!holds(&moves, departure(1, "/orders", &screen)));
    let mut passed = departure(0, "/orders", &screen);
    passed["via"] = json!(["/old?token=private"]);
    assert!(!holds(&moves, passed.clone()));
    passed["via"] = json!(["/old"]);
    assert!(holds(&moves, passed.clone()));
    passed["value"] = json!("private");
    assert!(!holds(&moves, passed));
}
