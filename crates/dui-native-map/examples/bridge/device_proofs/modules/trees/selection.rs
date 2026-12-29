//! What a text shows as selected, its cursor and the handles beside it.
use super::*;

fn screen(platform: &str, kind: &str, given: V) -> V {
    let root = root(platform, "a.swift", widget(kind, given));
    call("controls.controlScreen", json!([root, quiet()]))
}
fn area(given: V) -> V {
    screen(
        "ios",
        "UIKit.UITextView",
        with(json!({"isFirstResponder":true}), given),
    )
}
fn first_reason(screen: &V) -> &str {
    reasons(got(screen, "node"))[0]
}

#[test]
fn a_range_counts_utf_16_units_and_the_model_counts_bytes() {
    let [whole, half] = made([
        area(json!({"text":"네 😀 ok","selectedRange":{"location":2,"length":2}})),
        area(json!({"text":"네 😀 ok","selectedRange":{"location":3,"length":1}})),
    ]);
    let id = got(&whole, "node.children.0.id");
    assert_eq!(
        at(&whole, "textSelection"),
        Some(&json!({"start":{"node":id,"offset":4},"end":{"node":id,"offset":8}}))
    );
    assert_eq!(at(&half, "textSelection"), None);
    assert_says(first_reason(&half), "not one of the text");
}

#[test]
fn a_selection_goes_over_the_runs_of_a_text() {
    let part = |words: &str| widget("SwiftUICore.Text", json!({"_":words}));
    let [area] = made([area(
        json!({"attributedText":[part("Hello "),part("world")],"selectedRange":{"location":6,"length":2}}),
    )]);
    let id = got(&area, "node.children.1.children.0.id");
    assert_eq!(
        got(&area, "textSelection.start"),
        &json!({"node":id,"offset":0})
    );
    assert_eq!(
        got(&area, "textSelection.end"),
        &json!({"node":id,"offset":2})
    );
}

#[test]
fn a_field_without_the_keyboard_shows_no_selection_and_a_text_view_of_appkit_does() {
    let range = json!({"location":0,"length":2});
    let [away, appkit] = made([
        screen(
            "ios",
            "UIKit.UITextView",
            json!({"text":"Hello","selectedRange":range}),
        ),
        screen(
            "macos",
            "AppKit.NSTextView",
            json!({"string":"Hello","selectedRanges":[range]}),
        ),
    ]);
    assert_eq!(at(&away, "textSelection"), None);
    assert_eq!(at(&away, "node.unresolvedStyle"), None);
    assert!(got(&appkit, "textSelection").is_object());
}

#[test]
fn what_the_model_cannot_hold_is_reported() {
    let ranges = json!([{"location":0,"length":1},{"location":2,"length":1}]);
    let [several, empty] = made([
        area(json!({"text":"Hello","selectedRanges":ranges})),
        area(json!({"text":"Hello","selectedRange":{"location":2,"length":0}})),
    ]);
    assert_says(first_reason(&several), "one range");
    assert_says(first_reason(&empty), "selectedRange");
}

fn range(start: i32, end: i32) -> V {
    widget("TextRange", json!({"start":start,"end":end}))
}

#[test]
fn a_field_of_compose_shows_what_its_value_or_its_state_selects() {
    let value = widget(
        "TextFieldValue",
        json!({"text":"Hello","selection":range(0, 2)}),
    );
    let state = widget(
        "TextFieldState",
        json!({"initialText":"Hello","initialSelection":range(0, 2)}),
    );
    let fields = [json!({"value":value}), json!({"state":state})].map(|given| {
        ["TextField", "BasicTextField"].map(|kind| screen("compose", kind, given.clone()))
    });
    let [[a, b], [c, d]] = fields;
    for field in made([a, b, c, d]) {
        assert_eq!(maybe(&field, "textSelection.end.offset"), Some(&json!(2)));
        assert_eq!(at(&field, "node.unresolvedStyle"), None);
    }
}

