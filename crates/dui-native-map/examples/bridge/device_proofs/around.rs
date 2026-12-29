//! Regression tests of the rules around an element through their live exports:
//! callback order, object identity, undefined members and failure messages.
use crate::calendar_proofs::run;
use serde_json::{Value as V, json};

fn call(export: &str, args: V) -> V {
    json!(["$call", [null, { "$export": export }, args]])
}
/// Call an operation of Rust, such as `moments.eased`.
fn operation(name: &str, args: V) -> V {
    let mut all = vec![json!(name)];
    all.extend(args.as_array().expect("arguments").iter().cloned());
    call("content-host.content", json!(all))
}
fn undefined() -> V {
    json!({"$undefined":true})
}
fn logged(name: &str, returns: V) -> V {
    json!({"$log":name,"returns":returns})
}
fn message(row: &V) -> &str {
    row["error"]["message"].as_str().unwrap_or_default()
}

#[test]
fn easings_keep_a_share_and_name_an_unknown_curve() {
    let points = json!([{"input":0,"output":5},{"input":0.5,"output":6}]);
    let eased = |easing: V, share: V| operation("moments.eased", json!([easing, share]));
    let rows = run(vec![
        eased(json!(null), json!(0.3)),
        eased(json!({"kind":"linear","points":points}), json!(0.25)),
        eased(json!({"kind":"points","points":points}), json!(2)),
        eased(json!({"kind":"points","points":points}), json!(-1)),
        eased(json!({"kind":"steps"}), json!(0.9)),
        eased(json!({"kind":"wave"}), json!(0.9)),
        eased(json!({"kind":"points","points":[]}), json!(0)),
    ]);
    for (row, value) in rows.iter().zip([0.3, 5.5, 6., 5., 0.]) {
        assert_eq!(row["value"].as_f64(), Some(value))
    }
    assert_eq!(message(&rows[5]), "no such easing: wave");
    assert_eq!(rows[6]["error"]["name"], "TypeError");
    assert_eq!(
        message(&rows[6]),
        "Cannot read properties of undefined (reading 'output')"
    );
}

#[test]
fn stopped_values_follow_their_parents_and_keep_an_unmoved_widget() {
    let rules = json!({
        "Still":{"from":[]},
        "Most":{"from":["a","b"],"does":"largest"},
        "Tween":{"from":["parent"],"driven":true,"does":"tweened"},
    });
    let made = |kind: &str, args: V| json!({"type":format!("animation.{kind}"),"arguments":args});
    let still = |v: V| made("Still", json!({"value":v}));
    let value = |v: V| operation("moments.stoppedValue", json!([rules, v]));
    let tween = |args: V| value(made("Tween", args));
    let ends = |begin: V, end: V| json!({"begin":begin,"end":end,"parent":still(json!(0.5))});
    let rows = run(vec![
        value(made(
            "Most",
            json!({"a":still(json!(0.2)),"b":still(json!(0.6))}),
        )),
        tween(ends(json!({"x":[0,2]}), json!({"x":[4,4]}))),
        tween(ends(json!([0]), json!([1, 2]))),
        tween(ends(json!(0), json!(null))),
        value(made("Most", json!({}))),
        json!(["$let", ["plain", {"arguments":{"a":1}}]]),
        json!(["$call", ["same", {"$export":"content-host.content"}, ["moments.withStoppedValues", rules, {"$ref":"plain"}]]]),
        json!(["$same", [{"$ref":"plain"}, {"$ref":"same"}]]),
        operation(
            "moments.withStoppedValues",
            json!([rules, {"arguments":{"a":still(json!(3)),"b":made("Most", json!({}))}}]),
        ),
    ]);
    assert_eq!(rows[0], json!({"value":0.6}));
    assert_eq!(rows[1], json!({"value":{"x":[2,3]}}));
    assert_eq!(
        message(&rows[2]),
        "The two ends of the animation have different forms"
    );
    assert_eq!(
        message(&rows[3]),
        "The animation needs both ends of its values"
    );
    assert_eq!(
        message(&rows[4]),
        "What value the Most has at the moment on show is not known"
    );
    assert_eq!(rows[7], true);
    let args = &rows[8]["value"]["arguments"];
    assert_eq!(args["a"], 3);
    assert_eq!(args["b"]["type"], "animation.Most");
}

