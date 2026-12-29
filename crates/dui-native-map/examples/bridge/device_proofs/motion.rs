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
        curve(json!({"$whole":1})),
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

#[test]
fn undefined_entries_functions_and_half_characters_are_no_values() {
    let unset = json!({"$undefined":true});
    let press = |at: V| {
        json!({
            "platform":"Flutter","motion":"widget","type":"InkSplash",
            "arguments":{"color":"#0000ff","containedInkWell":true,"radius":40},
            "press":{"at":at,"held":true},
        })
    };
    let pictures = |durations: V| {
        json!({
            "platform":"Android","motion":"pictures","pictures":["#111111","#222222"],
            "spec":node("animation-list", json!({"durations":durations})),
        })
    };
    let window = |styles: V| {
        json!({
            "platform":"Android","motion":"navigation","windowAnimationStyle":"App",
            "attribute":"activityOpenEnterAnimation","styles":styles,"window":[360,640],
        })
    };
    let tween = |easing: V| {
        json!({
            "platform":"Compose","motion":"animate","input":"alpha","values":{"from":0,"to":1},
            "spec":node("tween", json!({"easing":easing})),
        })
    };
    let time = "The time of each picture is not known";
    let cases = [
        (
            press(json!([-30, unset])),
            "The place of the press is known only in playback",
        ),
        (
            press(json!([unset, -6])),
            "The place of the press is known only in playback",
        ),
        (pictures(json!([unset, 100])), time),
        (
            window(json!({"App":{"$callback":1}})),
            "The window animation style is a fact of the application: App",
        ),
        (
            tween(json!({"$unit":0xd800})),
            "The curve is not known: \u{fffd}",
        ),
    ];
    let (facts, reasons): (Vec<V>, Vec<&str>) = cases.into_iter().unzip();
    let rows = run(facts
        .into_iter()
        .map(|fact| motion(json!([fact])))
        .collect());
    for (row, expected) in rows.iter().zip(reasons) {
        assert_eq!(reason(row), expected, "{row}");
        assert_eq!(row["result"]["animations"], json!([]));
    }
}

#[test]
fn a_popup_that_says_it_has_no_anchor_is_shown() {
    let popup = |more: V| {
        let mut fact = json!({
            "platform":"Android","motion":"popupTransition","attribute":"popupEnterTransition",
            "items":{"popupEnterTransition":"fade"},"size":[12,20],"density":2,
            "transitions":{"fade":node("fade", json!({"duration":12}))},
        });
        if !more.is_null() {
            fact["epicenter"] = more["anchor"].clone();
        }
        motion(json!([fact]))
    };
    let rows = run(vec![
        popup(json!({"anchor":{"$undefined":true}})),
        popup(json!({"anchor":null})),
        popup(V::Null),
    ]);
    for row in &rows[..2] {
        assert_eq!(
            row["result"]["animations"].as_array().map(Vec::len),
            Some(1),
            "{row}"
        );
    }
    assert!(reason(&rows[2]).contains("anchor"), "{}", rows[2]);
}
