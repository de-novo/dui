//! Flutter 3.50.4 button and icon styles. Bundles match the direct inputs that
//! scripts/platforms/flutter-host/test/dressed.dart records for the control.
use super::*;

pub(super) fn fact(name: &str, value: V) -> V {
    flutter_fact(&format!("material.{name}"), value, name, "control.dart", 7)
}
fn stateful(name: &str, value: V, state: &str) -> V {
    with(&fact(name, value), "state", state)
}
pub(super) fn build(kind: &str, args: V, facts: Vec<V>) -> V {
    control(place("control.dart", 7), kind, args, facts)
}
fn button(kind: &str, facts: &[&V]) -> V {
    build(
        &format!("material.{kind}"),
        ordered! {"child": "Go", "onPressed": true},
        facts.iter().map(|&f| f.clone()).collect(),
    )
}
pub(super) fn font(size: i32) -> V {
    json!({ "fontSize": dp(size) })
}
fn text_style(n: i32) -> V {
    json!({"textStyle":{"value":font(n)}})
}
fn wrapped(n: i32) -> V {
    json!({"style":{"value":text_style(n)}})
}
/// The same source with another input of the same library.
pub(super) fn direct(outer: &V, path: &str, value: V) -> V {
    let moved = with(outer, "path", format!("material.{path}"));
    with(&moved, "value", value)
}
/// The recorded widget and its facts, each with a source.
pub(super) fn host(variant: &str) -> (impl Fn(Vec<V>) -> V, Vec<V>) {
    let tree = recorded(variant);
    let inputs = items(&tree, "facts")
        .iter()
        .map(|f| sourced(f, fact(variant, f["value"].clone())))
        .collect();
    let show = move |facts| {
        let kind = tree["type"].as_str().expect("type");
        build(kind, tree["arguments"].clone(), facts)
    };
    (show, inputs)
}

fn component_theme(name: &'static str) {
    let own_theme = format!("ThemeData.{}{}Theme", name[..1].to_lowercase(), &name[1..]);
    let theme = fact(&own_theme, wrapped(20));
    let mut checks = Checks::default();
    for n in [20, 23] {
        for source in [
            fact(&own_theme, wrapped(n)),
            fact(&format!("{name}Theme.data"), wrapped(n)),
            fact(&format!("{name}ThemeData.style"), text_style(n)),
            fact("ButtonStyleButton.style", text_style(n)),
        ] {
            let plain_source = direct(&source, "ButtonStyle.textStyle", font(n));
            checks.then(
                vec![button(name, &[&source]), button(name, &[&plain_source])],
                move |r| {
                    assert_eq!(r[0], r[1]);
                    let label = part(&r[0], "label");
                    let size = label
                        .iter()
                        .find(|d| d["property"] == "fontSize")
                        .expect("size");
                    assert_eq!(
                        size["value"],
                        json!({"kind":"length","value":n,"unit":"dp"})
                    );
                    assert_eq!(size["from"], source["from"]);
                    assert!(absent(&r[0], "style"));
                },
            );
        }
    }
    let own = fact("ButtonStyle.textStyle", json!({"fontWeight":{"value":700}}));
    for inputs in [[&own, &theme], [&theme, &own]] {
        checks.then(vec![button(name, &inputs), button(name, &[&own])], |r| {
            assert_eq!(r[0], r[1]);
            assert!(
                part(&r[0], "label")
                    .iter()
                    .any(|d| d["property"] == "fontWeight" && d["value"]["value"] == 700)
            );
        });
    }
    let unset = fact(
        "ButtonStyleButton.style",
        json!({"textStyle":{"value":null}}),
    );
    let empty = fact(&format!("{name}Theme.data"), json!({}));
    checks.then(
        vec![
            button(name, &[&theme, &unset]),
            button(name, &[&theme]),
            button(name, &[&theme, &empty]),
            button(name, &[]),
        ],
        |r| {
            assert_eq!(r[0], r[1]);
            assert_eq!(r[2], r[3]);
            assert!(part(&r[3], "label").is_empty());
        },
    );
    checks.finish();
}
#[test]
fn filled_button_selects_the_shared_label_style_from_its_own_theme() {
    component_theme("FilledButton");
}
#[test]
fn text_button_selects_the_shared_label_style_from_its_own_theme() {
    component_theme("TextButton");
}
#[test]
fn elevated_button_selects_the_shared_label_style_from_its_own_theme() {
    component_theme("ElevatedButton");
}
#[test]
fn outlined_button_selects_the_shared_label_style_from_its_own_theme() {
    component_theme("OutlinedButton");
}

