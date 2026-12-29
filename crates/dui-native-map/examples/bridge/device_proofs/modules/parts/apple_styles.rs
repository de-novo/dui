//! SwiftUI shape styles that depend on what is around the view.
use super::*;

const FOREGROUND: &str = "SwiftUICore.View.foregroundStyle(_:)";
const PROMINENCE: &str = "SwiftUICore.EnvironmentValues.backgroundProminence";

fn style(name: &str) -> V {
    json!({"api":format!("SwiftUICore.ShapeStyle.{name}")})
}
fn level(name: &str, of: V) -> V {
    let mut style = style(name);
    style["args"] = json!({"self":{"value":of}});
    style
}
/// Convert a background in this style, with these values around it.
fn background(value: V, around: &[(&str, V)]) -> V {
    let from = json!({"syntax":"inline","text":"app",
        "location":{"file":"app","line":1,"column":1,"start":0,"end":1}});
    let fact = |path: &str, held: V| {
        json!({"platform":"macOS","path":path,"value":held,"from":from,
            "environment":{"colorScheme":"light"}})
    };
    let around: V = around
        .iter()
        .map(|(path, held)| fact(path, held.clone()))
        .collect();
    call(
        "offline-styles.convertElement",
        json!([[fact(
            "SwiftUICore.View.background(_:ignoresSafeAreaEdges:)",
            json!({"style":{"value":value}})
        )], undefined(), {"around":around}]),
    )
}
/// The color of the background, or why it is not known.
fn painted(reply: &V) -> String {
    let found = value(reply);
    let open = list(&found["unresolvedStyle"]);
    match list(&found["style"]).first() {
        Some(color) => written(&color["value"]["value"]),
        None => written(&open.first().expect("a reason")["reason"]),
    }
}
fn has_reason(reply: &V, part: &str) {
    let text = painted(reply);
    assert!(text.contains(part), "{text}");
}

#[test]
fn a_level_counts_from_the_nearest_foreground_style_that_names_a_color() {
    let rows = run(vec![
        background(style("secondary"), &[(FOREGROUND, json!(RED))]),
        background(
            style("quinary"),
            &[(FOREGROUND, json!([RED, [0, 255, 0, 255]]))],
        ),
        background(
            style("primary"),
            &[
                (FOREGROUND, style("secondary")),
                (PROMINENCE, json!("standard")),
            ],
        ),
    ]);
    assert_eq!(painted(&rows[0]), "#ff000080");
    assert_eq!(painted(&rows[1]), "#00ff00ff");
    assert_eq!(painted(&rows[2]), "#000000d8");
}

#[test]
fn the_labels_of_a_prominent_background_are_white_those_of_a_color_stay_open() {
    let label = json!({"api":"SwiftUICore.Color.secondary"});
    let rows = run(vec![
        background(label.clone(), &[(PROMINENCE, json!("increased"))]),
        background(label, &[]),
        background(
            style("secondary"),
            &[(FOREGROUND, json!(RED)), (PROMINENCE, json!("increased"))],
        ),
    ]);
    assert_eq!(painted(&rows[0]), "#ffffffb3");
    assert_eq!(painted(&rows[1]), "#0000007f");
    has_reason(&rows[2], "prominent background is not measured");
}

#[test]
fn a_style_that_depends_on_what_is_around_the_view_names_what_is_missing() {
    let green = json!({"api":"SwiftUICore.Color.green"});
    let rows = run(vec![
        background(style("secondary"), &[]),
        background(style("tint"), &[]),
        background(level("secondary", level("secondary", green)), &[]),
        background(level("tertiary", style("windowBackground")), &[]),
    ]);
    has_reason(&rows[0], "do not include SwiftUICore.View.foregroundStyle");
    has_reason(&rows[1], "do not include SwiftUICore.View.tint");
    has_reason(&rows[2], "is one itself");
    has_reason(
        &rows[3],
        "tertiary level of windowBackground is not measured",
    );
}
