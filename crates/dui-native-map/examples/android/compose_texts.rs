//! Compose texts, annotated strings, inline content, fields and selections.
use super::*;

const COLOR: &str = "androidx.compose.ui.text.SpanStyle.color";

fn converted(kind: &str, arguments: V) -> V {
    call("convertWidget", json!(["compose", view(kind, arguments)]))
}

/// The words of a converted widget, its content before its slots.
fn text_of(node: &V) -> String {
    if let Some(text) = node.as_str() {
        return text.to_owned();
    }
    let slots = node["slots"].as_object().into_iter().flat_map(Map::values);
    let slots = slots.flat_map(|slot| slot.as_array().map_or(std::slice::from_ref(slot), |s| s));
    list(&node["content"])
        .iter()
        .chain(slots)
        .map(text_of)
        .collect()
}

fn text(value: V) -> V {
    converted("Text", json!({"text": value}))
}

#[test]
fn the_name_of_a_resource_is_not_its_text() {
    for kind in [
        "stringResource",
        "pluralStringResource",
        "stringArrayResource",
    ] {
        let named = view(kind, json!({"id": "R.string.files"}));
        same!(
            text(named.clone())["content"][0]["open"],
            [format!("The argument id of {kind} is not converted")]
        );
        let known = with(named, json!({"result": "3 files"}));
        assert_eq!(text_of(&text(known)), "3 files");
        let literal = view(kind, json!({"id": "Files"}));
        assert_eq!(text_of(&text(literal)), "Files");
    }
}

#[test]
fn a_text_has_what_its_builder_appended_in_the_line() {
    let append = |given: V| view("AnnotatedString.Builder.append", given);
    let built = |builder: V| text(view("buildAnnotatedString", json!({"builder": builder})));
    let part = json!({"text": "one two three", "start": 3, "end": 7});
    let result = json!(["Hello ", append(json!({"text": "world"})), append(part)]);
    assert_eq!(
        text_of(&built(json!({"result": result}))),
        "Hello world two"
    );
    same!(
        built(json!("code"))["content"][0]["open"],
        ["What the code in builder of buildAnnotatedString returns is not known"]
    );
}

#[test]
fn a_style_of_an_annotated_string_holds_in_its_range() {
    let location = json!({"file": "Main.kt", "line": 1, "column": 1, "start": 0, "end": 1});
    let styled = |value: V, start: i32, end: i32| {
        let from = json!({"syntax": "inline", "text": "SpanStyle", "location": location});
        let fact = json!({"platform": "Compose", "path": COLOR, "value": value, "from": from});
        let range = json!({"item": {"facts": [fact]}, "start": start, "end": end});
        view("AnnotatedString.Range", range)
    };
    let spans = json!([
        styled(json!([255, 0, 0, 255]), 0, 5),
        styled(json!([0, 0, 255, 255]), 3, 8)
    ]);
    let string = json!({"text": "Hello world", "spanStyles": spans});
    let string = view("AnnotatedString", string);
    let root = with(
        json!({"platform": "compose", "location": location}),
        view("Text", json!({"text": string})),
    );
    let screen = call("convertedScreen", json!([root]));
    let runs: Vec<_> = list(&screen["node"]["children"][0]["children"])
        .iter()
        .map(|run| {
            let own = if run["kind"] == "text" {
                run
            } else {
                &run["children"][0]
            };
            json!([
                own["parts"][0]["value"],
                last(run, "color")["value"]["value"]
            ])
        })
        .collect();
    same!(
        runs,
        [
            ["Hel", "#ff0000ff"],
            ["lo", "#0000ffff"],
            [" wo", "#0000ffff"],
            ["rld", null]
        ]
    );
}

#[test]
fn content_stands_in_the_line_of_a_text_in_a_box_of_the_size_of_its_placeholder() {
    let place = json!({"id": "icon", "alternateText": "[icon]"});
    let result = json!(["Tap ", view("appendInlineContent", place), " to go on"]);
    let string = view(
        "buildAnnotatedString",
        json!({"builder": {"result": result}}),
    );
    let with_icons = |icons: V| converted("Text", json!({"text": string, "inlineContent": icons}));
    let icon = |align: &str| {
        let align = format!("PlaceholderVerticalAlign.{align}");
        let size = json!({"width": sp(20), "height": sp(16), "placeholderVerticalAlign": align});
        let picture = view("Icon", json!({"imageVector": "Icons.Default.Add"}));
        let given =
            json!({"placeholder": view("Placeholder", size), "children": {"result": picture}});
        json!({"icon": view("InlineTextContent", given)})
    };
    let placed = with_icons(icon("TextTop"));
    let shown = &placed["content"][0]["content"][1];
    let style = &shown["style"];
    same!(
        [&style["width"], &style["height"], &style["verticalAlign"]],
        [20, 16, "text-top"]
    );
    assert_eq!(list(&shown["content"]).len(), 1);
    assert_eq!(text_of(&with_icons(json!({}))), "Tap [icon] to go on");
    same!(
        with_icons(icon("Center"))["open"],
        ["The argument inlineContent of Text is not a known part of the control"]
    );
}

#[test]
fn a_field_shows_its_text_as_the_apps_transformation_gives_it() {
    let state = view("TextFieldState", json!({"text": "5551234"}));
    for kind in ["BasicTextField", "TextField"] {
        let shown = json!({"state": state, "outputTransformation": {"result": "555-1234"}});
        assert_eq!(text_of(&converted(kind, shown)), "555-1234", "{kind}");
        let plain = converted(kind, json!({"state": state}));
        assert_eq!(text_of(&plain), "5551234", "{kind}");
    }
    let row = json!({"type": "Row", "children": ["No. ", "5551234"]});
    let decorated = json!({"state": state, "decorator": {"result": row}});
    assert_eq!(
        text_of(&converted("BasicTextField", decorated)),
        "No. 5551234"
    );
}

#[test]
fn the_selected_text_of_a_field_or_of_a_container_is_selected_on_the_screen() {
    let range = |start: i32, end: i32| view("TextRange", json!({"start": start, "end": end}));
    let value = json!({"text": "Hello", "selection": range(1, 3)});
    let value = json!({"value": view("TextFieldValue", value)});
    let field = converted("BasicTextField", value);
    let selection = &field["textSelection"];
    same!(
        [&selection["start"]["offset"], &selection["end"]["offset"]],
        [1, 3]
    );

    let selected = |kind: &str, state: V| {
        let content = json!([label("Hello"), label("world")]);
        let given = json!({"content": content, "state": view(kind, state)});
        converted("SelectionContainer", given)
    };
    let expected = json!({
        "start": {"node": "root.0.0", "offset": 3}, "end": {"node": "root.1.0", "offset": 2}
    });
    let remembered = "rememberSelectionState";
    for (kind, state) in [
        ("SelectionState", json!({"selection": range(3, 7)})),
        ("SelectionState.select", json!({"range": range(3, 7)})),
        (remembered, json!({"selectedTexts": ["lo", "wo"]})),
    ] {
        same!(selected(kind, state)["textSelection"], expected);
    }
    same!(selected(remembered, json!({}))["textSelection"], null);
    same!(
        selected("SelectionState", json!({"selectedTexts": ["l"]}))["open"],
        ["The selected range is not one of the text that is shown"]
    );
}
