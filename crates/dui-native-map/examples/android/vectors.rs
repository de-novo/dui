//! Android's animated vectors and animated selectors: the converter still writes the
//! animations of fixtures/native-motion/android-vectors.json, whose values
//! crates/dui-core/tests/vector_motion.rs compares with what the Android host read, and it
//! names what it cannot convert.
use super::*;

fn rows() -> V {
    read("fixtures/native-motion/android-vectors.json")["rows"].take()
}

fn convert(fact: &V) -> V {
    let from = json!({
        "syntax": "theme", "text": "animated-vector",
        "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 15}
    });
    let base = json!({"from": from, "platform": "Android"});
    let fact = with(base, fact.clone());
    call(
        "scripts/platforms/convert-motion.mts#convertMotion",
        json!([[fact], {"target": "vector"}]),
    )
}

#[test]
fn the_converter_writes_the_animations_that_the_sampler_is_compared_with() {
    let rows = rows();
    assert!(!list(&rows).is_empty());
    for row in list(&rows) {
        let converted = convert(&row["fact"]);
        let name = word(&row["name"]);
        check(&converted["unresolved"], &json!([]), name);
        check(&converted["animations"], &row["animations"], name);
    }
}

/// One path animated by one animator.
fn path(given: V, values: V) -> V {
    let arguments = with(json!({"duration": "100"}), given);
    let animator = json!({"type": "objectAnimator", "arguments": arguments, "children": []});
    json!({
        "motion": "animatedVector",
        "targets": [{"name": "p", "animation": animator}],
        "nodes": {"p": {"id": "p", "type": "path", "values": values}}
    })
}

fn reason(fact: &V) -> V {
    convert(fact)["unresolved"][0]["reason"].take()
}

#[test]
fn an_animator_converts_only_what_android_would_run() {
    let shape = json!({"pathData": "M 0,0 l 1,0 z"});
    let drawn = |given: V| reason(&path(given, shape.clone()));
    says(
        &drawn(
            json!({"propertyName": "pathData", "valueFrom": "M 0,0 l 1,0 z", "valueTo": "M 0,0 L 1,0 z"}),
        ),
        &["cannot morph"],
    );
    says(
        &drawn(json!({
            "propertyName": "pathData",
            "valueFrom": "M 0,0 a 1 1 0 0 1 2 0", "valueTo": "M 0,0 a 2 2 0 0 1 2 0"
        })),
        &["arc"],
    );
    says(
        &reason(&path(
            json!({"propertyName": "trimPathEnd", "valueTo": "1"}),
            json!({}),
        )),
        &["valueFrom"],
    );
    says(
        &drawn(json!({"propertyName": "rotation", "valueTo": "1"})),
        &["no property of the node", "path.rotation"],
    );
    let fade = json!({"propertyName": "fillAlpha", "valueFrom": "0", "valueTo": "1"});
    says(
        &drawn(with(
            fade.clone(),
            json!({"interpolator": "@interpolator/own"}),
        )),
        &["resource of the application"],
    );
    let endless = path(with(fade, json!({"repeatCount": "-1"})), shape.clone());
    says(
        &reason(&with(endless, json!({"reversed": true}))),
        &["repeats without end"],
    );
    says(
        &reason(&json!({"motion": "animatedVector", "targets": []})),
        &["`nodes`"],
    );
}

#[test]
fn a_color_blends_as_argb_evaluator_blends_it_and_a_missing_start_is_the_nodes_own() {
    let converted = convert(&path(
        json!({"propertyName": "fillColor", "valueTo": "#80ff0000"}),
        json!({"fillColor": "#f00"}),
    ));
    let track = &converted["animations"][0]["tracks"][0];
    same!(
        track["interpolation"],
        {"space": {"space": "srgb"}, "separateAlpha": true, "gamma": 2.2}
    );
    same!(
        each(&track["keyframes"], "/value/value"),
        ["#ff0000ff", "#ff000080"]
    );
}

#[test]
fn the_two_axes_of_a_group_move_in_one_part_and_the_group_keeps_its_other_parts() {
    let axis = |name: &str, duration: &str| {
        let arguments =
            json!({"propertyName": name, "valueFrom": "0", "valueTo": "2", "duration": duration});
        json!({"type": "objectAnimator", "arguments": arguments, "children": []})
    };
    let group = |x: &str, y: &str| {
        let children = json!([axis("scaleX", x), axis("scaleY", y)]);
        let set = json!({"type": "set", "arguments": {}, "children": children});
        let values = json!({"rotation": "30", "translateX": "4"});
        convert(&json!({
            "motion": "animatedVector",
            "targets": [{"name": "g", "animation": set}],
            "nodes": {"g": {"id": "g", "type": "group", "values": values}}
        }))
    };
    let converted = group("100", "100");
    let tracks = &converted["animations"][0]["tracks"];
    let parts: Vec<_> = list(tracks)
        .iter()
        .map(|t| json!([t["part"], each(&t["keyframes"], "/value/operations/0")]))
        .collect();
    same!(
        parts,
        [
            ["scale", [{"scale": {"x": 0, "y": 0}}, {"scale": {"x": 2, "y": 2}}]],
            ["translate", []],
            ["rotate", []]
        ]
    );
    same!(tracks[2]["base"]["operations"], [{"rotate": {"degrees": 30}}]);
    says(
        &group("100", "200")["unresolved"][0]["reason"],
        &["different clocks"],
    );
}

#[test]
fn a_selector_runs_the_transition_between_its_two_items_backwards_on_the_way_back() {
    let transitions = json!([
        {"fromId": "a", "toId": "b", "reversible": "true", "drawable": "ab"},
        {"fromId": "c", "toId": "a", "drawable": "ca"}
    ]);
    let chosen = |transitions: &V, from: &str, to: &str| {
        call(
            "adapters/native-map/motion-assembly.mts#chosen",
            json!([transitions, from, to]),
        )
    };
    for (from, to, reversed) in [("a", "b", false), ("b", "a", true)] {
        same!(
            chosen(&transitions, from, to),
            {"transition": transitions[0], "reversed": reversed}
        );
    }
    assert!(!known(&chosen(&transitions, "a", "c")));
    // One written later for the same two items takes the place of the reversed one.
    let own = json!({"fromId": "b", "toId": "a", "drawable": "ba"});
    let later = json!([transitions[0], transitions[1], own]);
    same!(chosen(&later, "b", "a"), {"transition": own, "reversed": false});
    let none = convert(&json!({
        "motion": "animatedSelector", "transitions": transitions, "fromId": "a", "toId": "c"
    }));
    same!([&none["animations"], &none["unresolved"]], [[], []]);
    let rows = rows();
    let mut rows = list(&rows).iter();
    let row = rows.find(|row| row["fact"]["motion"] == "animatedSelector");
    let fact = row.expect("a selector")["fact"].clone();
    says(
        &reason(&with(fact, json!({"shown": undef()}))),
        &["`shown`"],
    );
}
