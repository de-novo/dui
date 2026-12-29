//! Fonts of UIKit beside what UIKit itself resolves (scripts/platforms/apple-fonts.mjs), in
//! fixtures/native-fonts/ios.json: by name, by the attributes and traits of a descriptor, and in
//! the sizes that follow the reader's text size.
use super::*;

fn cases() -> &'static V {
    &read("fixtures/native-fonts/ios.json")["cases"]
}
fn metrics() -> &'static V {
    &read("fixtures/native-fonts/ios.json")["metrics"]
}
fn traits() -> &'static V {
    &read("rules/input/native-values/apple-font-traits.v1.json")["traits"]
}
fn silent() -> &'static V {
    &read("rules/input/native-values/apple-font-traits.v1.json")["silent"]
}
fn dp(value: impl Js) -> V {
    json!({"value": value, "unit": "dp"})
}
fn plain(args: impl Js) -> V {
    let args = json!(args);
    object(&each_of(&pairs(&args), |row3| {
        json!([
            row3[0],
            (if row3[1].is_object() && known(&row3[1]["unit"]) {
                row3[1].clone()
            } else {
                json!({"value": row3[1]})
            })
        ])
    }))
}
fn api(name: impl Js, args: impl Js) -> V {
    let args = preset(args, json!({}));
    json!({"api": name, "args": plain(&args)})
}
fn font(name: impl Js, args: impl Js) -> V {
    let name = json!(name);
    api(format!("UIKit.UIFont.{}", say(&name)), &args)
}
fn descriptor(name: impl Js, args: impl Js) -> V {
    let name = json!(name);
    api(format!("UIKit.UIFontDescriptor.{}", say(&name)), &args)
}
fn symbolic(names: impl Js) -> V {
    let names = json!(names);
    each_of(
        &names,
        |name| json!({"api": format!("UIKit.UIFontDescriptor.SymbolicTraits.{}", say(name))}),
    )
}
fn fonts() -> V {
    json!({"HelveticaNeue-Bold": {"family": "Helvetica Neue", "weight": "bold"}, "HelveticaNeue": {"family": "Helvetica Neue"}, "Georgia": {"family": "Georgia"}, "Helvetica Neue Bold Italic": {"family": "Helvetica Neue", "weight": "bold", "italic": true}})
}
fn screen() -> V {
    json!({"contentSize": "large", "displayScale": 3, "fonts": fonts()})
}
fn from() -> V {
    json!({"syntax": "inline", "text": "font", "location": {"file": "test", "line": 1, "column": 1, "start": 0, "end": 4}})
}
fn convert(value: impl Js, environment: impl Js, path: impl Js) -> V {
    let environment = preset(environment, screen());
    let path = preset(path, "UIKit.UILabel.font");
    convert_element(
        json!([{"platform": "iOS", "path": path, "value": value, "environment": environment, "from": from()}]),
    )
}
fn style_of(value: impl Js, environment: impl Js) -> V {
    let made4 = convert(&value, &environment, undef());
    same!(made4["unresolvedStyle"], []);
    object(&each_of(&made4["style"], |one| {
        json!([one["property"], one["value"]])
    }))
}
fn reason_of(value: impl Js, environment: impl Js) -> V {
    convert(&value, &environment, undef())["unresolvedStyle"][0]["reason"].clone()
}
fn system() -> V {
    font("systemFont(ofSize:)", json!({"fontSize": dp(20)}))
}
fn of(self_: impl Js, size: impl Js) -> V {
    let size = preset(size, 0);
    font(
        "init(descriptor:size:)",
        json!({"descriptor": self_, "pointSize": dp(&size)}),
    )
}
fn bold() -> V {
    descriptor(
        "init(name:size:)",
        json!({"name": "HelveticaNeue-Bold", "size": dp(20)}),
    )
}
fn regular() -> V {
    descriptor(
        "init(name:size:)",
        json!({"name": "HelveticaNeue", "size": dp(20)}),
    )
}
fn larger() -> V {
    api(
        "CoreFoundation.CGAffineTransform.init(scaleX:y:)",
        json!({"scaleX": 1.5, "y": 1.5}),
    )
}
fn attributed(attributes: impl Js, size: impl Js) -> V {
    let size = preset(size, 20);
    of(
        descriptor(
            "init(fontAttributes:)",
            json!({"fontAttributes": plain(&attributes)}),
        ),
        &size,
    )
}
fn helvetica(more: impl Js) -> V {
    let more = json!(more);
    attributed(
        with(json!({"family": "Helvetica Neue"}), more.clone()),
        undef(),
    )
}
fn added(attributes: impl Js) -> V {
    of(
        descriptor(
            "addingAttributes(_:)",
            json!({"self": system(), "attributes": plain(&attributes)}),
        ),
        undef(),
    )
}
fn with_traits(self_: impl Js, names: impl Js) -> V {
    let names = json!(names);
    of(
        descriptor(
            "withSymbolicTraits(_:)",
            json!({"self": self_, "symbolicTraits": symbolic(cat(std::slice::from_ref(&names)))}),
        ),
        undef(),
    )
}
fn setting(type_: impl Js, selector: impl Js) -> V {
    json!([plain(json!({"type": type_, "selector": selector}))])
}
fn given() -> V {
    json!({"name": font("init(name:size:)", json!({"name": "HelveticaNeue-Bold", "size": dp(20)})), "descriptor by name": of(descriptor("init(name:size:)", json!({"name": "HelveticaNeue-Bold", "size": dp(24)})), undef()), "descriptor by matrix": font("init(descriptor:size:)", json!({"descriptor": descriptor("init(name:matrix:)", json!({"name": "HelveticaNeue", "matrix": larger()})), "pointSize": dp(30)})), "with a matrix": of(descriptor("withMatrix(_:)", json!({"self": system(), "matrix": larger()})), undef()), "family": helvetica(json!({})), "no attributes": attributed(json!({}), undef()), "name attribute": attributed(json!({"name": "HelveticaNeue-Bold"}), undef()), "face": helvetica(json!({"face": "Bold Italic"})), "size": attributed(json!({"size": 31, "family": "Georgia"}), 0), "weight": helvetica(json!({"traits": plain(json!({"weight": 0.4}))})), "slant": helvetica(json!({"traits": plain(json!({"slant": 0.1}))})), "symbolic": helvetica(json!({"traits": plain(json!({"symbolic": symbolic(json!(["traitBold"]))}))})), "text style": attributed(json!({"textStyle": "headline"}), undef()), "features": helvetica(json!({"featureSettings": setting(6, 1)})), "fallbacks": helvetica(json!({"cascadeList": [descriptor("init(name:size:)", json!({"name": "Georgia", "size": dp(20)}))]})), "matrix": of(descriptor("init(fontAttributes:)", json!({"fontAttributes": plain(json!({"family": "Helvetica Neue", "size": 20, "matrix": larger()}))})), undef()), "system weight": added(json!({"traits": plain(json!({"weight": "semibold"}))})), "system width": added(json!({"traits": plain(json!({"width": -0.2}))})), "system slant": added(json!({"traits": plain(json!({"slant": 0.1}))})), "system features": added(json!({"featureSettings": setting(6, 0)})), "system family": of(descriptor("withFamily(_:)", json!({"self": system(), "newFamily": "Georgia"})), undef()), "other family": of(descriptor("withFamily(_:)", json!({"self": bold(), "newFamily": "Georgia"})), undef()), "system face": of(descriptor("withFace(_:)", json!({"self": system(), "newFace": "Bold"})), undef()), "bold": with_traits(regular(), json!(["traitBold"])), "bold and italic": with_traits(regular(), json!(["traitBold", "traitItalic"])), "traits of a bold font": with_traits(bold(), json!(["traitItalic"]))})
}
fn weights() -> V {
    json!({"ultraLight": 100, "thin": 200, "light": 300, "regular": 400, "medium": 500, "semibold": 600, "bold": 700, "heavy": 800, "black": 900})
}
fn families() -> V {
    json!({".AppleSystemUIFont": "system-ui", "Helvetica Neue": "Helvetica Neue"})
}
/// UIKit keeps the size and grows the glyphs with the matrix; the model has the size of the glyphs.
fn grown() -> V {
    json!(["descriptor by matrix", "with a matrix", "matrix"])
}
#[test]
fn a_font_is_the_one_that_uikit_resolves() {
    same!(sorted(&keys(&given())), sorted(&keys(cases())));
    for row5 in list(&pairs(&given())) {
        let measured = cases()[word(&row5[0])].clone();
        let style = style_of(&row5[1], undef());
        let family = or(&families()[word(&measured["family"])], &measured["family"]).clone();
        check(
            &style["fontFamily"]["value"],
            &(if row5[0] == "fallbacks" {
                json!(r#""Helvetica Neue", Georgia"#)
            } else {
                family.clone()
            }),
            word(&row5[0]),
        );
        check(
            &style["fontSize"]["value"],
            &json!(num(&measured["size"]) * (if holds(&grown(), &row5[0]) { 1.5 } else { 1. })),
            word(&row5[0]),
        );
        check(
            &or(&style["fontWeight"]["value"], &json!(400)).clone(),
            &weights()[word(&measured["weight"])],
            word(&row5[0]),
        );
        check(
            &or(&style["fontStyle"]["value"], &json!("normal")).clone(),
            &json!(
                (if truthy(&measured["italic"]) {
                    "italic"
                } else {
                    "normal"
                })
            ),
            word(&row5[0]),
        );
        check(
            &style["fontVariationAxes"]["axes"][0]["value"],
            &measured["wdth"],
            word(&row5[0]),
        );
    }
    let made6 = cases();
    assert!(
        num(&made6["features"]["advance"]) < num(&made6["family"]["advance"])
            && num(&made6["system features"]["advance"]) > num(&cases()["system slant"]["advance"])
            && num(&made6["system width"]["advance"]) < num(&made6["system features"]["advance"])
    );
    same!(style_of(&given()["features"], undef())["fontFeatures"]["settings"], [{"tag": "pnum", "value": 1}]);
    same!(style_of(&given()["system features"], undef())["fontFeatures"]["settings"], [{"tag": "tnum", "value": 1}]);
    for name in list(&grown()) {
        assert!(
            ((num(&cases()[word(name)]["advance"])
                / num(&(if name == "with a matrix" {
                    cases()["system slant"].clone()
                } else {
                    made6["family"].clone()
                })["advance"]))
                - 1.5)
                .abs()
                < 1e-3,
            "{}",
            say(name)
        );
    }
}

fn trait_names() -> V {
    json!({"bold": "traitBold", "condensed": "traitCondensed", "italic": "traitItalic", "mono": "traitMonoSpace", "none": undef()})
}
fn look_of(value: impl Js) -> V {
    let made7 = style_of(&value, undef());
    let weight = find(&keys(&weights()), |name| {
        equal(
            &weights()[word(name)],
            &or(&made7["fontWeight"]["value"], &json!(400)).clone(),
        )
    });
    json!(joined_by(
        &keep(
            &json!([
                weight,
                (if made7["fontStyle"]["value"] == "italic" {
                    json!("italic")
                } else {
                    json!(false)
                }),
                (if truthy(&made7["fontVariationAxes"]) {
                    json!("semiCondensed")
                } else {
                    made7["fontVariationAxes"].clone()
                }),
                (if made7["fontFamily"]["value"] == "ui-monospace" {
                    json!("mono")
                } else {
                    json!(false)
                })
            ]),
            truthy
        ),
        " "
    ))
}
#[test]
fn traits_make_of_a_system_font_what_uikit_makes_of_it() {
    for row8 in list(&pairs(traits())) {
        let self_ = if known(&weights()[word(&row8[0])]) {
            font(
                "systemFont(ofSize:weight:)",
                json!({"fontSize": dp(20), "weight": row8[0]}),
            )
        } else {
            font("preferredFont(forTextStyle:)", json!({"style": row8[0]}))
        };
        for row9 in list(&pairs(&row8[1])) {
            let names = keep(
                &each_of(&split(&row9[0], " "), |name| {
                    trait_names()[word(name)].clone()
                }),
                truthy,
            );
            check(
                &look_of(with_traits(&self_, cat(std::slice::from_ref(&names)))),
                &row9[1],
                &format!("{} {}", say(&row8[0]), say(&row9[0])),
            );
        }
        for name in list(silent()) {
            check(
                &look_of(with_traits(&self_, json!([name]))),
                &row8[1]["none"],
                &format!("{} {}", say(&row8[0]), say(name)),
            );
        }
    }
}

#[test]
fn a_size_that_follows_the_readers_text_size_is_the_one_of() {
    for row10 in list(&pairs(metrics())) {
        let made11 = split(&row10[0], " ");
        let environment = with(screen(), json!({"contentSize": made11[1]}));
        let self_ = api(
            "UIKit.UIFontMetrics.init(forTextStyle:)",
            json!({"textStyle": made11[0]}),
        );
        let sizes = |call: V, given: V, more: V| {
            let more = preset(more, json!({}));
            style_of(
                api(
                    format!("UIKit.UIFontMetrics.{}", say(&call)),
                    with(json!({"self": self_, "font": given}), more.clone()),
                ),
                &environment,
            )["fontSize"]["value"]
                .clone()
        };
        fn georgia(size: impl Js) -> V {
            let size = json!(size);
            font(
                "init(name:size:)",
                json!({"name": "Georgia", "size": dp(&size)}),
            )
        }
        check(
            &each_of(&json!([11, 15.5, 24]), |size| {
                sizes(json!("scaledFont(for:)"), georgia(size), undef())
            }),
            &row10[1]["fonts"],
            word(&row10[0]),
        );
        check(
            &sizes(
                json!("scaledFont(for:maximumPointSize:)"),
                font("systemFont(ofSize:)", json!({"fontSize": dp(15)})),
                json!({"maximumPointSize": dp(20)}),
            ),
            &row10[1]["most"],
            word(&row10[0]),
        );
        for (at, size) in list(&json!([10, 17, 34.5])).iter().enumerate() {
            let at = at as f64;
            let calls = json!([
                api(
                    "UIKit.UIFontMetrics.scaledValue(for:)",
                    json!({"self": self_, "value": dp(size)})
                ),
                api(
                    "SwiftUICore.ScaledMetric.init(wrappedValue:relativeTo:)",
                    json!({"wrappedValue": dp(size), "textStyle": made11[0]})
                )
            ]);
            for value in list(&slice(
                &calls,
                0,
                Some(
                    (num(&(if word(&made11[0]).ends_with("1")
                        || word(&made11[0]).starts_with("extra")
                    {
                        json!(1)
                    } else {
                        json!(2)
                    }))) as isize,
                ),
            )) {
                let made12 = convert(
                    value,
                    &environment,
                    "UIKit.NSParagraphStyle.paragraphSpacing",
                )["style"]
                    .clone();
                assert!(
                    (num(&made12[0]["value"]["value"]) - num(&row10[1]["values"][(at) as usize]))
                        .abs()
                        < 1e-6,
                    "{} {}: {}",
                    say(&row10[0]),
                    say(size),
                    say(&made12[0]["value"]["value"])
                );
            }
        }
    }
}

#[test]
fn a_font_that_only_the_font_files_or_the_screen_know_says_so() {
    says(
        &reason_of(&given()["name"], json!({})),
        &["environment: fonts, which does not name HelveticaNeue-Bold"],
    );
    says(
        &reason_of(helvetica(json!({"face": "Thin"})), undef()),
        &["does not name Helvetica Neue Thin"],
    );
    says(
        &reason_of(helvetica(json!({"fixedAdvance": 18})), undef()),
        &["the width of each glyph"],
    );
    says(
        &reason_of(
            helvetica(
                json!({"matrix": api("CoreFoundation.CGAffineTransform.init(scaleX:y:)", json!({"scaleX": 2, "y": 1}))}),
            ),
            undef(),
        ),
        &["no matrix for the glyphs"],
    );
    says(
        &reason_of(
            helvetica(json!({"featureSettings": setting(6, 9)})),
            undef(),
        ),
        &["no OpenType feature"],
    );
    says(
        &reason_of(with_traits(regular(), json!(["traitCondensed"])), undef()),
        &["widths of a font family"],
    );
    let metric = api(
        "UIKit.UIFontMetrics.scaledFont(for:)",
        json!({"self": api("UIKit.UIFontMetrics.init(forTextStyle:)", json!({"textStyle": "body"})), "font": system()}),
    );
    says(
        &reason_of(&metric, json!({})),
        &["environment: contentSize"],
    );
}

fn phone() -> &'static V {
    read("rules/controls/measured/uikit-phone.v1.json")
}
fn catalyst() -> &'static V {
    read("rules/controls/measured/uikit.v1.json")
}
fn face() -> &'static V {
    read("rules/input/native-values/apple-system-font.v1.json")
}
fn device() -> V {
    with(screen(), json!({"system": phone()["system"]}))
}
fn system_at(size: impl Js) -> V {
    json!({"pointSize": dp(&size), "design": {"value": "default"}})
}
#[test]
fn the_measured_system_face_agrees_with_the_independent_uikit_font() {
    let mut sizes = Vec::new();
    for row13 in list(&values(&phone()["cases"])) {
        let actual = row13["parts"]["font"].clone();
        if actual["family"] != ".AppleSystemUIFont" || !equal(&actual["weight"], &json!(0)) {
            continue;
        }
        let style = style_of(system_at(&actual["pointSize"]), device());
        let extent = find(&face()["metrics"], |row14| {
            equal(&row14["pointSize"], &actual["pointSize"])
        });
        assert!((num(&actual["ascender"]) - num(&extent["ascender"])).abs() < 0.0001);
        assert!((num(&actual["descender"]) - num(&extent["descender"])).abs() < 0.0001);
        same!(
            num(&style["fontAscentOverride"]["value"]) * num(&actual["pointSize"]),
            extent["ascender"]
        );
        same!(
            num(&style["fontDescentOverride"]["value"]) * num(&actual["pointSize"]),
            -num(&extent["descender"])
        );
        sizes.push(num(&actual["pointSize"]));
    }
    sizes.sort_by(f64::total_cmp);
    sizes.dedup();
    same!(sizes, [15, 17, 18]);
}

