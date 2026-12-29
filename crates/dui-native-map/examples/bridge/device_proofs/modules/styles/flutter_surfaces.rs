//! Cupertino button colors and text sizes, and the borders of a text field.
use super::*;

fn fact(path: &str, value: V) -> V {
    flutter_fact(path, value, path, "controls.dart", 8)
}
fn build(kind: &str, args: V, facts: Vec<V>) -> V {
    control(place("controls.dart", 8), kind, args, facts)
}
fn primary() -> V {
    json!([10, 20, 30, 180])
}
fn contrast() -> V {
    json!([50, 60, 70, 255])
}
fn button(name: &str, facts: &[&V]) -> V {
    build(
        &format!("cupertino.CupertinoButton{name}"),
        ordered! {"child": "A", "onPressed": true},
        facts.iter().map(|&f| f.clone()).collect(),
    )
}
fn shows(node: &V, name: &str, expected: impl Into<V>) {
    assert_eq!(
        painted(node, name),
        Some(&expected.into()),
        "{name}: {node}"
    );
}

#[test]
fn cupertino_button_selects_the_foreground_and_applies_the_tinted_alpha_once() {
    let mut checks = Checks::default();
    for owner in [
        "cupertino.CupertinoThemeData",
        "cupertino.NoDefaultCupertinoThemeData",
        "material.MaterialBasedCupertinoThemeData",
    ] {
        let input = fact(&format!("{owner}.primaryContrastingColor"), contrast());
        let own = fact(
            "cupertino.CupertinoButton.foregroundColor",
            json!([0, 1, 2, 255]),
        );
        checks.then(
            vec![
                button(".filled", &[&input]),
                button("", &[&input]),
                button(".filled", &[&own, &input]),
                button(".filled", &[&input, &own]),
            ],
            move |r| {
                shows(&r[0], "color", "#323c46ff");
                let color = style(&r[0], "color").expect("color");
                assert_eq!(color["from"], input["from"]);
                assert_eq!(painted(&r[1], "color"), None);
                shows(&r[2], "color", "#000102ff");
                shows(&r[3], "color", "#000102ff");
            },
        );
    }
    let paint = fact("cupertino.CupertinoThemeData.primaryColor", primary());
    checks.then(
        vec![button(".filled", &[&paint]), button("", &[&paint])],
        |r| {
            shows(&r[0], "background", "#0a141eff");
            shows(&r[1], "color", "#0a141eb4");
        },
    );
    for (mode, alpha) in [("light", "1f"), ("dark", "42")] {
        let brightness = fact(
            "cupertino.NoDefaultCupertinoThemeData.brightness",
            json!(mode),
        );
        checks.then(vec![button(".tinted", &[&paint, &brightness])], move |r| {
            shows(&r[0], "background", format!("#0a141e{alpha}"));
            shows(&r[0], "color", "#0a141eb4");
        });
    }
    let disabled = fact(
        "cupertino.CupertinoButton.disabledColor",
        json!([1, 2, 3, 255]),
    );
    checks.then(
        vec![
            button(".tinted", &[&paint]),
            build(
                "cupertino.CupertinoButton.filled",
                ordered! {"child": "A", "onPressed": V::Null},
                vec![paint.clone(), disabled.clone()],
            ),
            button(".filled", &[&paint, &disabled]),
        ],
        |r| {
            assert_eq!(painted(&r[0], "background"), None);
            shows(&r[1], "background", "#010203ff");
            shows(&r[2], "background", "#0a141eff");
        },
    );
    checks.finish();
}

