//! The dimmed tint, the kept margins, turned bounds and the edges of the safe area of Apple
//! views, beside what UIKit and AppKit 26.5 gave for the same values.
use super::*;

const VIEW: &str = "UIKit.UIView.";
fn converted(platform: impl Js, facts: impl Js, around: impl Js) -> V {
    let around = preset(around, json!([]));
    let made = convert_case(json!({"platform": platform, "facts": facts, "around": around}));
    let part2 = or(&made[0], &json!({})).clone();
    let style = or(&part2["style"], &json!([])).clone();
    let open = or(&part2["open"], &json!([])).clone();
    with(object(&style), json!({"open": open, "on": part2["on"]}))
}
#[test]
fn a_dimmed_tint_is_the_gray_of_the_same_light() {
    fn tint(color: impl Js, mode: impl Js) -> V {
        let mode = preset(mode, "dimmed");
        converted(
            "iOS",
            json!([
                [format!("{VIEW}tintColor"), color],
                [format!("{VIEW}tintAdjustmentMode"), mode]
            ]),
            undef(),
        )["accentColor"]["value"]
            .clone()
    }
    let measured = json!({"255,0,0": "#828282", "0,255,0": "#dcdcdc", "0,0,255": "#464646", "255,255,0": "#f8f8f8", "128,128,128": "#808080", "230,153,51": "#ababab"});
    for row3 in list(&pairs(&measured)) {
        check(
            &tint(
                cat(&[
                    each_of(&split(&row3[0], ","), |v| json!(number(v))),
                    json!([255]),
                ]),
                undef(),
            ),
            &json!(format!("{}cc", say(&row3[1]))),
            word(&row3[0]),
        );
    }
    same!(tint(json!([255, 0, 0, 255]), "normal"), "#ff0000ff");
}

#[test]
fn a_view_keeps_the_margins_of_the_view_above_it_where_it_lies_inside() {
    fn sides(top: impl Js, left: impl Js, bottom: impl Js, right: impl Js) -> V {
        json!({"top": top, "left": left, "bottom": bottom, "right": right})
    }
    fn kept(own: impl Js, frame: impl Js) -> V {
        let facts = json!([
            [format!("{VIEW}preservesSuperviewLayoutMargins"), true],
            [format!("{VIEW}layoutMargins"), own],
            ["UIKit.UIStackView.isLayoutMarginsRelativeArrangement", true]
        ]);
        let around = json!([[format!("{VIEW}layoutMargins"), sides(20, 30, 20, 30)], [format!("{VIEW}frame"), frame], [format!("{VIEW}bounds"), {"width": 200, "height": 100}]]);
        let made4 = converted("iOS", &facts, &around);
        each_of(
            &json!([
                made4["paddingTop"],
                made4["paddingStart"],
                made4["paddingBottom"],
                made4["paddingEnd"]
            ]),
            |row5| row5["value"].clone(),
        )
    }
    let frame = json!({"x": 10, "y": 5, "width": 180, "height": 90});
    fn dp(value: &V) -> V {
        json!({"value": value, "unit": "dp"})
    }
    fn points(values: impl Js) -> V {
        let values = json!(values);
        sides(
            dp(&values[0]),
            dp(&values[1]),
            dp(&values[2]),
            dp(&values[3]),
        )
    }
    same!(kept(points(json!([8, 8, 8, 8])), &frame), [15, 20, 15, 20]);
    same!(kept(points(json!([50, 8, 8, 8])), &frame), [50, 20, 15, 20]);
    same!(
        kept(
            points(json!([8, 8, 8, 8])),
            json!({"x": 40, "y": 30, "width": 120, "height": 40})
        ),
        [8, 8, 8, 8]
    );
}

#[test]
fn turned_bounds_turn_the_content_about_the_corner_of_the_origin() {
    let made6 = converted(
        "macOS",
        json!([["AppKit.NSView.boundsRotation", 30]]),
        undef(),
    );
    same!(made6["on"], "content");
    same!(
        json!([
            made6["transform"]["operations"][0]["rotate"]["degrees"],
            made6["transformOriginY"]["value"]
        ]),
        [-30, 100]
    );
    same!(
        converted(
            "macOS",
            json!([["AppKit.NSView.boundsRotation", 0]]),
            undef()
        )["open"],
        []
    );
}

#[test]
fn edges_without_the_safe_area_say_nothing_of_an_open_keyboard() {
    let facts = json!([["SwiftUICore.View.edgesIgnoringSafeArea(_:)", "bottom"]]);
    let beside = |height: V| {
        converted(
            "iOS",
            &facts,
            json!([["UIKit.UIResponder.keyboardFrameEndUserInfoKey", {"x": 0, "y": 500, "width": 390, "height": height}]]),
        )
    };
    same!(
        beside(json!(0))["safeAreaInsets"]["value"],
        "container bottom"
    );
    says(&beside(json!(300))["open"][0], &["keyboard"]);
}

#[test]
fn private_content_is_marked_for_a_redaction() {
    let sensitive = json!(["SwiftUICore.View.privacySensitive(_:)", true]);
    same!(
        converted("iOS", json!([sensitive]), undef())["contentPrivacy"]["value"],
        "sensitive"
    );
    same!(
        converted(
            "macOS",
            json!([["SwiftUICore.View.privacySensitive(_:)", false]]),
            undef()
        )["contentPrivacy"]["value"],
        "none"
    );
}
