//! Layer animations of Core Animation and keyframe tracks of SwiftUI, and what the converter says about those it cannot write.
//! crates/dui-core/tests/native_motion.rs compares the same animations with what was recorded.
use super::*;

fn gaps() -> &'static V {
    &read("rules/input/motion.v1.json")["gaps"]
}
fn recorded() -> V {
    flat(&each_of(
        &json!(["uikit-layers", "swiftui-tracks", "swiftui-customs"]),
        |name| read(&format!("fixtures/native-motion/{}.json", say(&name)))["rows"].clone(),
    ))
}
fn from() -> V {
    json!({"syntax": "modifier", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn convert(facts: impl Js) -> V {
    let facts = json!(facts);
    convert_motion(
        each_of(&facts, |fact| {
            with(json!({"from": from(), "platform": "iOS"}), fact.clone())
        }),
        json!({"target": "card"}),
    )
}
fn call(type_: impl Js, given: impl Js) -> V {
    let given = preset(given, json!({}));
    json!({"type": type_, "arguments": given})
}
fn size() -> V {
    json!({"width": 100, "height": 40})
}
fn transition(value: impl Js, more: impl Js) -> V {
    let more = json!(more);
    convert(json!([with(
        json!({"motion": "transition", "transition": value, "size": size()}),
        more.clone()
    )]))
}
fn reason(given2: impl Js) -> V {
    let given2 = json!(given2);

    same!(given2["animations"], []);
    given2["unresolved"][0]["reason"].clone()
}
fn plain(value: impl Js) -> V {
    let value = json!(value);
    parsed(&json!(value.clone().to_string()))
}
#[test]
fn the_recorded_layers_and_tracks_are_compared_with_the_animations() {
    for row3 in list(&recorded()) {
        check(
            &plain(&convert(&row3["facts"])["animations"]),
            &row3["animations"],
            word(&row3["name"]),
        );
    }
}

#[test]
fn samples_of_an_animation_begin_at_0_and_go_on_in_time() {
    fn sampled(samples: impl Js) -> V {
        convert(
            json!([{"motion": "animate", "input": "opacity", "values": {"from": 0, "to": 1}, "spec": call("CustomAnimation", json!({"samples": samples}))}]),
        )
    }
    let made4 = sampled(json!([[0, 0], [0.1, 0.7], [0.2, 0.9]]))["animations"].clone();
    same!(made4[0]["timing"]["durationMs"], 200);
    same!(
        made4[0]["timing"]["easing"]["points"],
        each_of(
            &json!([[0, 0], [0.5, 0.7], [1, 0.9], [1, 1]]),
            |row5| json!({"input": row5[0], "output": row5[1]})
        )
    );
    for samples in list(&json!([
        [[0.1, 0], [0.2, 1]],
        [[0, 0], [0.2, 0.5], [0.1, 1]]
    ])) {
        says(&reason(sampled(&samples)), &["order of time"]);
    }
    same!(reason(sampled(json!([[0, 1]]))), gaps()["noDuration"]);
}

#[test]
fn a_page_that_curls_is_a_gap() {
    let names = json!([
        "UIView.transitionCurlUp",
        "UIModalTransitionStyle.partialCurl",
        "UIViewController.Transition.partialCurl"
    ]);
    for name in list(&names) {
        same!(
            reason(transition(&name, undef())),
            format!("{}: {}", say(&gaps()["curl"]), say(&name))
        );
    }
}

#[test]
fn a_flip_needs_the_size_of_the_element() {
    let flip = call(
        "UIView.transition",
        json!({"duration": 1, "options": ["transitionFlipFromLeft"]}),
    );
    says(
        &reason(transition(&flip, json!({"size": undef()}))),
        &["size of the element"],
    );
}

#[test]
fn a_transition_without_a_named_way_shows_the_new_content_at_once() {
    let made6 = transition(
        call(
            "UIView.transition",
            json!({"duration": 1, "options": ["curveLinear"]}),
        ),
        undef(),
    );
    same!(json!([made6["animations"], made6["unresolved"]]), [[], []]);
}

fn track(keyframes: impl Js, initial_value: impl Js) -> V {
    let initial_value = preset(initial_value, 0);
    convert(
        json!([{"motion": "animate", "input": "transform.translation.x", "spec": call("KeyframeTrack", json!({"initialValue": initial_value, "keyframes": keyframes}))}]),
    )
}
fn cubic() -> V {
    call("CubicKeyframe", json!({"to": 3, "duration": 1}))
}
#[test]
fn a_cubic_keyframe_beside_a_curve_without_a_usable_speed_is_a_gap() {
    let curve = call(
        "UnitCurve.bezier",
        json!({"startControlPoint": {"x": 0.5, "y": 0.1}, "endControlPoint": {"x": 1, "y": 1}}),
    );
    same!(
        reason(track(
            json!([
                call(
                    "LinearKeyframe",
                    json!({"to": 1, "duration": 1, "timingCurve": curve})
                ),
                cubic()
            ]),
            undef()
        )),
        gaps()["keyframeSpeed"]
    );
}

#[test]
fn a_cubic_keyframe_needs_the_value_before_it() {
    same!(reason(track(json!([cubic()]), NULL)), gaps()["trackValues"]);
}
