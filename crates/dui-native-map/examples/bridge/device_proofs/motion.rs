//! Motion facts of the live host: values that JSON has no form for, and objects that must come
//! back as the ones the source gave.
use super::*;

fn motion(facts: V) -> V {
    let facts: Vec<V> = facts
        .as_array()
        .expect("facts")
        .iter()
        .zip(1..)
        .map(|(fact, line)| {
            let mut fact = fact.clone();
            fact["from"] = json!({"syntax":"call","text":"α","location":{
                "file":"動き.kt","line":line,"column":1,"start":0,"end":3,
            }});
            fact
        })
        .collect();
    json!(["observeMotion", [facts]])
}
fn reason(row: &V) -> &str {
    row["result"]["unresolved"][0]["reason"]
        .as_str()
        .unwrap_or_default()
}

#[test]
fn values_without_a_json_form_do_not_bring_defaults_back() {
    let curve = |period: V| {
        let elastic = node("ElasticOutCurve", json!({"period":period}));
        motion(json!([{
            "platform":"Flutter","motion":"animate","input":"opacity","values":{"from":0,"to":1},
            "spec":node("ImplicitlyAnimatedWidget", json!({
                "duration":100,"curve":node("FlippedCurve", json!({"curve":elastic})),
            })),
        }]))
    };
    let rows = run(vec![
        curve(json!(0.4)),
        curve(json!({"$undefined":true})),
        curve(json!({"$callback":1})),
        curve(json!({"$number":"infinity"})),
        curve(json!({"$cycle":true,"type":"ElasticOutCurve"})),
    ]);
    assert_eq!(rows[0]["result"]["unresolved"], json!([]), "{}", rows[0]);
    for row in &rows[1..] {
        assert_eq!(reason(row), "A motion value is not known: period", "{row}");
        assert_eq!(row["result"]["animations"], json!([]));
    }
}

#[test]
fn sources_triggers_and_copied_nodes_are_the_objects_of_the_source() {
    let fade = |trigger: V, easing: &str| {
        json!({
            "platform":"Compose","motion":"animate","input":"alpha","values":{"from":0,"to":1},
            "spec":node("tween", json!({"easing":easing})),"trigger":trigger,
        })
    };
    let own = json!({"kind":"change","read":{"$callback":2}});
    let zoom = json!({
        "platform":"iOS","motion":"transition","backwards":false,"colorScheme":"dark",
        "transition":node("NavigationTransition.zoom", json!({
            "dimmingColor":"#ff440040",
            "dimmingVisualEffect":node("UIBlurEffect", json!({"style":"regular"})),
        })),
        "size":{"width":390,"height":844},"background":"#ffffff",
        "source":{
            "node":{"$callback":3},"x":12,"y":25,"width":34,"height":55,"cornerRadius":8,
            "background":"#ffffff",
        },
    });
    let rows = run(vec![
        motion(json!([
            fade(own.clone(), "LinearEasing"),
            fade(own.clone(), "不明"),
            fade(own, "LinearEasing"),
        ])),
        motion(json!([zoom])),
    ]);
    // Equal triggers of two facts stay apart: each animation has the one of its own fact.
    assert_eq!(rows[0]["own"], json!([[0, 0], [2, 2]]), "{}", rows[0]);
    assert_eq!(reason(&rows[0]), "The curve is not known: 不明");
    assert_eq!(rows[0]["result"]["animations"][1]["id"], "card/motion-2");
    let copies = rows[1]["copies"].as_array().expect("parts");
    assert!(copies.contains(&json!(0)), "{}", rows[1]);
}
