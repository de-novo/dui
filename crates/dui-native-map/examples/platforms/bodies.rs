//! Items that UIKit's physics move, against the places that UIKit gives them:
//! scripts/platforms/uikit-motion.mjs records these in fixtures/native-motion/uikit-bodies.json.
use super::*;

fn gaps() -> &'static V {
    &read("rules/input/motion.v1.json")["gaps"]
}
fn bodies() -> &'static V {
    &read("fixtures/native-motion/uikit-bodies.json")["rows"]
}
fn from() -> V {
    json!({"syntax": "call", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn bounds() -> V {
    json!({"width": 400, "height": 800})
}
fn fact_of(name: impl Js) -> V {
    let name = json!(name);
    find(&bodies(), |row3| equal(&row3["facts"]["name"], &name))["facts"].clone()
}
fn motion(fact: impl Js) -> V {
    let fact = json!(fact);
    convert_motion(
        json!([with(
            json!({"from": from(), "platform": "iOS", "motion": "bodies", "bounds": bounds(), "trigger": {"kind": "change"}}),
            fact.clone()
        )]),
        json!({"target": "card"}),
    )
}
fn not_converted() -> V {
    json!({"thrown rough": "stoppedSlide", "circle between circles": "stackedContact", "oval dropped": "turnedContact", "pair overlap": "overlapAtStart"})
}
/// An item that comes slowly to a boundary, or lies on one that moves, stops up to this far from
/// * where UIKit has it.
fn near() -> V {
    json!({"ref 1 0 12": 0.11, "circle on a circle": 0.04})
}
#[test]
fn items_are_where_uikit_has_them() {
    for row5 in list(&keep(&bodies(), |row4| {
        !truthy(&not_converted()[word(&row4["facts"]["name"])])
    })) {
        let places = body_places(
            with(
                json!({"platform": "iOS", "bounds": bounds()}),
                row5["facts"].clone(),
            ),
            &from_end(&row5["rows"], 1)[0],
        );
        for row7 in list(&keep(&row5["rows"], |row6| num(&row6[0]) >= 0.)) {
            let expected = slice(&row7, 1, None);
            let actual = flat(&each_of(&places[num(&row7[0]) as usize], |row8| {
                json!([row8[0], row8[1], (num(&row8[2]) * 180.) / PI])
            }));
            for (index, value) in list(&actual).iter().enumerate() {
                let turn = if index % 3 == 2 { 360. } else { f64::INFINITY };
                let off = (num(&value) - num(&expected[index])).abs() % turn;
                assert!(
                    off.min(turn - off)
                        < num(&or(&near()[word(&row5["facts"]["name"])], &json!(0.005)).clone()),
                    "{}, step {}: {}, not {}",
                    say(&row5["facts"]["name"]),
                    say(&row7[0]),
                    say(&actual),
                    say(&expected)
                );
            }
        }
    }
}

#[test]
fn a_movement_that_was_not_measured_is_a_gap() {
    for row9 in list(&pairs(&not_converted())) {
        let made10 = motion(fact_of(&row9[0]));
        check(&made10["animations"], &json!([]), word(&row9[0]));
        assert!(
            word(&made10["unresolved"][0]["reason"]).starts_with(word(&gaps()[word(&row9[1])])),
            "{}: {}",
            say(&row9[0]),
            say(&made10["unresolved"][0]["reason"])
        );
    }
    let made11 = fact_of("gravity");
    let endless = without(&made11, &["seconds"]);
    same!(
        motion(&endless)["unresolved"][0]["reason"],
        gaps()["endlessMovement"]
    );
}

#[test]
fn the_places_become_keyframes_of_the_transform() {
    let made12 = motion(fact_of("push off center"))["animations"].clone();
    same!(made12[0]["timing"]["durationMs"], 800);
    same!(
        each_of(&made12[0]["tracks"], |row13| row13["part"].clone()),
        ["translate", "rotate"]
    );
    let made15 = each_of(&made12[0]["tracks"], |row14| row14["keyframes"].clone());
    same!(
        json!([made15[0][0]["offset"], from_end(&made15[0], 1)["offset"]]),
        [0, 1]
    );
    assert!(
        size(&made15[0]) < 40. && size(&made15[1]) < 40.,
        "{} and {} keyframes",
        size(&made15[0]),
        size(&made15[1])
    );
}

#[test]
fn an_item_that_comes_to_rest_needs_no_length() {
    let made16 = fact_of("bounce");
    let bounce = without(&made16, &["seconds"]);
    let made17 = motion(&bounce)["animations"].clone();
    assert!(
        num(&made17[0]["timing"]["durationMs"]) > 1000.
            && num(&made17[0]["timing"]["durationMs"]) < 3000.,
        "{}",
        say(&made17[0]["timing"]["durationMs"])
    );
    let last = from_end(&made17[0]["tracks"][0]["keyframes"], 1)["value"].clone();
    let last = last.to_string();
    assert!(last.contains("148") || last.contains("149"), "{last}");
}

#[test]
fn a_group_with_a_circle_that_touches_something_is_a_gap() {
    let mut fact = fact_of("group dropped");
    fact["items"][0]["shape"] = json!("ellipse");
    assert!(
        word(&motion(&fact)["unresolved"][0]["reason"]).starts_with(word(&gaps()["dynamicShape"]))
    );
}

#[test]
fn the_shape_of_an_item_without_a_known_name_is_a_gap() {
    let mut fact = fact_of("circle thrown");
    fact["items"][0]["shape"] = json!("star");
    says(
        &motion(&fact)["unresolved"][0]["reason"],
        &["shape of the item is not known"],
    );
}
