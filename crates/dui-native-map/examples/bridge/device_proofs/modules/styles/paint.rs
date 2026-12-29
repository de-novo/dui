//! Flutter 3.50.4 painting/text_style.dart with dart:ui Shadow and
//! TextDecoration: text paints, shadows, decorations and font fallbacks.
use super::*;

const TEXT: &str = "widgets.Text.style";
fn leaf(name: &str, value: V) -> V {
    json!([format!("painting.TextStyle.{name}"), value])
}
fn leaf_dp(name: &str, value: V) -> V {
    json!([format!("painting.TextStyle.{name}"), value, {"unit":"dp"}])
}
fn styled(value: V) -> V {
    json!([TEXT, value])
}
fn ink() -> V {
    json!([1, 2, 3, 255])
}
fn clear() -> V {
    json!([0, 0, 0, 0])
}
fn word(value: &str) -> V {
    json!({"kind":"keyword","value":value})
}
fn color(value: &str) -> V {
    json!({"kind":"color","value":value})
}
fn length(value: i32) -> V {
    json!({"kind":"length","value":value,"unit":"dp"})
}
fn fill(value: V) -> V {
    ordered! {"style": plain("fill"), "color": plain(value)}
}
fn combine(items: Vec<V>) -> V {
    json!({"api":"dart:ui.TextDecoration.TextDecoration.combine","args":{"decorations":{"value":items}}})
}
fn shadow(args: V) -> V {
    json!({"api":"dart:ui.Shadow.Shadow.new","args":args})
}
fn offset() -> V {
    json!({"dx":-2,"dy":1})
}
fn resolved() -> V {
    ordered! {"offset": offset(), "color": ink(), "blurSigma": 2.5}
}
fn resolved_with(color: V, sigma: f64) -> V {
    ordered! {"offset": offset(), "color": color, "blurSigma": num(sigma)}
}
fn constructed() -> V {
    shadow(ordered! {"offset": plain(offset()), "color": plain(ink()), "blurRadius": dp(2)})
}
fn layer(blur: f64) -> V {
    json!({"x":dp(-2),"y":dp(1),"blur":dp(num(blur)),"color":"#010203ff"})
}
fn shadows(layers: Vec<V>) -> V {
    json!({"kind":"textShadows","layers":layers})
}
fn read(facts: Vec<V>, around: Vec<V>) -> V {
    convert_case("Flutter", facts, around)
}

#[test]
fn direct_declarations_and_compound_text_paints_agree_on_ink_and_shadows() {
    let expected = json!([{"style":[
        ["color", color("#010203ff")],
        ["background", color("#00000000")],
        ["textShadow", shadows(vec![layer(5.0), layer(3.3094)])],
        ["textDecorationLine", word("underline overline")],
        ["textDecorationColor", color("#010203ff")],
        ["textDecorationStyle", word("wavy")],
        ["textDecorationThickness", length(1)],
    ]}]);
    let lines = combine(vec![
        json!("overline"),
        json!("none"),
        json!({"api":"dart:ui.TextDecoration.underline"}),
        json!("overline"),
    ]);
    let layers = json!([resolved(), constructed()]);
    let mut checks = Checks::default();
    let wanted = expected.clone();
    checks.then(
        vec![read(
            vec![
                leaf("foreground", fill(ink())),
                leaf("background", fill(clear())),
                leaf_dp("shadows", layers.clone()),
                leaf("decoration", lines.clone()),
                leaf("decorationColor", ink()),
                leaf("decorationStyle", json!("wavy")),
                leaf_dp("decorationThickness", json!(1)),
            ],
            vec![],
        )],
        move |r| assert_eq!(r[0], wanted),
    );
    for path in [TEXT, "widgets.DefaultTextStyle.style"] {
        for paints in [
            [
                ("foreground", plain(fill(ink()))),
                ("background", plain(fill(clear()))),
            ],
            [("color", plain(ink())), ("backgroundColor", plain(clear()))],
        ] {
            let mut effects = vec![
                ("shadows", dp(layers.clone())),
                ("decoration", plain(lines.clone())),
                ("decorationColor", plain(ink())),
                ("decorationStyle", plain("wavy")),
                ("decorationThickness", dp(1)),
            ];
            effects.extend(paints);
            let expected = expected.clone();
            checks.then(
                vec![read(vec![json!([path, object(effects)])], vec![])],
                move |r| assert_eq!(r[0], expected, "{path}"),
            );
        }
    }
    checks.finish();
}

