//! The model applies the first transform of a list first (source model, `transform`). The platforms
//! write theirs in different orders, so a list is right when it puts a point where the platform does.
use super::*;

fn from() -> V {
    json!({"syntax": "inline", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn square() -> V {
    json!({"width": 100, "height": 100})
}
fn placed(facts: impl Js, point: impl Js, area: impl Js) -> V {
    let facts = json!(facts);
    let area = preset(area, square());
    let element = convert_element(each_of(&facts, |row| {
        let (platform, path) = word(&row[0]).split_once('/').expect("platform and path");
        with(
            with(
                json!({"platform": platform, "path": path, "value": row[1]}),
                (if truthy(&row[2]) {
                    json!({"unit": row[2]})
                } else {
                    json!({})
                }),
            ),
            json!({"from": from()}),
        )
    }));
    check(
        &or(&element["unresolvedStyle"], &json!([])).clone(),
        &json!([]),
        word(&facts[0][0]),
    );
    let made3 = find(&element["style"], |row2| row2["property"] == "transform")["value"].clone();
    each_of(&point_at(&made3["operations"], point, area), |value| {
        json!((num(value) * 1e6).round() / 1e6)
    })
}
const LAYER: &str = "Compose/androidx.compose.ui.graphics.GraphicsLayerScope.";
fn px(value: impl Js) -> V {
    json!({"value": value, "unit": "dp"})
}
/// A box that is twice as large, turned by a quarter and then moved by 10 to the right: the
/// point (1, 0) goes to (2, 0), (0, 2) and (10, 2).
fn views() -> V {
    json!({"an Android view": [["Android/R.attr.translationX", 10, "dp"], ["Android/R.attr.rotation", 90], ["Android/R.attr.scaleX", 2], ["Android/R.attr.scaleY", 2]], "a Compose layer": [[format!("{LAYER}translationX"), 10, "px"], [format!("{LAYER}rotationZ"), 90], [format!("{LAYER}scaleX"), 2], [format!("{LAYER}scaleY"), 2]], "React Native, the last one first": [["ReactNative/ViewStyle.transform", [{"translateX": px(10)}, {"rotate": {"value": 90, "unit": "deg"}}, {"scale": 2}]]], "Qt, the first one first": [["Qt/Item.transform", [{"type": "Scale", "xScale": 2, "yScale": 2}, {"type": "Rotation", "angle": 90}, {"type": "Translate", "x": 10}]]], "a WinUI CompositeTransform": [["WinUI/UIElement.RenderTransform", {"type": "CompositeTransform", "ScaleX": 2, "ScaleY": 2, "Rotation": 90, "TranslateX": 10}]], "WinUI properties": [["WinUI/UIElement.Translation", {"x": 10, "y": 0, "z": 0}], ["WinUI/UIElement.Rotation", 90], ["WinUI/UIElement.Scale", {"x": 2, "y": 2, "z": 2}]], "SwiftUI, each around those before": [["iOS/SwiftUICore.View.scaleEffect(_:anchor:)", {"scale": {"value": 2}}], ["iOS/SwiftUICore.View.rotationEffect(_:anchor:)", {"angle.degrees": {"value": 90}}], ["iOS/SwiftUICore.View.offset(x:y:)", {"x": px(10), "y": px(0)}]], "Compose modifiers, each around those after": [["Compose/androidx.compose.foundation.layout.OffsetKt.absoluteOffset", {"x": px(10), "y": px(0)}], ["Compose/androidx.compose.ui.draw.RotateKt.rotate", {"degrees": {"value": 90}}], ["Compose/androidx.compose.ui.draw.ScaleKt.scale", {"scale": {"value": 2}}]]})
}
#[test]
fn name_scales_turns_and_then_moves() {
    for row4 in list(&pairs(&views())) {
        same!(placed(&row4[1], json!([1, 0]), undef()), [10, 2]);
    }
}

#[test]
fn a_pivot_of_winui_and_qt_stays_where_it_is() {
    let pivot = json!([5, 7]);
    same!(
        placed(
            json!([["WinUI/UIElement.RenderTransform", {"type": "RotateTransform", "Angle": 90, "CenterX": 5, "CenterY": 7}]]),
            &pivot,
            undef()
        ),
        pivot
    );
    same!(
        placed(
            json!([["WinUI/UIElement.CenterPoint", {"x": 5, "y": 7, "z": 0}], ["WinUI/UIElement.Scale", {"x": 2, "y": 2, "z": 1}]]),
            &pivot,
            undef()
        ),
        pivot
    );
    same!(
        placed(
            json!([["Qt/Item.transform", [{"type": "Scale", "origin": {"x": 5, "y": 7}, "xScale": 2, "yScale": 3}]]]),
            &pivot,
            undef()
        ),
        pivot
    );
}

#[test]
fn a_view_that_turns_away_is_seen_from_the_eye_after_its_turn() {
    // The camera of a view is 8 inches of 72 points away; half a box of 100 turned by 60° ends
    // 25 from the axis and 43.3 behind the screen.
    let made5 = placed(
        json!([["Android/R.attr.rotationX", 60]]),
        json!([0, -50]),
        undef(),
    );
    assert!(
        (num(&made5[1]) + (25. / (1. + ((50. * (PI / 3.).sin()) / 576.)))).abs() < 1e-5,
        "{}",
        say(&made5[1])
    );
}

/// Where an ImageRenderer of macOS 26.5 draws the middles of marks at a tenth of each side of a
/// view in the middle of 240 points, from the top left mark clockwise.
fn turns() -> V {
    json!([[[120, 80], {"y": 1}, {}, [[70.41, 76.9], [149.23, 94.54], [149.23, 145.46], [70.41, 163.1]]], [[120, 80], {"y": 1}, {"anchorZ": 30}, [[59.97, 85.75], [132.03, 97.9], [132.03, 142.1], [59.97, 154.25]]], [[120, 80], {"y": 1}, {"perspective": 0.5}, [[77.79, 83.28], [152.5, 91.64]]], [[120, 80], {"y": 1}, {"perspective": 0.5, "anchor": [0, 0.5]}, [[68.89, 89], [124.12, 95.18]]], [[120, 80], {"x": 1, "y": 2, "z": 3}, {"anchorZ": 10, "perspective": 0.7, "anchor": [0, 0]}, [[61.49, 93.16], [122.6, 134.38], [100.81, 186.72], [29.5, 150.1]]], [[60, 160], {"y": 1}, {}, [[99.61, 49.16], [136.74, 61.62]]]])
}
fn marks() -> V {
    json!([[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]])
}
#[test]
fn a_swiftui_view_turned_in_depth_is_seen_from_its_longer_side() {
    for row6 in list(&turns()) {
        let anchor_z = or(&row6[2]["anchorZ"], &json!(0)).clone();
        let perspective = or(&row6[2]["perspective"], &json!(1)).clone();
        let anchor = or(&row6[2]["anchor"], &json!([0.5, 0.5])).clone();
        let mut turn = json!({"angle.degrees": {"value": 40}, "anchorZ": px(&anchor_z), "perspective": {"value": perspective}});
        for row7 in list(&pairs(&row6[1])) {
            turn[format!("axis.{}", word(&row7[0]))] = json!({"value": row7[1]});
        }
        let start = json!([
            120. - (num(&row6[0][0]) / 2.) + (num(&anchor[0]) * num(&row6[0][0])),
            120. - (num(&row6[0][1]) / 2.) + (num(&anchor[1]) * num(&row6[0][1]))
        ]);
        for (index, mark) in list(&row6[3]).iter().enumerate() {
            let sides = [&row6[0][0], &row6[0][1]];
            let point = [0, 1]
                .map(|side| (num(&marks()[index][side]) - num(&anchor[side])) * num(sides[side]));
            let found = placed(
                json!([[
                    "iOS/SwiftUICore.View.rotation3DEffect(_:axis:anchor:anchorZ:perspective:)",
                    turn
                ]]),
                point,
                json!({"width": sides[0], "height": sides[1]}),
            );
            let [x, y] =
                [0, 1].map(|side| num(&found[side]) + num(&start[side]) - num(&mark[side]));
            let away = x.hypot(y);
            assert!(
                away < 0.6,
                "{} mark {index} is {away} away from {mark}",
                json!([row6[1], anchor_z, perspective])
            );
        }
    }
}
