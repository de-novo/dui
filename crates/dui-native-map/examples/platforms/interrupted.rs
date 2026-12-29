//! Animations that start while another one moves the same property, against what UIKit shows:
//! scripts/platforms/uikit-motion.mjs records these in fixtures/native-motion/uikit-interrupted.json.
use super::*;

fn rows() -> &'static V {
    &read("fixtures/native-motion/uikit-interrupted.json")["rows"]
}
fn from() -> V {
    json!({"syntax": "call", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn number_in(value: impl Js) -> V {
    let value = json!(value);
    (if value["kind"] == "number" {
        value["value"].clone()
    } else {
        value["operations"][0]["translate"]["x"]["value"].clone()
    })
}
/// What the one animation gives its property at `time`, and whether that adds to another.
fn value_at(given2: impl Js, time: impl Js) -> V {
    let given2 = json!(given2);

    let made3 = between(&given2["tracks"][0], &given2["timing"], &time);
    let made5 = each_of(&json!([made3[0], made3[1]]), |row4| {
        number_in(&row4["value"])
    });
    json!(num(&made5[0]) + ((num(&made5[1]) - num(&made5[0])) * num(&made3[2])))
}
#[test]
fn an_animation_takes_over_where_uikit_lets_it() {
    for row7 in list(&keep(&rows(), |row6| {
        !known(&row6["facts"][0]["removedAfter"])
    })) {
        let made8 = row7["facts"].clone();
        let made9 = convert_motion(
            json!([with(
                json!({"from": from(), "platform": row7["platform"]}),
                row7["facts"][0].clone()
            )]),
            json!({"target": "card"}),
        );
        check(&made9["unresolved"], &json!([]), word(&row7["name"]));
        let is_place = made8[0]["input"] == "UIView.center.x";
        let adds = is_place && made8[0]["spec"]["type"] != "UIView.animateKeyframes";
        for row10 in list(&row7["at"]) {
            // The first animation goes on beside a second one that adds up.
            let under = (if adds {
                json!(
                    num(&made8[0]["values"]["to"])
                        + ((num(&row7["before"]) - num(&made8[0]["values"]["from"]))
                            * (0.6 - (num(&row10[0]) / 1000.)).max(0.))
                )
            } else {
                (if is_place {
                    made8[0]["values"]["to"].clone()
                } else {
                    json!(0)
                })
            });
            let value = num(&value_at(&made9["animations"][0], &row10[0])) + num(&under);
            assert!(
                (value - num(&row10[1])).abs() < 0.002,
                "{}, {} ms: {value}, not {}",
                say(&row7["name"]),
                say(&row10[0]),
                say(&row10[1])
            );
        }
    }
}

/// The value while the animation shows, on its way there or back.
fn repeated_at(given11: impl Js, time: impl Js) -> V {
    let given11 = json!(given11);

    let time = json!(time);
    let run = num(&time) / num(&given11["timing"]["durationMs"]);
    if run >= num(&or(&given11["timing"]["iterations"], &json!(1)).clone()) {
        return undef();
    }
    let is_back = given11["timing"]["direction"] == "alternate" && run.floor() % 2. == 1.;
    let passed = (run % 1.) * num(&given11["timing"]["durationMs"]);
    value_at(
        json!({"timing": given11["timing"], "tracks": given11["tracks"]}),
        (if is_back {
            num(&given11["timing"]["durationMs"]) - passed
        } else {
            passed
        }),
    )
}
#[test]
fn a_layer_has_its_own_value_again_when_its_animation_is_removed() {
    for row13 in list(&keep(&rows(), |row12| {
        known(&row12["facts"][0]["removedAfter"])
    })) {
        let made14 = convert_motion(
            json!([with(
                json!({"from": from(), "platform": row13["platform"]}),
                row13["facts"][0].clone()
            )]),
            json!({"target": "card"}),
        );
        check(&made14["unresolved"], &json!([]), word(&row13["name"]));
        for row15 in list(&row13["at"]) {
            let value = (if truthy(&json!(size(&made14["animations"]))) {
                or(
                    &repeated_at(&made14["animations"][0], &row15[0]),
                    &row13["before"],
                )
                .clone()
            } else {
                row13["before"].clone()
            });
            assert!(
                (num(&value) - num(&row15[1])).abs() < 0.002,
                "{}, {} ms: {}, not {}",
                say(&row13["name"]),
                say(&row15[0]),
                say(&value),
                say(&row15[1])
            );
        }
    }
}

#[test]
fn a_value_of_the_running_application_comes_with_the_fact() {
    let duration = json!({"reads": "UIViewControllerAnimatedTransitioning.transitionDuration"});
    let fact = json!({"from": from(), "platform": "iOS", "motion": "animate", "trigger": {"kind": "presence", "phase": "enter"}, "input": "UIView.alpha", "values": {"from": 0, "to": 1}, "spec": {"type": "UIView.animate", "arguments": {"withDuration": duration}}});
    let made16 = convert_motion(
        json!([with(
            fact.clone(),
            json!({"given": {(word(&duration["reads"])): 0.45}})
        )]),
        json!({"target": "card"}),
    );
    same!(made16["animations"][0]["timing"]["durationMs"], 450);
    let made17 = convert_motion(json!([fact]), json!({"target": "card"}));
    same!(
        json!([made17["animations"], made17["unresolved"][0]["reason"]]),
        [
            [],
            format!(
                "Only the running application has the value: {}",
                say(&duration["reads"])
            )
        ]
    );
}
