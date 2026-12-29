//! Where SwiftUI scrolls its content, and what moves beside the caret of a drop:
//! scripts/platforms/uikit-motion.mjs records these in fixtures/native-motion.
use super::*;

fn recorded(name: &str) -> &'static V {
    &read(&format!("fixtures/native-motion/{name}.json"))["rows"]
}
fn from() -> V {
    json!({"syntax": "call", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn convert(fact: impl Js) -> V {
    let fact = json!(fact);
    convert_motion(
        json!([with(
            json!({"from": from(), "platform": "iOS"}),
            fact.clone()
        )]),
        json!({"target": "card"}),
    )
}
#[test]
fn content_goes_where_swiftui_scrolls_it() {
    for row in list(&recorded("swiftui-scroll-places")) {
        let made2 = convert(&row["facts"][0])["animations"].clone();
        check(
            &made2[0]["timing"]["durationMs"],
            &json!(0),
            word(&row["name"]),
        );
        check(
            &from_end(&made2[0]["tracks"][0]["keyframes"], 1)["value"]["operations"][0]["translate"]
                ["y"]["value"],
            &json!(num(&row["facts"][0]["offset"]) - num(&row["at"][0][1])),
            word(&row["name"]),
        );
    }
    let made3 = recorded("swiftui-scroll-places")[0]["facts"].clone();
    same!(
        convert(with(
            made3[0].clone(),
            json!({"spec": {"type": "linear", "arguments": {"duration": 0.4}}})
        ))["animations"][0]["timing"]["durationMs"],
        400
    );
    let made4 = made3[0].clone();
    let unknown = without(&made4, &["offset"]);
    says(
        &convert(&unknown)["unresolved"][0]["reason"],
        &["The place and size of what scrolls are not known"],
    );
}

#[test]
fn a_view_moves_beside_the_caret_of_a_drop_on_its_spring() {
    let made5 = convert(json!({"motion": "change", "box": "position", "spec": {"type": "UITextCursorDropPositionAnimator.animate", "arguments": {}}}))["animations"].clone();
    for row6 in list(&recorded("uikit-carets")) {
        if !truthy(&row6["animated"]) {
            assert!(
                list(&row6["at"])
                    .iter()
                    .all(|row7| equal(&row7[1], &json!(1))),
                "{}",
                say(&row6["name"])
            );
            continue;
        }
        let best = farthest_at_best(&made5[0], &row6["at"], 25, 0.);
        assert!(best < 0.0015, "{}: {best}", say(&row6["name"]));
    }
}
