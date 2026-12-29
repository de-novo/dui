//! The titles and states that an AppKit button shows.
use super::*;

/// The arguments that remain for each button, in their order.
fn check(cases: &[(&str, &[&str])]) {
    let rows = run(cases
        .iter()
        .flat_map(|(given, _)| {
            let view =
                json!({"platform":"macos","type":"AppKit.NSButton","arguments":ordered(given)});
            [
                call_as("button", "actions.widgets.prepare", json!([view])),
                text(reference("button.arguments")),
            ]
        })
        .collect());
    for ((given, names), pair) in cases.iter().zip(rows.chunks(2)) {
        let shown = &value(&pair[0])["arguments"];
        assert_eq!(keys(shown, &pair[1]), *names, "{given}");
    }
}

#[test]
fn shows_the_other_title_when_exactly_one_of_the_two_sets_has_the_contents_in_it() {
    check(&[
        (
            r#"{"alternateTitle":"On","buttonType":"toggle"}"#,
            &["buttonType"],
        ),
        (
            r#"{"alternateTitle":"On","buttonType":"toggle","state":"on"}"#,
            &["alternateTitle", "buttonType"],
        ),
        (
            r#"{"alternateTitle":"On","buttonType":"toggle","isHighlighted":true}"#,
            &["alternateTitle", "buttonType", "isHighlighted"],
        ),
        (
            r#"{"alternateTitle":"On","buttonType":"toggle","state":"on","isHighlighted":true}"#,
            &["buttonType", "isHighlighted"],
        ),
        (
            r#"{"alternateTitle":"On","buttonType":"pushOnPushOff","state":"on"}"#,
            &["buttonType", "state"],
        ),
    ]);
}

#[test]
fn leaves_out_a_state_that_the_button_does_not_show() {
    check(&[
        (
            r#"{"isHighlighted":true,"highlightsBy":[]}"#,
            &["highlightsBy"],
        ),
        (
            r#"{"isHighlighted":true,"highlightsBy":"pushInCellMask"}"#,
            &["isHighlighted", "highlightsBy"],
        ),
        (
            r#"{"checkboxWithTitle":"A","state":"on"}"#,
            &["checkboxWithTitle", "state"],
        ),
        (
            r#"{"bezelStyle":"disclosure","state":"on"}"#,
            &["bezelStyle", "state"],
        ),
    ]);
}
