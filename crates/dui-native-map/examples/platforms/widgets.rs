//! Views of UIKit that move by themselves, against what UIKit shows of them:
//! scripts/platforms/uikit-motion.mjs records these in fixtures/native-motion/uikit-widgets.json.
use super::*;

fn gaps() -> &'static V {
    &read("rules/input/motion.v1.json")["gaps"]
}
fn rows() -> &'static V {
    &read("fixtures/native-motion/uikit-widgets.json")["rows"]
}
fn from() -> V {
    json!({"syntax": "call", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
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
fn fact_of(name: impl Js) -> V {
    let name = json!(name);
    find(&rows(), |row| equal(&row["name"], &name))["facts"][0].clone()
}
fn value_at(animation: &V, time: &V) -> V {
    let name = "scripts/platforms/play-motion.mts#valueAt";
    call(name, json!([animation, time]))
}
#[test]
fn the_views_have_the_values_that_uikit_shows() {
    for row3 in list(&rows()) {
        let made4 = convert(&row3["facts"]);
        check(&made4["unresolved"], &json!([]), word(&row3["name"]));
        for row5 in list(&row3["at"]) {
            let value = value_at(&made4["animations"][0], &row5[0]);
            if known(&row5[1]["opacity"]) {
                assert!(
                    (num(&value["alpha"]) - num(&row5[1]["opacity"])).abs() < 0.005,
                    "{} at {}: {}, not {}",
                    say(&row3["name"]),
                    say(&row5[0]),
                    say(&value["alpha"]),
                    say(&row5[1]["opacity"])
                );
            }
            if known(&row5[1]["width"]) {
                assert!(
                    (num(&value["length"]) - num(&row5[1]["width"])).abs() < 0.01,
                    "{} at {}: {}, not {}",
                    say(&row3["name"]),
                    say(&row5[0]),
                    num(&value["length"]),
                    say(&row5[1]["width"])
                );
            }
            if known(&row5[1]["picture"]) {
                check(
                    &value["start"],
                    &row3["facts"][0]["pictures"][num(&row5[1]["picture"]) as usize],
                    &format!("{} at {}", say(&row3["name"]), say(&row5[0])),
                );
            }
        }
    }
}

#[test]
fn a_progress_that_the_application_sets_stands_still() {
    let made6 = convert(json!([{"motion": "widget", "type": "UIPageControlProgress", "arguments": {"currentProgress": 0.25}}]))["animations"].clone();
    same!(
        json!([
            made6[0]["timing"]["paused"],
            num(&made6[0]["timing"]["delayMs"]) / num(&made6[0]["timing"]["durationMs"])
        ]),
        [true, -0.25]
    );
}

#[test]
fn a_sequence_over_a_picture_of_the_element_is_a_gap() {
    let made7 = convert(json!([with(
        fact_of("three pictures"),
        json!({"hasPicture": true})
    )]));
    same!(
        json!([made7["animations"], made7["unresolved"][0]["reason"]]),
        [[], gaps()["ownPicture"]]
    );
}