#[test]
fn rules_ask_in_order_and_pass_a_callback_failure_on() {
    let context = |around: V| {
        json!([{
            "rule":{"viewport":"view","axis":"vertical","gives":"padding"},
            "read":[{"path":"x.anchor","value":0.5}],
            "near":logged("near", undefined()),
            "given":logged("given", json!(0.5)),
            "take":logged("take", undefined()),
            "around":around,
            "like":logged("like", json!({"row":1})),
        }])
    };
    let rule = "scroll-facts.scrollRules.zeroOffset";
    let rows = run(vec![
        call(rule, context(logged("around", json!(100)))),
        json!(["$calls", ["given"]]),
        json!(["$calls", ["near"]]),
        json!(["$calls", ["around"]]),
        json!(["$calls", ["take"]]),
        call(rule, context(logged("around", json!("wide")))),
        call(rule, context(json!({"$log":"failed","throws":"no view"}))),
    ]);
    assert_eq!(rows[0], json!({"value":{"gives":[{"row":1}]}}));
    assert_eq!(rows[1], json!([["anchor"]]));
    assert_eq!(rows[2], json!([["scrollDirection"], ["padding"]]));
    assert_eq!(rows[3], json!([["view", "the size of the viewport"]]));
    assert_eq!(rows[4], json!([]));
    assert_eq!(message(&rows[5]), "view is not one number");
    assert_eq!(message(&rows[6]), "no view");
}

#[test]
fn a_color_can_be_any_iterable() {
    let gray = "visual-context.grayOf";
    let bar = |color: V| {
        let around = json!([["android.R.color.system_neutral2_900", color]]);
        let facts = json!([
            ["R.attr.windowTranslucentNavigation", true],
            ["R.attr.alpha", 0.5]
        ]);
        let view = json!([{"platform":"Android","facts":facts,"around":around}]);
        call("context-proof.convertCase", view)
    };
    let rows = run(vec![
        call(gray, json!([[51, 102, 204, 128]])),
        call(gray, json!([{"$set":[51, 102, 204, 128]}])),
        call(gray, json!([5])),
        bar(json!([1, 2, 3, 255])),
        bar(json!({"$set":[1, 2, 3, 255]})),
        bar(json!("#ff112233")),
        bar(json!("")),
    ]);
    assert_eq!(rows[0], rows[1]);
    assert!(rows[0]["value"][0].is_number());
    assert_eq!(rows[2]["error"]["name"], "TypeError");
    assert_eq!(rows[3], rows[4]);
    assert!(rows[3].to_string().contains("#010203"));
    // A text is no color here. The other facts of the view must stay.
    for row in &rows[5..] {
        let row = row.to_string();
        assert!(
            row.contains("Unresolved native style value or unit"),
            "{row}"
        );
        assert!(row.contains(r#""opacity""#), "{row}");
    }
}

#[test]
fn surroundings_keep_facts_that_no_rule_reads() {
    let facts = "surroundings.withSurroundings";
    let fact = json!({"platform":"iOS","path":"unknown","value":{"a":1}});
    let safe = json!([{"platform":"Flutter","path":"widgets.SafeArea.left","value":true}]);
    let rows = run(vec![
        json!(["$let", ["fact", fact]]),
        json!(["$call", ["out", {"$export":facts}, [[{"$ref":"fact"}]]]]),
        call(facts, json!([safe, undefined()])),
        call(
            "surroundings.withStateBlocks",
            json!([[], [], logged("tables", json!(null))]),
        ),
    ]);
    assert_eq!(rows[1], json!({"value":[fact]}));
    assert_eq!(
        rows[2]["value"][0]["problem"],
        "It depends on the safe area of the screen, and the facts around the element do not include widgets.MediaQueryData.padding"
    );
    assert_eq!(rows[3], json!({"value":[]}));
}
