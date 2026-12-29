//! Flutter 3.50.4 text selections, cursors and selection handles through the
//! complete conversion, including parts and inputs that change nothing.
use super::scroll::{convert, open, shown};
use super::*;

/// The screen of a focused text field with a controller.
fn field(kind: &str, selection: V, given: V) -> V {
    let value = node(
        "services.TextEditingValue",
        ordered! {"text": "A😀B", "selection": selection},
    );
    let mut args = json!({
        "hasFocus": true,
        "controller": node(
            "widgets.TextEditingController.fromValue",
            json!({ "value": value }),
        ),
    });
    for (key, value) in given.as_object().expect("arguments") {
        args[key] = value.clone();
    }
    call(
        "controls.controlScreen",
        json!([
            {"platform":"flutter","location":{"file":"app.dart","line":1,"column":1},"type":kind,"arguments":args},
            {"$log":"convert","fresh":{"style":[],"unresolvedStyle":[]}}
        ]),
    )
}
const FIELDS: [&str; 4] = [
    "material.TextField",
    "material.TextFormField",
    "cupertino.CupertinoTextField",
    "cupertino.CupertinoTextField.borderless",
];
fn selection(base: i32, extent: i32) -> V {
    node(
        "services.TextSelection",
        ordered! {"baseOffset": base, "extentOffset": extent},
    )
}
fn position(library: &str, offset: i32) -> V {
    let position = node(format!("{library}.TextPosition"), json!({"offset":offset}));
    node(
        "services.TextSelection.fromPosition",
        json!({ "position": position }),
    )
}
fn reason(screen: &V) -> &str {
    items(&screen["node"], "unresolvedStyle")
        .first()
        .and_then(|d| d["reason"].as_str())
        .unwrap_or_default()
}

#[test]
fn controller_selections_count_utf_16_offsets_and_follow_focus() {
    let mut checks = Checks::default();
    let blurred = || json!({"hasFocus":false});
    for kind in FIELDS
        .into_iter()
        .chain(["cupertino.CupertinoSearchTextField"])
    {
        checks.then(
            vec![
                field(kind, selection(3, 1), json!({})),
                field(kind, selection(3, 1), blurred()),
                field(kind, selection(2, 3), json!({})),
                field(kind, position("dart:ui", -1), json!({})),
                field(kind, position("dart:ui", 4), json!({})),
                field(kind, position("dart:ui", 1), json!({})),
                field(kind, position("dart:ui", 1), blurred()),
                field(kind, position("app", 4), json!({})),
            ],
            move |r| {
                let id = items(&r[0]["node"]["control"]["slots"], "text")
                    .first()
                    .expect("text");
                assert_eq!(
                    r[0]["textSelection"],
                    json!({"start":{"node":id,"offset":1},"end":{"node":id,"offset":5}}),
                    "{kind}"
                );
                assert!(absent(&r[1], "textSelection"));
                assert!(reason(&r[2]).contains("not one of the text"), "{}", r[2]);
                for at in [3, 4, 6] {
                    assert!(absent(&r[at]["node"], "unresolvedStyle"), "{kind} {at}");
                }
                assert!(reason(&r[5]).contains("cursor"), "{}", r[5]);
                assert!(!items(&r[7]["node"], "unresolvedStyle").is_empty());
            },
        );
    }
    checks.finish();
}

#[test]
fn a_hidden_cursor_overrides_its_color_but_does_not_hide_the_selection() {
    let color = "#336699";
    let clear = "#00000000";
    let mut checks = Checks::default();
    for kind in FIELDS {
        for (more, expected) in [
            (json!({}), vec![]),
            (json!({"cursorColor":color}), vec![color]),
            (json!({"readOnly":true,"cursorColor":color}), vec![clear]),
            (json!({"showCursor":false,"cursorColor":color}), vec![clear]),
            (
                json!({"readOnly":true,"showCursor":true,"cursorColor":color}),
                vec![color],
            ),
        ] {
            let collapsed = node("services.TextSelection.collapsed", json!({"offset":4}));
            checks.then(vec![field(kind, collapsed, more)], move |r| {
                let node = &r[0]["node"];
                assert!(absent(node, "unresolvedStyle"), "{kind}");
                let carets: Vec<_> = items(node, "style")
                    .iter()
                    .filter(|d| d["property"] == "caretColor")
                    .map(|d| d["value"]["value"].clone())
                    .collect();
                assert_eq!(carets, expected);
            });
        }
        checks.then(
            vec![field(kind, selection(0, 1), json!({"showCursor":false}))],
            |r| assert_eq!(r[0]["textSelection"]["end"]["offset"], 1),
        );
    }
    checks.finish();
}

#[test]
fn only_standard_controls_on_a_visible_handle_supply_its_shape() {
    let handles = "widgets.EditableText.showSelectionHandles";
    let shown_handles = || json!([handles, true]);
    let controls = |v: V| json!(["widgets.EditableText.selectionControls", v]);
    let mut checks = Checks::default();
    for (library, name, expected) in [
        ("material", "Material", "drops"),
        ("cupertino", "Cupertino", "pins"),
    ] {
        for variant in ["TextSelectionControls", "TextSelectionHandleControls"] {
            for v in [
                node(format!("{library}.{name}{variant}"), json!({})),
                json!(format!("{library}.{library}{variant}")),
            ] {
                checks.then(
                    vec![
                        convert(vec![shown_handles(), controls(v.clone())]),
                        convert(vec![controls(v.clone()), json!([handles, false])]),
                        convert(vec![controls(v)]),
                    ],
                    move |r| {
                        let shape = shown(&r[0], "selectionHandles", None);
                        assert_eq!(shape, Some(&json!(expected)));
                        assert_eq!((&r[1], &r[2]), (&json!([]), &json!([])));
                    },
                );
            }
        }
    }
    checks.then(vec![convert(vec![shown_handles()])], |r| {
        assert_eq!(r[0], json!([]))
    });
    for name in [
        "material.DesktopTextSelectionControls",
        "cupertino.CupertinoDesktopTextSelectionControls",
    ] {
        checks.then(
            vec![convert(vec![
                shown_handles(),
                controls(node(name, json!({}))),
            ])],
            |r| assert_eq!(r[0], json!([])),
        );
    }
    let cursor = |v: V| {
        convert(vec![json!([
            "rendering.RenderEditable.showCursor",
            node("foundation.ValueNotifier", json!({ "_": v }))
        ])])
    };
    let custom = node("app.MaterialTextSelectionControls", json!({}));
    checks.then(
        vec![
            convert(vec![shown_handles(), controls(custom)]),
            cursor(json!(false)),
            cursor(json!(true)),
            cursor(json!("false")),
        ],
        |r| {
            assert!(open(&r[0]));
            assert_eq!(shown(&r[1], "caretColor", None), Some(&json!("#00000000")));
            assert_eq!(r[2], json!([]));
            assert!(open(&r[3]));
        },
    );
    checks.finish();
}
