//! Values that the application starts, snaps, stops or seeks, against what Compose shows:
//! scripts/platforms/compose-started.mjs records these in fixtures/native-motion/compose-started.json, and
//! crates/dui-core/tests/native_motion.rs plays the same animations with the sampler of the model.
use super::*;

fn rows() -> &'static V {
    &read("fixtures/native-motion/compose-started.json")["rows"]
}
fn from() -> V {
    json!({"syntax": "call", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn convert(fact: impl Js) -> V {
    let fact = json!(fact);
    convert_motion(
        json!([with(
            json!({"from": from(), "platform": "Compose"}),
            fact.clone()
        )]),
        json!({"target": "card"}),
    )
}
fn value_at(animation: &V, time: impl Js) -> V {
    let name = "scripts/platforms/started-values.mts#valueAt";
    call(name, json!([animation, time]))
}
#[test]
fn a_started_value_moves_as_compose_moves_it() {
    for row2 in list(&rows()) {
        let tolerance = or(&row2["tolerance"], &json!(0.001)).clone();
        let made3 = convert(&row2["facts"][0]);
        check(&made3["unresolved"], &json!([]), word(&row2["name"]));
        check(
            &json!(size(&made3["animations"])),
            &json!(1),
            word(&row2["name"]),
        );
        let times = list(&row2["at"]).iter().map(|row| num(&row[0]));
        let shown = played("started-values.valueAt", &made3["animations"][0], times);
        for (row4, value) in list(&row2["at"]).iter().zip(shown) {
            assert!(
                (num(&value) - num(&row4[1]["matrix"][4])).abs() < num(&tolerance),
                "{}, {} ms: {}, not {}",
                say(&row2["name"]),
                say(&row4[0]),
                say(&value),
                say(&row4[1]["matrix"][4])
            );
        }
    }
}

#[test]
fn the_recorded_rows_have_the_animations_that_the_converter_writes() {
    for row5 in list(&rows()) {
        check(
            &parsed(&json!(
                convert(&row5["facts"][0])["animations"].clone().to_string()
            )),
            &row5["animations"],
            word(&row5["name"]),
        );
    }
}

#[test]
fn a_started_value_without_the_facts_around_it_stays_unresolved() {
    let needs = json!({"values": "startedValues", "stopsAfterMs": "startedStop", "fraction": "startedFraction"});
    for row6 in list(&rows()) {
        for row7 in list(&pairs(&needs)) {
            let inner = (if truthy(&row6["facts"][0]["running"]) && row7[0] == "values" {
                json!("running")
            } else {
                undef()
            });
            if !known(&row6["facts"][0][word(&row7[0])])
                && !truthy(&inner)
                && !(row7[0] == "fraction" && known(&row6["facts"][0]["arguments"]["fraction"]))
            {
                continue;
            }
            let without = (if truthy(&inner) {
                with(
                    row6["facts"][0].clone(),
                    json!({"running": with(row6["facts"][0]["running"].clone(), json!({"values": undef()}))}),
                )
            } else {
                (if row7[0] == "fraction" && !known(&row6["facts"][0]["fraction"]) {
                    with(
                        row6["facts"][0].clone(),
                        json!({"arguments": with(row6["facts"][0]["arguments"].clone(), json!({"fraction": undef()}))}),
                    )
                } else {
                    with(row6["facts"][0].clone(), json!({(word(&row7[0])): undef()}))
                })
            });
            let made8 = convert(&without);
            check(
                &json!(size(&made8["animations"])),
                &json!(0),
                &format!("{} without {}", say(&row6["name"]), say(&row7[0])),
            );
            let field = format!("`{}`", word(&row7[0]));
            says(&made8["unresolved"][0]["reason"], &[&field]);
        }
    }
}

#[test]
fn a_value_of_the_running_application_comes_with_the_fact() {
    let target = json!({"reads": "AnchoredDraggableState.targetValue"});
    let fact = json!({"motion": "started", "call": "AnchoredDraggableKt.animateTo", "input": "translationX", "unit": "px", "values": {"from": 0, "to": target}});
    let made9 = convert(with(
        fact.clone(),
        json!({"given": {(word(&target["reads"])): 100}}),
    ));
    same!(value_at(&made9["animations"][0], 1000), 100);
    let made10 = convert(&fact);
    same!(
        json!([made10["animations"], made10["unresolved"][0]["reason"]]),
        [
            [],
            format!(
                "Only the running application has the value: {}",
                say(&target["reads"])
            )
        ]
    );
}

#[test]
fn only_a_spring_takes_the_speed_the_value_has_when_it_starts() {
    let fact = json!({"motion": "started", "call": "Animatable.animateTo", "input": "translationX", "unit": "px", "values": {"from": 0, "to": 100}, "velocity": 2000});
    let made11 = convert(with(
        fact.clone(),
        json!({"arguments": {"animationSpec": {"type": "tween", "arguments": {}}}}),
    ));
    says(
        &made11["unresolved"][0]["reason"],
        &["Only a spring starts with the speed"],
    );
}

#[test]
fn a_fling_without_the_speed_of_the_finger_stays_unresolved() {
    for row13 in list(&keep(&rows(), |row12| {
        holds(&row12["facts"][0]["call"], "ling") || holds(&row12["facts"][0]["call"], "Decay")
    })) {
        let made14 = convert(with(
            row13["facts"][0].clone(),
            json!({"velocity": undef()}),
        ));
        check(&made14["animations"], &json!([]), word(&row13["name"]));
        says(&made14["unresolved"][0]["reason"], &["speed at the start"]);
    }
}