#[test]
fn an_omitted_paint_is_inert_while_explicit_clears_keep_their_source_positions() {
    let base = || styled(json!({ "fontSize": dp(15) }));
    let cleared = styled(ordered! {
        "fontSize": dp(15),
        "decorationThickness": plain(1),
        "shadows": plain(V::Null),
        "backgroundColor": plain(V::Null),
        "foreground": plain(V::Null),
        "fontFamilyFallback": plain(V::Null),
    });
    let mut checks = Checks::default();
    checks.then(
        vec![
            read(vec![base()], vec![]),
            read(vec![cleared], vec![]),
            read(vec![leaf_dp("shadows", json!([]))], vec![]),
        ],
        |r| {
            assert_eq!(r[0], json!([{"style":[["fontSize", length(15)]]}]));
            assert_eq!(r[1], r[0]);
            assert_eq!(r[2], json!([{"style":[["textShadow", shadows(vec![])]]}]));
        },
    );
    let fact = |path: &str, value: V, source: &str| flutter_fact(path, value, source, "a.dart", 1);
    let a = fact(
        TEXT,
        ordered! {
            "shadows": dp(json!([resolved()])),
            "decoration": plain(combine(vec![json!("lineThrough")])),
        },
        "set",
    );
    let middle = fact("widgets.Text.maxLines", json!(2), "other");
    let b = fact(
        TEXT,
        ordered! {"shadows": dp(json!([])), "decoration": plain(combine(vec![]))},
        "reset",
    );
    checks.then(
        vec![convert(vec![vec![a.clone(), middle.clone(), b.clone()]])],
        move |r| {
            assert_eq!(r[0][0]["unresolvedStyle"], json!([]));
            assert_eq!(
                r[0][0]["style"],
                json!([
                    {"property":"textShadow","value":shadows(vec![layer(5.0)]),"from":a["from"]},
                    {"property":"textDecorationLine","value":word("line-through"),"from":a["from"]},
                    {"property":"maxLines","value":{"kind":"number","value":2},"from":middle["from"]},
                    {"property":"textShadow","value":shadows(vec![]),"from":b["from"]},
                    {"property":"textDecorationLine","value":word("none"),"from":b["from"]},
                ])
            );
        },
    );
    checks.finish();
}