#[test]
fn state_text_keeps_its_state_and_a_bad_value_or_unrelated_receiver_never_paints() {
    let hover = stateful("ThemeData.textButtonTheme", wrapped(27), "hovered");
    let mut checks = Checks::default();
    checks.then(
        vec![
            button("TextButton", &[&hover]),
            button(
                "TextButton",
                &[&direct(&hover, "ButtonStyle.textStyle", font(27))],
            ),
        ],
        |r| {
            assert_eq!(r[0], r[1]);
            assert!(items(&r[0]["control"], "parts").iter().any(|p| {
                p["part"] == "label" && items(p, "state").contains(&json!("hovered"))
            }));
        },
    );
    for bad in [
        fact("ThemeData.filledButtonTheme", wrapped(25)),
        fact("ButtonStyleButton.style", json!({"textStyle":42})),
        fact(
            "TextButtonThemeData.style",
            json!({"textStyle":{"value":{"fontSize":{"value":"bad","unit":"dp"}}}}),
        ),
        with(&hover, "unit", "dp"),
    ] {
        checks.then(vec![button("TextButton", &[&bad])], move |r| {
            assert!(
                !part(&r[0], "label")
                    .iter()
                    .any(|d| d["property"] == "fontSize" && d["value"]["kind"] == "length")
            );
            assert!(reports(&r[0], &bad), "{}", r[0]);
        });
    }
    let framed = |input: &str| {
        vec![
            call_as(
                "framed",
                "flutter.withFlutterStyles",
                json!([reference(input), "button"]),
            ),
            same(reference("framed"), reference(input)),
        ]
    };
    checks.then(
        vec![
            hold("hover", hover),
            hold(
                "missing",
                json!({"platform":"flutter","facts":[reference("hover")]}),
            ),
            hold(
                "wrong",
                json!({"platform":"flutter","facts":[reference("hover")],"type":"app.TextButton"}),
            ),
        ],
        |_| (),
    );
    checks.then(framed("missing"), |r| assert_eq!(r[1], true));
    checks.then(framed("wrong"), |r| assert_eq!(r[1], true));
    checks.finish();
}

#[test]
fn an_invalid_holder_is_reported_without_displacing_the_label_of_another_state() {
    let focus = stateful("ThemeData.textButtonTheme", wrapped(23), "focused");
    let mut checks = Checks::default();
    for state in ["hovered", "disabled", "hovered/focused"] {
        let malformed = stateful("ButtonStyleButton.style", json!({"textStyle":42}), state);
        let held = reference("malformed");
        for inputs in [[&focus, &held], [&held, &focus]] {
            let from = malformed["from"].clone();
            checks.then(
                vec![
                    hold("malformed", malformed.clone()),
                    button("TextButton", &inputs),
                    button("TextButton", &[&focus]),
                    show(reference("malformed.state")),
                ],
                move |r| {
                    let parts = r[2]["control"].get("parts");
                    assert_eq!(r[1]["control"].get("parts"), parts);
                    assert_eq!(
                        r[1]["unresolvedStyle"],
                        json!([with(
                            &from,
                            "reason",
                            "Invalid Flutter control style member"
                        )])
                    );
                    assert_eq!(r[3], state);
                },
            );
        }
    }
    checks.finish();
}

#[test]
fn a_widget_state_property_all_reproduces_the_recorded_button_text_label() {
    let (show, inputs) = host("button_text");
    let all = node(
        "widgets.WidgetStatePropertyAll",
        json!({"value":{"value":inputs[0]["value"]}}),
    );
    let bundle = direct(
        &inputs[0],
        "ButtonStyleButton.style",
        json!({"textStyle":{"value":all}}),
    );
    let mut checks = Checks::default();
    checks.then(vec![show(vec![bundle]), show(inputs)], |r| {
        assert_eq!(r[0], r[1]);
        assert!(
            part(&r[0], "label")
                .iter()
                .any(|d| d["property"] == "fontSize" && d["value"]["value"] == 20)
        );
    });
    checks.finish();
}

#[test]
fn icon_button_selects_the_style_before_its_icon_size_argument_and_theme() {
    let show = |facts: Vec<V>| {
        let icon = node("widgets.Icon", json!({"icon":"Icons.add"}));
        build(
            "material.IconButton",
            ordered! {"icon": icon, "onPressed": true},
            facts,
        )
    };
    let theme = fact(
        "ThemeData.iconButtonTheme",
        json!({"style":{"value":{"iconSize":dp(16)}}}),
    );
    let own = with(&fact("IconButton.iconSize", json!(20)), "unit", "dp");
    let explicit = fact("IconButton.style", json!({"iconSize":dp(25)}));
    let mut checks = Checks::default();
    for (facts, expected) in [
        (vec![explicit, theme.clone(), own.clone()], vec![25]),
        (vec![own, theme.clone()], vec![20]),
        (vec![theme], vec![16]),
        (vec![], vec![]),
    ] {
        checks.then(vec![show(facts)], move |r| {
            let widths: Vec<_> = part(&r[0], "icon")
                .into_iter()
                .filter(|d| d["property"] == "width")
                .map(|d| d["value"]["value"].clone())
                .collect();
            assert_eq!(widths, expected);
        });
    }
    let invalid = fact(
        "IconButton.style",
        json!({"iconSize":{"value":12,"unit":"px"}}),
    );
    checks.then(vec![show(vec![invalid.clone()])], move |r| {
        assert!(
            part(&r[0], "icon")
                .iter()
                .all(|d| d["property"] != "width" || d["value"]["kind"] == "unresolved")
        );
        assert!(reports(&r[0], &invalid));
    });
    checks.finish();
}