#[test]
fn size_selects_one_action_style_without_copying_its_color_or_inventing_a_fallback() {
    let size_path = "cupertino.CupertinoButton.sizeStyle";
    let small = fact(size_path, json!("CupertinoButtonSize.small"));
    let unknown = fact(size_path, json!("app.size.small"));
    let text = |n: i32| plain(ordered! {"fontSize": dp(n), "color": plain(primary())});
    let mut checks = Checks::default();
    for path in [
        "cupertino.CupertinoApp.theme",
        "cupertino.CupertinoTheme.data",
        "material.ThemeData.cupertinoOverrideTheme",
    ] {
        let data = fact(
            path,
            ordered! {
                "textTheme": plain(ordered! {
                    "actionTextStyle": text(22),
                    "actionSmallTextStyle": text(13),
                }),
                "primaryContrastingColor": plain(contrast()),
            },
        );
        checks.then(
            vec![
                button(".filled", &[&small, &data]),
                button(".filled", &[&data]),
                button(".filled", &[&small]),
                button(".filled", &[&data, &unknown]),
                hold("data", data.clone()),
                call_as(
                    "framed",
                    "flutter.withFlutterStyles",
                    json!([{"platform":"flutter","type":"app.CupertinoButton","facts":[reference("data")]},"button"]),
                ),
                same(reference("framed.facts.0"), reference("data")),
            ],
            move |r| {
                shows(&r[0], "fontSize", 13);
                shows(&r[0], "color", "#323c46ff");
                let size = style(&r[0], "fontSize").expect("size");
                assert_eq!(size["from"], data["from"]);
                shows(&r[1], "fontSize", 22);
                assert_eq!(painted(&r[2], "fontSize"), None);
                assert_eq!(painted(&r[3], "fontSize"), None);
                assert_eq!(r[6], true);
            },
        );
    }
    checks.finish();
}

fn border(kind: &str, n: &V) -> V {
    node(
        format!("material.{kind}"),
        ordered! {
            "borderSide": node(
                "painting.BorderSide",
                ordered! {"width": dp(2), "color": contrast()},
            ),
            "borderRadius": node("painting.BorderRadius.circular", json!({"radius":n})),
        },
    )
}
#[test]
fn explicit_state_borders_retain_their_own_side_and_all_circular_corners() {
    let enabled = "material.InputDecoration.enabledBorder";
    let field = |facts: Vec<V>| {
        let decoration = node("material.InputDecoration", json!({}));
        build(
            "material.TextField",
            json!({ "decoration": decoration }),
            facts,
        )
    };
    let mut checks = Checks::default();
    for kind in ["OutlineInputBorder", "UnderlineInputBorder"] {
        for n in [json!(0), json!(7.5)] {
            let record = border(kind, &n);
            for input in [
                fact(enabled, record.clone()),
                fact(
                    "material.ThemeData.inputDecorationTheme",
                    json!({"enabledBorder":{"value":record}}),
                ),
            ] {
                let n = n.clone();
                checks.then(vec![field(vec![input.clone()])], move |r| {
                    for corner in ["TopLeft", "TopRight", "BottomLeft", "BottomRight"] {
                        shows(&r[0], &format!("border{corner}Radius"), n.clone());
                    }
                    if kind == "OutlineInputBorder" {
                        shows(&r[0], "outlineWidth", 2);
                        shows(&r[0], "outlineColor", "#323c46ff");
                        let width = style(&r[0], "outlineWidth").expect("width");
                        assert_eq!(width["from"], input["from"]);
                    } else {
                        assert!(style(&r[0], "boxShadow").is_some());
                    }
                });
            }
        }
    }
    let invalid = fact(enabled, border("UnknownInputBorder", &json!(5)));
    let labelled = build(
        "material.TextField",
        json!({"decoration":node("material.InputDecoration", json!({"labelText":"Title"}))}),
        vec![fact(enabled, border("OutlineInputBorder", &json!(5)))],
    );
    checks.then(
        vec![field(vec![invalid.clone()]), labelled, field(vec![])],
        move |r| {
            assert!(reports(&r[0], &invalid));
            assert_eq!(painted(&r[1], "outlineWidth"), None);
            assert!(!items(&r[1], "unresolvedStyle").is_empty());
            assert!(absent(&r[2], "style"));
        },
    );
    checks.finish();
}
