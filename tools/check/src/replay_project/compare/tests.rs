//! A command must connect the expected visits, even when the final
//! picture is identical. An unknown denominator stays unknown.
use super::*;

fn one() -> (Case, Value) {
    let case = Case {
        id: "guest".into(),
        project: "catalog".into(),
        session: "guest".into(),
        actions: vec!["click submit".into()],
        outcomes: vec!["unchanged".into()],
        text: vec!["Ready".into(), "Ready".into()],
    };
    let graph = json!({
        "replays":[{"id":"r0","verification":"matched","trace":{"replay":{"steps":[
            {"kind":"click","targetId":"submit","outcome":"unchanged",
             "effects":{"markup":false,"requests":false,"control":false,"focus":false}}
        ]}}}],
        "transitions":[{"from":{"replay":"r0","visit":0},"to":{"replay":"r0","visit":1},
            "step":"replay/steps/0","action":"click submit","markupChanged":false}],
        "gaps":[],"candidates":[],"unvisited":["retry"],"failed":[],"unresolved":[]
    });
    (case, graph)
}

#[test]
fn a_wrong_edge_is_both_a_miss_and_a_false_positive() {
    let (case, mut graph) = one();
    case.validate().expect("valid case");
    let counts = transition_counts(&case, &graph).expect("one repeated screen");
    assert_eq!(counts["matchedEdges"], 1);
    assert_eq!(counts["falsePositives"], 0);
    assert_eq!(counts["unvisited"], 1);
    assert!(counts["totalPossibleActions"].is_null());
    graph["transitions"][0]["to"]["visit"] = json!(0);
    let wrong = transition_counts(&case, &graph).expect("mismatch");
    assert_eq!(wrong["matchedEdges"], 0);
    assert_eq!(wrong["missed"], json!(["click submit"]));
    assert_eq!(wrong["falsePositives"], 1);
    graph["replays"][0]["verification"] = json!("stale");
    assert!(transition_counts(&case, &graph).is_err());
}

#[test]
fn only_a_blocked_attempt_can_end_without_a_visit() {
    let (mut case, mut graph) = one();
    case.outcomes[0] = "disabled".into();
    case.text.pop();
    case.validate().expect("disabled attempt");
    graph["replays"][0]["trace"]["replay"]["steps"][0] = json!({
        "kind":"click","targetId":"submit","outcome":"disabled"
    });
    graph["gaps"] =
        json!([{"reason":"disabled","action":"click submit","at":{"replay":"r0","visit":0}}]);
    let wrong = transition_counts(&case, &graph).expect("extra edge");
    assert_eq!(wrong["falsePositives"], 1);
    graph["transitions"] = json!([]);
    let checked = transition_counts(&case, &graph).expect("gap");
    assert_eq!(checked["blocked"], 1);
    assert_eq!(checked["missed"], json!([]));
    assert_eq!(checked["falsePositives"], 0);
}

#[test]
fn a_selection_must_identify_the_recorded_build_and_visit() {
    let revision = "1".repeat(64);
    let source = "2".repeat(64);
    let mut selection = json!({"status":"matched",
        "source":{"status":"verified","location":{"file":"index.html"},"sha256":source},
        "selection":{"replay":"r0","visit":4,"revision":revision}
    });
    let check = |s: &Value| valid_selection(s, &json!(revision), 4, &json!(source));
    assert!(check(&selection));
    selection["selection"]["revision"] = json!("0".repeat(64));
    assert!(!check(&selection));
    selection["selection"]["revision"] = json!(revision);
    selection["source"]["sha256"] = json!("0".repeat(64));
    assert!(!check(&selection));
    selection["source"]["sha256"] = json!(source);
    selection["selection"]["visit"] = json!(3);
    assert!(!check(&selection));
}

#[test]
fn an_earlier_screen_needs_its_own_result_and_control_states() {
    let (case, _) = one();
    let literal = |s: &str| json!({"kind":"literal","value":s});
    let button = |id: &str, name: &str| {
        json!({
            "kind":"element","tag":"button","props":{"id":literal(id)},
            "children":[{"kind":"text","parts":[literal(name)]}]
        })
    };
    let reference = json!({
        "query":{"name":"Find","role":"textbox","disabled":false,"selected":false},
        "submit":{"name":"Go","role":"button","disabled":false,"selected":false},
        "retry":{"name":"Retry","role":"button","disabled":false,"selected":false}
    });
    let mut model = json!({"components":[{"id":super::super::COMPONENT, "root":{"children":[
        {"kind":"element","tag":"p","props":{"id":literal("result"), "role":literal("status")},
          "children":[{"kind":"text","parts":[literal("Ready")]}]},
        {"kind":"element","tag":"input","props":{"id":literal("query")}},
        {"kind":"element","tag":"label","props":{"for":literal("query")},
          "children":[{"kind":"text","parts":[literal("Find")]}]},
        button("submit","Go"), button("retry","Retry")
    ]}}]});
    let verify = |v: &Value| screen::earlier(&case, v, &reference, 0);
    assert_eq!(verify(&model).expect("first screen"), "Ready");
    model["components"][0]["root"]["children"][0]["children"][0]["parts"][0] = literal("Failed");
    assert!(verify(&model).is_err());
    model["components"][0]["root"]["children"][0]["children"][0]["parts"][0] = literal("Ready");
    model["components"][0]["root"]["children"][4]["props"]["disabled"] = literal("");
    assert!(verify(&model).is_err());
}