#[test]
fn swiftui_title_leading_keeps_the_baseline_distance_exactly_once_at() {
    let title = api("SwiftUICore.Font.title", undef());
    for row15 in list(&json!([["standard", 34], ["tight", 32], ["loose", 36]])) {
        let given = api(
            "SwiftUICore.Font.leading(_:)",
            json!({"self": title, "leading": row15[0]}),
        );
        let made16 = convert(&given, device(), "SwiftUICore.View.font(_:)");
        same!(made16["unresolvedStyle"], []);
        let values = object(&each_of(&made16["style"], |row17| {
            json!([row17["property"], row17["value"]["value"]])
        }));
        let extent = (num(&values["fontAscentOverride"]) + num(&values["fontDescentOverride"]))
            * num(&values["fontSize"]);
        same!(extent, 33.4140625);
        assert!(((extent + num(&values["fontLeading"])) - num(&row15[1])).abs() < 0.0001);
    }
    let explicit = style_of(with(system_at(28), json!({"leading": dp(5)})), device());
    same!(explicit["fontLeading"]["value"], 5);
    same!(explicit["fontAscentOverride"]["value"], 1950. / 2048.);
    let override_ = style_of(
        with(system_at(28), json!({"ascentOverride": {"value": 0.8}})),
        device(),
    );
    same!(override_["fontAscentOverride"]["value"], 0.8);
    assert!(!known(&override_["fontDescentOverride"]));
}

#[test]
fn only_the_measured_runtime_regular_system_face_and_sizes_take_the() {
    for other in list(&json!([
        undef(),
        catalyst()["system"],
        with(phone()["system"].clone(), json!({"catalyst": true})),
        with(phone()["system"].clone(), json!({"os": "unknown"})),
        with(phone()["system"].clone(), json!({"idiom": "pad"}))
    ])) {
        same!(
            style_of(system(), with(screen(), json!({"system": other}))),
            style_of(system(), undef())
        );
    }
    for given in list(
        &json!([system_at(21), {"pointSize": dp(28)}, {"pointSize": dp(28), "familyName": {"value": "Helvetica Neue"}}, with(system_at(28), json!({"weight": {"value": "bold"}})), with(system_at(28), json!({"italic": {"value": true}})), with(system_at(28), json!({"design": {"value": "serif"}})), with(system_at(28), json!({"width": {"value": "expanded"}}))]),
    ) {
        same!(style_of(given, device()), style_of(given, undef()));
    }
    same!(
        style_of(system(), device())["fontDescentOverride"]["value"],
        494. / 2048.
    );
}
