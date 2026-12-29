//! The room that a sheet offers to the content that has no size of its own.
use super::*;

fn view(kind: &str, given: V) -> V {
    json!({"type":kind,"arguments":given})
}
fn text_view() -> V {
    view("SwiftUICore.Text", json!({"_":"A"}))
}
/// Offer the room to each of these contents.
fn offered(cases: &[(V, V)]) -> Vec<(V, V)> {
    let mut steps = vec![call_as(
        "rules",
        "content.contentRules",
        json!(["macos", "SwiftUI.Sheet"]),
    )];
    for (content, given) in cases {
        steps.push(call_as(
            "room",
            "actions.widgets.offered",
            json!([content, reference("rules.exact.$offers"), given]),
        ));
        steps.push(text(reference("room")));
    }
    let rows = run(steps);
    assert!(value(&rows[0])["exact"].get("$offers").is_some());
    rows[1..]
        .chunks(2)
        .map(|pair| (value(&pair[0]).clone(), pair[1].clone()))
        .collect()
}
/// Each view takes the room on these axes, in this order.
fn check(cases: &[(V, &[&str])]) {
    let given: Vec<_> = cases
        .iter()
        .map(|(node, _)| (json!([node]), json!({})))
        .collect();
    for ((node, axes), (room, text)) in cases.iter().zip(offered(&given)) {
        assert_eq!(keys(&room, &text), *axes, "{node}");
    }
}

#[test]
fn a_view_takes_the_room_on_the_axes_on_which_it_has_no_size_of_its_own() {
    check(&[
        (view("SwiftUICore.Color", json!({})), &["wide", "high"]),
        (view("SwiftUI.List", json!({})), &["wide", "high"]),
        (view("SwiftUI.TextField", json!({})), &["wide"]),
        (
            view("SwiftUI.ScrollView", json!({"content":text_view()})),
            &["high"],
        ),
        (text_view(), &[]),
    ]);
}

#[test]
fn a_form_takes_the_room_only_in_its_grouped_style() {
    check(&[
        (view("SwiftUI.Form", json!({})), &[]),
        (
            view("SwiftUI.Form", json!({"formStyle":".grouped"})),
            &["wide", "high"],
        ),
    ]);
}

#[test]
fn a_stack_takes_what_its_views_take_and_a_spacer_takes_it_along_the_stack() {
    let stack = |kind, other: V| view(kind, json!({"content":[text_view(), other]}));
    let spacer = || view("SwiftUICore.Spacer", json!({}));
    check(&[
        (stack("SwiftUI.VStack", spacer()), &["high"]),
        (stack("SwiftUI.HStack", spacer()), &["wide"]),
        (
            stack("SwiftUI.VStack", view("SwiftUI.Slider", json!({}))),
            &["wide"],
        ),
    ]);
}

#[test]
fn a_frame_sets_the_size_or_lets_a_view_grow_without_an_end() {
    let framed =
        |kind: &str, frame: V| json!({"type":kind,"arguments":{},"facts":[{"value":frame}]});
    check(&[
        (framed("SwiftUICore.Color", json!({"width":200})), &["high"]),
        (
            framed("SwiftUICore.Text", json!({"maxWidth":"infinity"})),
            &["wide"],
        ),
    ]);
}

#[test]
fn a_view_that_lies_over_another_does_not_count() {
    let over = view("SwiftUICore.Color", json!({}));
    check(&[(
        json!({"type":"modified","children":[text_view(), over]}),
        &[],
    )]);
}

#[test]
fn a_sheet_that_is_fitted_to_its_content_offers_no_room() {
    let content = json!([view("SwiftUICore.Color", json!({}))]);
    let rooms = offered(&[
        (content.clone(), json!({"sizing":".page"})),
        (content, json!({"sizing":".fitted"})),
    ]);
    assert_eq!(rooms[0].0, json!({"wide":1,"high":1}));
    assert_eq!(rooms[1].0, json!({}));
}

#[test]
fn a_size_that_is_fitted_across_still_offers_its_height() {
    let content = json!([view("SwiftUI.List", json!({}))]);
    let sizing = |name: &str, of: &str, vertical: bool| {
        json!({"sizing":view(
            &format!("SwiftUI.PresentationSizing.{name}(horizontal:vertical:)"),
            json!({"self":of,"horizontal":true,"vertical":vertical}),
        )})
    };
    let rooms = offered(&[
        (content.clone(), sizing("fitted", "page", false)),
        (content.clone(), sizing("fitted", "fitted", false)),
        (content, sizing("sticky", "page", true)),
    ]);
    assert_eq!(rooms[0].0, json!({"high":1}));
    assert_eq!(rooms[1].0, json!({}));
    assert_eq!(rooms[2].0, json!({"wide":1,"high":1}));
}