#[test]
fn the_cursor_of_a_compose_field_is_known_only_behind_its_text() {
    let field = |offset, more| {
        let value = widget(
            "TextFieldValue",
            json!({"text":"Hello","selection":range(offset, offset)}),
        );
        screen("compose", "TextField", with(json!({"value":value}), more))
    };
    let source = widget("MutableInteractionSource", json!({"isFocused":true}));
    let focused = json!({"interactionSource":source});
    let [behind, inside, away] = made([
        field(5, focused.clone()),
        field(2, focused),
        field(2, json!({})),
    ]);
    assert_eq!(at(&behind, "node.unresolvedStyle"), None);
    assert_says(first_reason(&inside), "cursor");
    assert_eq!(at(&away, "node.unresolvedStyle"), None);
}

/// A controller of a Flutter field with its selection.
fn controller(text: &str, from: i32, to: i32) -> V {
    let selection = widget(
        "services.TextSelection",
        json!({"baseOffset":from,"extentOffset":to}),
    );
    widget(
        "widgets.TextEditingController",
        json!({"text":text,"selection":selection}),
    )
}

#[test]
fn a_field_of_flutter_shows_its_selection_while_it_has_the_focus() {
    let field = |more| {
        let own = json!({"controller":controller("Hello", 0, 2)});
        screen("flutter", "material.TextField", with(own, more))
    };
    let focus = widget("widgets.FocusNode", json!({"hasFocus":true}));
    let [focused, away] = made([field(json!({"focusNode":focus})), field(json!({}))]);
    assert_eq!(maybe(&focused, "textSelection.end.offset"), Some(&json!(2)));
    assert_eq!(at(&away, "textSelection"), None);
}

#[test]
fn the_cursor_of_a_flutter_field_stands_at_the_end_until_the_application_moves_it() {
    let field = |offset, more| {
        let own = json!({"hasFocus":true,"controller":controller("Ada", offset, offset)});
        screen("flutter", "material.TextField", with(own, more))
    };
    let [unset, end, moved] = made([
        field(-1, json!({})),
        field(3, json!({})),
        field(1, json!({})),
    ]);
    assert_eq!(at(&unset, "node.unresolvedStyle"), None);
    assert_eq!(at(&end, "node.unresolvedStyle"), None);
    assert_says(first_reason(&moved), "cursor");
    let red = "#ff0000";
    let carets = made(
        [
            json!({}),
            json!({"cursorColor":red}),
            json!({"cursorColor":red,"showCursor":false}),
            json!({"readOnly":true}),
            json!({"readOnly":true,"showCursor":true}),
        ]
        .map(|more| field(3, more)),
    );
    let colors = carets.each_ref().map(|screen| {
        styled(got(screen, "node"), "caretColor")
            .map(|color| got(color, "value").as_str().expect("a color"))
    });
    let clear = Some("#00000000");
    assert_eq!(colors, [None, Some(red), clear, clear, None]);
}

#[test]
fn the_handles_of_a_flutter_field_are_those_of_the_controls_that_it_is_given() {
    let cases = [
        (true, Some("materialTextSelectionControls"), vec!["drops"]),
        (
            true,
            Some("cupertinoTextSelectionHandleControls"),
            vec!["pins"],
        ),
        (true, Some("desktopTextSelectionControls"), vec![]),
        (true, None, vec![]),
        (false, Some("materialTextSelectionControls"), vec![]),
    ];
    let steps = cases.clone().map(|(shows, controls, _)| {
        let fact = |name: &str, value: V| json!({"platform":"Flutter","path":format!("widgets.EditableText.{name}"),"value":value,"from":{"syntax":"inline","text":"","location":place("a.swift")}});
        let mut facts = vec![fact("showSelectionHandles", json!(shows))];
        facts.extend(controls.map(|name| fact("selectionControls", json!(name))));
        call("style-facts.convertNativeStyles", json!([facts]))
    });
    for (rows, (shows, controls, expected)) in made(steps).iter().zip(cases) {
        let handles: Vec<_> = rows
            .as_array()
            .expect("styles")
            .iter()
            .map(|row| match at(row, "style") {
                Some(style) => got(style, "value.value"),
                None => got(row, "unresolvedStyle.reason"),
            })
            .collect();
        assert_eq!(handles, expected, "{shows} {controls:?}");
    }
}