#[test]
fn the_preferred_font_precedes_local_fallbacks_without_borrowing_a_sibling_family() {
    let names = || json!(["Noto Sans", "serif"]);
    let list = || plain(names());
    let all = r#"A, "Noto Sans", serif"#;
    let mut checks = Checks::default();
    checks.then(
        vec![
            read(
                vec![
                    styled(ordered! {"fontFamilyFallback": list(), "fontFamily": plain("A")}),
                    styled(json!({ "fontFamilyFallback": list() })),
                    styled(
                        ordered! {"fontFamily": plain("A"), "fontFamilyFallback": plain(json!([]))},
                    ),
                ],
                vec![],
            ),
            read(
                vec![
                    leaf("fontFamily", json!("A")),
                    leaf("fontFamilyFallback", names()),
                ],
                vec![],
            ),
            read(
                vec![json!([
                    "material.TabBar.labelStyle",
                    ordered! {
                        "fontFamilyFallback": list(),
                        "fontFamily": plain("A"),
                        "backgroundColor": plain(ink()),
                        "shadows": dp(json!([resolved(), constructed()])),
                    }
                ])],
                vec![],
            ),
        ],
        move |r| {
            assert_eq!(
                r[0],
                json!([{"style":[
                    ["fontFamily", word(all)],
                    ["fontFamily", word(r#""Noto Sans", serif"#)],
                    ["fontFamily", word("A")],
                ]}])
            );
            assert_eq!(
                r[1],
                json!([{"style":[["fontFamily", word("A")],["fontFamily", word(all)]]}])
            );
            assert_eq!(
                r[2],
                json!([{"on":"label","state":"selected","style":[
                    ["background", color("#010203ff")],
                    ["fontFamily", word(all)],
                    ["textShadow", shadows(vec![layer(5.0), layer(3.3094)])],
                ]}])
            );
        },
    );
    checks.finish();
}

#[test]
fn a_multiplier_uses_the_nearest_metric_not_a_guessed_size_or_another_declaration() {
    let metric = |value: f64| json!(["font.underlineThickness", num(value)]);
    let metric_with = |more: V| json!(["font.underlineThickness", 0.05, more]);
    let style = || styled(ordered! {"fontSize": dp(20), "decorationThickness": plain(2)});
    let mut checks = Checks::default();
    checks.then(
        vec![read(vec![style()], vec![metric(0.05), metric(0.075)])],
        |r| {
            assert_eq!(
                r[0],
                json!([{"style":[["fontSize", length(20)],["textDecorationThickness", length(3)]]}])
            )
        },
    );
    let mut invalid: Vec<V> = [
        vec![],
        vec![metric(-1.0)],
        vec![metric_with(json!({"unit":"dp"}))],
        vec![metric_with(json!({"on":"icon"}))],
    ]
    .into_iter()
    .map(|around| read(vec![style()], around))
    .collect();
    invalid.push(read(
        vec![
            leaf_dp("fontSize", json!(20)),
            styled(json!({ "decorationThickness": plain(2) })),
        ],
        vec![metric(0.05)],
    ));
    checks.then(invalid, |r| {
        for rows in r {
            assert!(!items(&rows[0], "open").is_empty(), "{rows}");
        }
    });
    checks.finish();
}

#[test]
fn conflicting_paints_missing_measurements_and_broken_lists_leave_the_neighbor_alone() {
    let neighbor = || json!(["widgets.Text.maxLines", 2]);
    let and = |second: V| json!([resolved(), second]);
    let px = |value: V| json!({"value":value,"unit":"px"});
    let mut unsupported = fill(ink());
    unsupported["$object"]
        .as_array_mut()
        .expect("entries")
        .push(json!(["shader", "unsupported"]));
    let bad = [
        leaf_dp("shadows", and(shadow(json!({ "blurRadius": dp(-1) })))),
        json!(["painting.TextStyle.shadows", and(constructed()), {"unit":"px"}]),
        leaf(
            "decoration",
            combine(vec![json!("underline"), json!("bad")]),
        ),
        styled(json!({"shadows":dp(and(shadow(json!({"blurRadius":px(json!(1))}))))})),
        styled(json!({ "shadows": dp(and(resolved_with(ink(), -1.0))) })),
        styled(json!({ "shadows": plain(json!([resolved()])) })),
        styled(json!({"shadows":dp(and(resolved_with(json!([0, 0, 0, 256]), 2.5)))})),
        styled(json!({"decoration":plain(combine(vec![json!("underline"), json!("invalid")]))})),
        styled(ordered! {"foreground": plain(fill(ink())), "color": plain(ink())}),
        styled(ordered! {"background": plain(fill(clear())), "backgroundColor": plain(clear())}),
        styled(json!({ "background": plain(unsupported) })),
        styled(
            json!({"foreground":plain(ordered! {"style": plain("stroke"), "color": plain(ink())})}),
        ),
        styled(ordered! {
            "backgroundColor": plain(clear()),
            "height": plain(1.5),
            "leadingDistribution": plain("even"),
        }),
        styled(json!({ "backgroundColor": dp(ink()) })),
        styled(ordered! {"fontFamily": plain("A"), "fontFamilyFallback": plain(json!(["B", 3]))}),
        styled(ordered! {"fontFamily": dp("A"), "fontFamilyFallback": plain(json!(["B"]))}),
        styled(json!({ "decorationThickness": dp(-1) })),
        styled(json!({"decorationThickness":px(json!(2))})),
    ];
    let mut checks = Checks::default();
    for input in bad {
        checks.then(
            vec![
                read(vec![input.clone(), neighbor()], vec![]),
                read(vec![neighbor()], vec![]),
            ],
            move |r| {
                assert!(!items(&r[0][0], "open").is_empty(), "{input}");
                assert!(!items(&r[1][0], "style").is_empty());
                assert_eq!(r[0][0].get("style"), r[1][0].get("style"), "{input}");
            },
        );
    }
    checks.finish();
}
