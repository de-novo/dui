//! UIKit, AppKit, SwiftUI, Core Animation and attributed string inputs. Expected values come
//! from the SDK headers, from developer.apple.com, or from the values that
//! scripts/platforms/apple-values.swift reads from the running system; each group says which.
use super::*;

fn apple() -> &'static V {
    read("rules/input/native-inputs/apple.v1.json")
}
fn measured() -> &'static V {
    read("rules/input/native-values/apple-measured.v1.json")
}
fn registry() -> &'static V {
    read("rules/input/native.v1.json")
}

fn from() -> V {
    json!({"syntax": "inline", "text": "test", "location": {"file": "test", "line": 1, "column": 1, "start": 0, "end": 4}})
}
fn split(input: impl Js) -> V {
    let input = json!(input);
    let (platform, path) = word(&input).split_once('/').expect("a platform and a path");
    json!({"platform": platform, "path": path})
}
fn fact(input: impl Js, value: impl Js, unit: impl Js, more: impl Js) -> V {
    let unit = json!(unit);
    let more = json!(more);
    with(
        with(
            with(
                with(split(&input), json!({"value": value})),
                (if truthy(&unit) {
                    json!({"unit": unit})
                } else {
                    json!({})
                }),
            ),
            more.clone(),
        ),
        json!({"from": from()}),
    )
}
/// A fact by its parts, of which the later ones may be missing.
fn fact_of(item: &V) -> V {
    let part = |at: usize| item.get(at).cloned().unwrap_or_else(undef);
    fact(part(0), part(1), part(2), part(3))
}
fn on_apple(input: &V) -> bool {
    ["iOS/", "macOS/"]
        .iter()
        .any(|own| word(input).starts_with(own))
}
fn v(value: impl Js, unit: impl Js) -> V {
    let unit = json!(unit);
    (if truthy(&unit) {
        json!({"value": value, "unit": unit})
    } else {
        json!({"value": value})
    })
}
fn dp(value: impl Js) -> V {
    v(&value, "dp")
}
fn api(name: impl Js, args: impl Js) -> V {
    let args = json!(args);
    with(
        json!({"api": name}),
        (if truthy(&args) {
            json!({"args": args})
        } else {
            json!({})
        }),
    )
}
/// The number of a length in the short form.
fn points(length: &V) -> f64 {
    let number = word(length).trim_end_matches(|c: char| c.is_alphabetic() || c == '%');
    number.parse().expect("a length")
}
fn short(value: impl Js) -> V {
    let value = json!(value);
    if value["kind"] == "length" {
        return json!(format!("{}{}", say(&value["value"]), word(&value["unit"])));
    }
    if holds(&json!(["keyword", "number", "color"]), &value["kind"]) {
        return value["value"].clone();
    }
    or(&value["operations"], &value).clone()
}
/// What a list of facts draws: the last value of each property, or its part and state.
fn drawn(facts: impl Js, given: impl Js) -> V {
    let facts = json!(facts);
    let given = preset(given, json!({}));

    let output = convert_element(each_of(&facts, fact_of));
    let target = (if truthy(
        &(if truthy(&given["on"]) {
            given["on"].clone()
        } else {
            given["state"].clone()
        }),
    ) {
        find(&output["parts"], |p| {
            equal(&p["on"], &given["on"]) && equal(&p["state"], &given["state"])
        })
    } else {
        output
    });
    assert!(truthy(&target), "no such part or state");
    same!(
        each_of(&target["unresolvedStyle"], |item| item["reason"].clone()),
        []
    );
    object(&each_of(&target["style"], |row2| {
        json!([row2["property"], short(&row2["value"])])
    }))
}
fn reasons(facts: impl Js) -> V {
    let facts = json!(facts);
    each_of(
        &convert_element(each_of(&facts, fact_of))["unresolvedStyle"],
        |item| item["reason"].clone(),
    )
}
const V: &str = "iOS/SwiftUICore.View.";
const U: &str = "iOS/UIKit.";
const A: &str = "macOS/AppKit.";
const L: &str = "iOS/QuartzCore.CALayer.";
fn k() -> V {
    json!(format!("{U}NSAttributedString.Key."))
}
fn red() -> V {
    json!([255, 0, 0, 255])
}
fn light() -> V {
    json!({"environment": {"contentSize": "large", "colorScheme": "light"}})
}
fn dark() -> V {
    json!({"environment": {"contentSize": "large", "colorScheme": "dark"}})
}
#[test]
fn fonts_system_sizes_weights_and_text_styles_of_the_human_interface() {
    // https://developer.apple.com/design/human-interface-guidelines/typography#Specifications
    fn style(platform: impl Js, name: impl Js) -> V {
        let platform = json!(platform);
        let name = json!(name);
        (if platform == "iOS" {
            json!([
                format!("{U}UILabel.font"),
                api(
                    "UIKit.UIFont.preferredFont(forTextStyle:)",
                    json!({"style": v(api(format!("UIKit.UIFont.TextStyle.{}", say(&name)), undef()), undef())})
                ),
                undef(),
                light()
            ])
        } else {
            json!([
                format!("{A}NSControl.font"),
                api(
                    "AppKit.NSFont.preferredFont(forTextStyle:options:)",
                    json!({"style": v(api(format!("AppKit.NSFont.TextStyle.{}", say(&name)), undef()), undef())})
                ),
                undef(),
                light()
            ])
        })
    }
    for row3 in list(&json!([
        ["iOS", "largeTitle", 34, 400, 41],
        ["iOS", "title1", 28, 400, 34],
        ["iOS", "headline", 17, 600, 22],
        ["iOS", "body", 17, 400, 22],
        ["iOS", "callout", 16, 400, 21],
        ["iOS", "footnote", 13, 400, 18],
        ["iOS", "caption2", 11, 400, 13],
        ["macOS", "largeTitle", 26, 400, 32],
        ["macOS", "headline", 13, 700, 16],
        ["macOS", "body", 13, 400, 16],
        ["macOS", "caption1", 10, 400, 13]
    ])) {
        let made4 = drawn(json!([style(&row3[0], &row3[1])]), undef());
        let font = without(&made4, &["fontLeading"]);
        check(
            &font,
            &json!({"fontSize": format!("{}dp", say(&row3[2])), "fontFamily": "system-ui", "fontWeight": row3[3]}),
            &format!("{} {}", say(&row3[0]), say(&row3[1])),
        );
        // The gap fills the font, 1.1777 of its size high, up to the line height of the guidelines.
        assert!(
            ((points(&made4["fontLeading"]) + (num(&row3[2]) * 1.177734)) - num(&row3[4])).abs()
                < 0.02,
            "{} {}: {}",
            say(&row3[0]),
            say(&row3[1]),
            say(&made4["fontLeading"])
        );
    }
    fn system(name: impl Js, args: impl Js) -> V {
        let name = json!(name);
        json!([
            format!("{U}UILabel.font"),
            api(format!("UIKit.UIFont.{}", say(&name)), &args)
        ])
    }
    same!(
        drawn(
            json!([system(
                "systemFont(ofSize:weight:)",
                json!({"fontSize": dp(20), "weight": v(api("UIKit.UIFont.Weight.semibold", undef()), undef())})
            )]),
            undef()
        )["fontWeight"],
        600
    );
    same!(
        drawn(
            json!([system(
                "monospacedSystemFont(ofSize:weight:)",
                json!({"fontSize": dp(12), "weight": v(api("UIKit.UIFont.Weight.regular", undef()), undef())})
            )]),
            undef()
        )["fontFamily"],
        "ui-monospace"
    );
    // A size of 0 asks for the platform's default, which the call does not state.
    same!(
        size(&reasons(json!([system(
            "systemFont(ofSize:)",
            json!({"fontSize": dp(0)})
        )]))),
        1
    );
    // Without the text size setting a text style has no size.
    says(
        &reasons(json!([[
            format!("{U}UILabel.font"),
            api(
                "UIKit.UIFont.preferredFont(forTextStyle:)",
                json!({"style": v(api("UIKit.UIFont.TextStyle.body", undef()), undef())})
            )
        ]]))[0],
        &["contentSize"],
    );
}

#[test]
fn a_weight_modifier_wins_over_the_fonts_weight_in_either_order() {
    // Measured with ImageRenderer on macOS 26.5: both orders are as wide as a light font.
    let font = json!([
        format!("{V}font(_:)"),
        api("SwiftUICore.Font.title", undef()),
        undef(),
        light()
    ]);
    let weight = json!([format!("{V}fontWeight(_:)"), "light"]);
    for order in list(&json!([[font, weight], [weight, font]])) {
        same!(drawn(&order, undef())["fontWeight"], 300);
    }
    let bold = json!([format!("{V}bold(_:)"), {"isActive": v(true, undef())}]);
    same!(
        drawn(json!([font, bold, weight]), undef())["fontWeight"],
        300
    );
    same!(
        drawn(json!([font, weight, bold]), undef())["fontWeight"],
        300
    );
    // The modifier nearer to the text wins over a later one.
    same!(
        drawn(
            json!([[format!("{V}fontWeight(_:)"), "semibold"], weight]),
            undef()
        )["fontWeight"],
        600
    );
    // `bold()` of a body font is semibold, of a title bold.
    same!(
        drawn(
            json!([
                [
                    format!("{V}font(_:)"),
                    api("SwiftUICore.Font.body", undef()),
                    undef(),
                    light()
                ],
                bold
            ]),
            undef()
        )["fontWeight"],
        600
    );
    same!(drawn(json!([font, bold]), undef())["fontWeight"], 700);
    // `italic(false)` does not undo an italic font.
    let italic = json!([format!("{V}font(_:)"), {"size": dp(17), "italic": v(true, undef())}]);
    same!(
        drawn(
            json!([italic, [format!("{V}italic(_:)"), {"isActive": v(false, undef())}]]),
            undef()
        )["fontStyle"],
        "italic"
    );
}

#[test]
fn colors_appearance_variants_color_spaces_mixing_and_alpha() {
    fn text(value: impl Js, more: impl Js) -> V {
        drawn(
            json!([[format!("{U}UILabel.textColor"), value, undef(), more]]),
            undef(),
        )["color"]
            .clone()
    }
    same!(
        text(api("UIKit.UIColor.systemBlue", undef()), light()),
        "#0088ffff"
    );
    same!(
        text(api("UIKit.UIColor.systemBlue", undef()), dark()),
        "#0091ffff"
    );
    // UIColor.h: "brownColor: 0.6, 0.4, 0.2 RGB", "orangeColor: 1.0, 0.5, 0.0 RGB".
    same!(
        text(api("UIKit.UIColor.brown", undef()), undef()),
        "#996633ff"
    );
    same!(
        text(api("UIKit.UIColor.orange", undef()), undef()),
        "#ff8000ff"
    );
    same!(
        text(
            api(
                "UIKit.UIColor.withAlphaComponent(_:)",
                json!({"self": v(api("UIKit.UIColor.red", undef()), undef()), "alpha": v(0.5, undef())})
            ),
            undef()
        ),
        "#ff000080"
    );
    // Asked of an iPhone with iOS 26.5: a share of the color's own alpha, and for a color of a label
    // another one of a label.
    fn prominence(color: impl Js, step: impl Js) -> V {
        let step = json!(step);
        text(
            api(
                "UIKit.UIColor.withProminence(_:)",
                json!({"self": v(api(&color, undef()), undef()), "prominence": v(api(format!("UIKit.UIColor.Prominence.{}", say(&step)), undef()), undef())}),
            ),
            light(),
        )
    }
    same!(
        each_of(
            &json!(["primary", "secondary", "tertiary", "quaternary"]),
            |step| prominence("UIKit.UIColor.red", &step)
        ),
        ["#ff0000ff", "#ff000080", "#ff000040", "#ff00002e"]
    );
    same!(
        each_of(&json!(["primary", "quaternary"]), |step| prominence(
            "UIKit.UIColor.secondaryLabel",
            &step
        )),
        ["#000000ff", "#3c3c432d"]
    );
    // Read back with `NSColor.usingColorSpace(.sRGB)`.
    same!(
        drawn(
            json!([[
                format!("{A}NSTextField.textColor"),
                api(
                    "AppKit.NSColor.init(red:green:blue:alpha:)",
                    json!({"red": v(0.2, undef()), "green": v(0.5, undef()), "blue": v(0.8, undef()), "alpha": v(1, undef())})
                )
            ]]),
            undef()
        )["color"],
        "#3380ccff"
    );
    same!(
        drawn(
            json!([[
                format!("{A}NSTextField.textColor"),
                api("AppKit.NSColor.systemBlue", undef()),
                undef(),
                light()
            ]]),
            undef()
        )["color"],
        "#0088ffff"
    );
    fn ink(value: impl Js) -> V {
        drawn(
            json!([[format!("{V}foregroundStyle(_:)"), {"style": v(&value, undef())}]]),
            undef(),
        )["color"]
            .clone()
    }
    // Read with `Color.resolve(in:)`.
    same!(
        ink(api(
            "SwiftUICore.Color.init(hue:saturation:brightness:opacity:)",
            json!({"hue": v(0.1, undef()), "saturation": v(0.5, undef()), "brightness": v(0.8, undef()), "opacity": v(1, undef())})
        )),
        "#cca366ff"
    );
    same!(
        ink(api(
            "SwiftUICore.Color.mix(with:by:in:)",
            json!({"self": v(red(), undef()), "rhs": v(json!([0, 0, 255, 255]), undef()), "fraction": v(0.5, undef())})
        )),
        "#8c53a2ff"
    );
    // A dynamic color needs the appearance.
    same!(
        size(&reasons(json!([[
            format!("{U}UILabel.textColor"),
            api("UIKit.UIColor.systemBlue", undef())
        ]]))),
        1
    );
}

#[test]
fn core_animation_border_shadow_masked_corners_and_y_axis_of_calayer() {
    // "The border is drawn inset from the receiver's bounds"; "borderColor defaults to opaque black".
    same!(drawn(json!([[format!("{L}borderWidth"), 2, "dp"]]), undef()), {"outlineColor": "#000000ff", "outlineStyle": "solid", "outlineWidth": "2dp", "outlineOffset": "-2dp"});
    same!(
        drawn(
            json!([
                [format!("{L}borderWidth"), 2, "dp"],
                [format!("{L}borderColor"), red()]
            ]),
            undef()
        )["outlineColor"],
        "#ff0000ff"
    );
    // Defaults: opaque black, offset (0, -3), radius 3. The radius is a standard deviation.
    same!(drawn(json!([[format!("{L}shadowOpacity"), 0.5]]), undef())["filter"], [{"kind": "dropShadow", "x": dp(0), "y": dp(-3), "blur": dp(6), "color": "#00000080"}]);
    let corners = json!([
        [format!("{L}cornerRadius"), 8, "dp"],
        [
            format!("{L}maskedCorners"),
            ["layerMinXMinYCorner", "layerMaxXMinYCorner"]
        ]
    ]);
    let made5 = drawn(&corners, undef());
    same!(
        json!([
            made5["borderTopLeftRadius"],
            made5["borderTopRightRadius"],
            made5["borderBottomLeftRadius"]
        ]),
        ["8dp", "8dp", "0dp"]
    );
    // An AppKit layer's y axis points up unless the superview is flipped.
    let mac = L.replace("iOS", "macOS");
    let one = json!([
        [format!("{}cornerRadius", mac), 8, "dp"],
        [format!("{}maskedCorners", mac), ["layerMinXMinYCorner"]]
    ]);
    same!(size(&reasons(cat(&[one.clone()]))), 1);
    same!(
        drawn(
            each_of(
                &one,
                |row6| json!([row6[0], row6[1], row6[2], {"yAxis": "down"}])
            ),
            undef()
        )["borderTopLeftRadius"],
        "8dp"
    );
    // NSView.h: degrees, counterclockwise about the frame's origin.
    fn turn(more: impl Js) -> V {
        drawn(
            json!([[format!("{A}NSView.frameRotation"), 30, undef(), more]]),
            undef(),
        )
    }
    same!(turn(undef()), {"transform": [{"rotate": {"degrees": -30}}], "transformOriginX": "0percent", "transformOriginY": "100percent"});
    same!(turn(json!({"yAxis": "down"})), {"transform": [{"rotate": {"degrees": 30}}], "transformOriginX": "0percent", "transformOriginY": "0percent"});
    same!(
        drawn(json!([[format!("{L}allowsGroupOpacity"), false]]), undef())["opacityCompositing"],
        "per-draw"
    );
}

#[test]
fn matrices_follow_cgaffinetransform_h_and_catransform3d_h() {
    let c = "CoreFoundation.CGAffineTransform.";
    fn matrix(value: impl Js) -> V {
        drawn(json!([[format!("{U}UIView.transform"), value]]), undef())["transform"][0].clone()
    }
    same!(matrix(api(format!("{c}init(a:b:c:d:tx:ty:)"), json!({"a": v(1, undef()), "b": v(2, undef()), "c": v(3, undef()), "d": v(4, undef()), "tx": v(5, undef()), "ty": v(6, undef())}))), {"matrix": {"a": 1, "b": 2, "c": 3, "d": 4, "e": 5, "f": 6}});
    // "t' = [ cos(angle) sin(angle) -sin(angle) cos(angle) 0 0 ]"
    same!(
        matrix(api(
            format!("{c}init(rotationAngle:)"),
            json!({"rotationAngle": v(PI / 2., undef())})
        ))["matrix3d"],
        [0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]
    );
    // "t' = [ 1 0 0 1 tx ty ] * t": the translation is scaled too.
    let scaled = api(
        format!("{c}init(scaleX:y:)"),
        json!({"scaleX": v(2, undef()), "y": v(3, undef())}),
    );
    same!(
        slice(
            &matrix(api(
                format!("{c}translatedBy(x:y:)"),
                json!({"self": v(&scaled, undef()), "x": v(5, undef()), "y": v(7, undef())})
            ))["matrix3d"],
            12,
            Some(14)
        ),
        [10, 21]
    );
    let undone = api(
        format!("{c}concatenating(_:)"),
        json!({"self": v(&scaled, undef()), "t2": v(api(format!("{c}inverted()"), json!({"self": v(&scaled, undef())})), undef())}),
    );
    same!(
        matrix(&undone)["matrix3d"],
        [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]
    );
    // A projection keeps x, y and w of a 4 by 4 matrix, about the top leading corner.
    let far = json!([1, 0, 0, 0.5, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
    let m = object(
        &list(&far)
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let i = i as f64;
                json!([
                    format!("m{}{}", (i / 4.).floor() + 1., i % 4. + 1.),
                    v(&n, undef())
                ])
            })
            .collect::<V>(),
    );
    let names = joined_by(
        &each_of(&keys(&m), |name| json!(format!("{}:", say(&name)))),
        "",
    );
    let projection = api(
        "SwiftUICore.ProjectionTransform.init(_:)",
        json!({"m": v(api(format!("QuartzCore.CATransform3D.init({names})"), &m), undef())}),
    );
    same!(drawn(json!([["iOS/SwiftUI.View.projectionEffect(_:)", {"transform": v(&projection, undef())}]]), undef()), {"transform": [{"matrix3d": far}], "transformOriginX": "0percent", "transformOriginY": "0percent"});
}

#[test]
fn swiftui_filters_and_shadows_match_what_its_renderer_draws() {
    // SwiftUI adds the brightness: 0.25 of black is 0.25 grey. (x - 0.5) * c + 0.5, then * b.
    let made7 = drawn(json!([[format!("{V}brightness(_:)"), 0.25]]), undef())["filter"].clone();
    let apply =
        |x: V| ((num(&x) - 0.5) * num(&made7[0]["amount"]) + 0.5) * num(&made7[1]["amount"]);
    for x in list(&json!([0, 0.3, 0.75])) {
        assert!((apply(x.clone()) - (num(&x) + 0.25)).abs() < 1e-5);
    }
    let down = drawn(json!([[format!("{V}brightness(_:)"), -0.25]]), undef())["filter"].clone();
    assert!(
        ((((0.8 * num(&down[0]["amount"])) - 0.5) * num(&down[1]["amount"]) + 0.5) - 0.55).abs()
            < 1e-5
    );
    // "color: The shadow's color" defaults to black at 33 percent; the radius is a deviation.
    same!(drawn(json!([[format!("{V}shadow(color:radius:x:y:)"), {"radius": dp(4)}]]), undef())["filter"], [{"kind": "dropShadow", "x": dp(0), "y": dp(0), "blur": dp(8), "color": "#00000054"}]);
    // Filters join in modifier order.
    same!(
        each_of(
            &drawn(
                json!([
                    [format!("{V}saturation(_:)"), 0.5],
                    [format!("{V}contrast(_:)"), 2]
                ]),
                undef()
            )["filter"],
            |f| f["kind"].clone()
        ),
        ["saturate", "contrast"]
    );
}

#[test]
fn a_later_modifier_that_paints_outside_an_effect_stays_unresolved() {
    let background =
        json!([format!("{V}background(_:ignoresSafeAreaEdges:)"), {"style": v(red(), undef())}]);
    says(
        &reasons(json!([[format!("{V}opacity(_:)"), 0.5], background]))[0],
        &["wrapper node"],
    );
    same!(drawn(json!([background, [format!("{V}opacity(_:)"), 0.5]]), undef()), {"background": "#ff0000ff", "opacity": 0.5, "opacityCompositing": "per-draw"});
}

#[test]
fn opacity_fades_each_drawing_of_a_view_and_a_view_that_is_a_group() {
    let made8 = json!([
        [format!("{V}opacity(_:)"), 0.5],
        [format!("{V}compositingGroup()"), {}]
    ]);
    fn compositing(facts: impl Js) -> V {
        drawn(&facts, undef())["opacityCompositing"].clone()
    }
    same!(compositing(json!([made8[0]])), "per-draw");
    same!(compositing(json!([made8[1], made8[0]])), "group");
    same!(compositing(json!([made8[0], made8[1]])), "per-draw");
    same!(drawn(json!([made8[1]]), undef())["isolation"], "isolate");
    same!(
        compositing(
            json!([[format!("{V}drawingGroup(opaque:colorMode:)"), {"opaque": v(false, undef())}], made8[0]])
        ),
        "group"
    );
    // An opaque group has black where the view is clear.
    same!(
        size(&reasons(
            json!([[format!("{V}drawingGroup(opaque:colorMode:)"), {"opaque": v(true, undef())}]])
        )),
        1
    );
}

#[test]
fn a_layer_with_a_flipped_geometry_mirrors_its_content_and_not_itself() {
    fn flipped(value: impl Js) -> V {
        convert_element(json!([fact(
            "iOS/QuartzCore.CALayer.isGeometryFlipped",
            &value,
            undef(),
            undef()
        )]))
    }
    let made9 = flipped(true)["parts"].clone();
    same!(made9[0]["on"], "content");
    same!(made9[0]["style"][0]["value"]["operations"], [{"scale": {"x": 1, "y": -1, "z": 1}}]);
    same!(flipped(false)["parts"], [{"on": "content", "style": [], "unresolvedStyle": []}]);
}

#[test]
fn a_mask_is_the_outline_of_its_shape_or_the_opacities_of_its() {
    fn mask(value: impl Js) -> V {
        json!([format!("{V}mask(_:)"), {"mask": v(&value, undef())}])
    }
    let circle = api("SwiftUICore.Circle.init()", undef());
    same!(
        drawn(json!([mask(&circle)]), undef()),
        drawn(
            json!([[format!("{V}clipShape(_:style:)"), {"shape": v(&circle, undef())}]]),
            undef()
        )
    );
    fn point(name: impl Js) -> V {
        let name = json!(name);
        v(
            api(format!("SwiftUICore.UnitPoint.{}", say(&name)), undef()),
            undef(),
        )
    }
    let colors = v(json!([[255, 0, 0, 255], [0, 0, 255, 0]]), undef());
    let fade = api(
        "SwiftUICore.LinearGradient.init(colors:startPoint:endPoint:)",
        json!({"colors": colors, "startPoint": point("leading"), "endPoint": point("trailing")}),
    );
    let made10 = drawn(json!([mask(&fade)]), undef());
    same!(made10["maskLayers"]["layers"][0]["paint"]["stops"], [{"color": "#000000ff"}, {"color": "#00000000"}]);
    // A shadow after the mask falls outside it, and so does a background.
    let shadow = json!([format!("{V}shadow(color:radius:x:y:)"), {"color": v(red(), undef()), "radius": dp(4)}]);
    says(
        &reasons(json!([mask(&fade), shadow]))[0],
        &["already clipped"],
    );
    says(
        &reasons(
            json!([mask(&fade), [format!("{V}background(_:ignoresSafeAreaEdges:)"), {"style": v(red(), undef())}]]),
        )[0],
        &["wrapper node"],
    );
}

#[test]
fn the_gradient_of_a_color_begins_lighter_when_it_is_dark_and_ends() {
    // The colors that `ImageRenderer` drew on macOS 26.5 at the two ends, and in the middle of the first.
    fn paint(color: impl Js, name: impl Js) -> V {
        let name = preset(name, "SwiftUICore.Color.gradient");
        drawn(json!([[format!("{V}background(_:ignoresSafeAreaEdges:)"), {"style": v(api(&name, json!({"self": v(&color, undef())})), undef())}]]), undef())["fillLayers"]["layers"][0]["paint"].clone()
    }
    same!(
        each_of(
            &paint(json!([51, 102, 204, 255]), undef())["stops"],
            |row11| row11["color"].clone()
        ),
        ["#5f8de9ff", "#3366ccff", "#3366ccff"]
    );
    same!(
        each_of(
            &paint(json!([255, 255, 255, 255]), undef())["stops"],
            |row12| row12["color"].clone()
        ),
        ["#ffffffff", "#ffffffff", "#e6e6e6ff"]
    );
}

#[test]
fn shapes_rounded_boxes_are_corner_radii_and_a_clip_circles_are() {
    fn clip(shape: impl Js) -> V {
        drawn(
            json!([[format!("{V}clipShape(_:style:)"), {"shape": v(&shape, undef())}]]),
            undef(),
        )
    }
    let rounded = clip(api(
        "SwiftUICore.RoundedRectangle.init(cornerRadius:style:)",
        json!({"cornerRadius": dp(12)}),
    ));
    // "style: RoundedCornerStyle = .continuous"
    same!(
        json!([
            rounded["borderTopLeftRadius"],
            rounded["cornerTopLeftShape"],
            rounded["overflowX"]
        ]),
        ["12dp", "continuous", "clip"]
    );
    same!(clip(api("SwiftUICore.Circle.init()", undef()))["clipShape"]["clips"], [{"shape": {"circle": {"radius": "closestSide"}}}]);
    let uneven = api(
        "SwiftUICore.UnevenRoundedRectangle.init(topLeadingRadius:bottomLeadingRadius:bottomTrailingRadius:topTrailingRadius:style:)",
        json!({"topLeadingRadius": dp(9)}),
    );
    let on = |direction: V| {
        drawn(
            json!([[format!("{V}clipShape(_:style:)"), {"shape": v(&uneven, undef())}, undef(), {"direction": direction}]]),
            undef(),
        )
    };
    same!(
        json!([
            on(json!("ltr"))["borderTopLeftRadius"],
            on(json!("rtl"))["borderTopRightRadius"],
            on(json!("rtl"))["borderTopLeftRadius"]
        ]),
        ["9dp", "9dp", "0dp"]
    );
}

#[test]
fn arguments_a_call_leaves_out_take_the_values_of_the_declaration() {
    // `init(alignment: VerticalAlignment = .center, spacing: CGFloat? = nil, …)`
    let stack = convert_element(json!([fact(
        "iOS/SwiftUICore.HStack.init(alignment:spacing:content:)",
        json!({}),
        undef(),
        undef()
    )]));
    same!(
        each_of(&slice(&stack["style"], 0, Some(2)), |row13| row13["value"]
            ["value"]
            .clone()),
        ["row", "center"]
    );
    says(
        &stack["unresolvedStyle"][0]["reason"],
        &["platform's own spacing"],
    );
    same!(drawn(json!([["iOS/SwiftUICore.ZStack.init(alignment:content:)", undef()]]), undef()), {"direction": "overlay", "justifyContent": "center", "alignItems": "center"});
    same!(drawn(json!([[format!("{V}border(_:width:)"), {"content": v(red(), undef())}]]), undef()), {"outlineStyle": "solid", "outlineWidth": "1dp", "outlineOffset": "-1dp", "outlineColor": "#ff0000ff"});
    same!(drawn(json!([[format!("{V}offset(x:y:)"), {"y": dp(4)}]]), undef())["transform"], [{"translate": {"x": dp(0), "y": dp(4)}}]);
    // "The default shape is Capsule": Applying Liquid Glass to custom views.
    same!(
        drawn(
            json!([[format!("{V}glassEffect(_:in:)"), undef()]]),
            undef()
        )["borderTopLeftRadius"],
        "9999dp"
    );
    // A default never replaces a given argument.
    same!(
        drawn(
            json!([["iOS/SwiftUICore.VStack.init(alignment:spacing:content:)", {"alignment": v("leading", undef()), "spacing": dp(4)}]]),
            undef()
        )["alignItems"],
        "start"
    );
}

#[test]
fn attributed_strings_and_paragraph_styles() {
    // NSAttributedString.h: a pattern alone draws nothing; strokeWidth is a percentage of the
    // font size, "negative values for stroke and fill".
    same!(drawn(json!([[format!("{}underlineStyle", say(&k())), ["single", "patternDash"]]]), undef()), {"textDecorationLine": "underline", "textDecorationStyle": "dashed"});
    same!(
        drawn(
            json!([[format!("{}underlineStyle", say(&k())), ["patternDash"]]]),
            undef()
        )["textDecorationLine"],
        "none"
    );
    // NSAttributedString.h: `byWord` draws the line only under the words. A label, a drawn
    // string and TextKit 2 draw it through the spaces too (measured, `text-underlined-words`).
    for key in list(&json!(["underlineStyle", "strikethroughStyle"])) {
        let owned = |owner: V| {
            convert_element(
                json!([{"platform": "iOS", "path": format!("UIKit.NSAttributedString.Key.{}", say(&key)), "value": ["single", "byWord"], "owner": owner, "from": from()}]),
            )
        };
        let skips = |owner: V| {
            list(&owned(owner.clone())["style"])
                .iter()
                .any(|row14| row14["property"] == "textDecorationSkipSpaces")
        };
        same!(
            json!([
                skips(json!("NSLayoutManager")),
                skips(json!("UILabel")),
                skips(undef())
            ]),
            [true, false, false]
        );
    }
    // NSFontDescriptor.h: "Glyph advancement"; 0 leaves the advances of the font.
    same!(drawn(json!([[format!("{U}UIFontDescriptor.AttributeName.fixedAdvance"), 9, "dp"]]), undef()), {"fixedGlyphAdvance": "9dp"});
    same!(drawn(json!([[format!("{U}UIFontDescriptor.AttributeName.fixedAdvance"), 0, "dp"]]), undef()), {"fixedGlyphAdvance": "none"});
    same!(drawn(json!([[format!("{}strokeWidth", say(&k())), -3]]), undef()), {"textStrokeWidth": "0.03em", "textFillColor": "currentcolor"});
    same!(
        drawn(json!([[format!("{}strokeWidth", say(&k())), 3]]), undef())["textFillColor"],
        "#00000000"
    );
    // NSParagraphStyle.h: a maximum of 0 is no limit; an indent of 0 or less counts from the
    // trailing margin; the first line has an indent of its own.
    let p = format!("{U}NSMutableParagraphStyle.");
    same!(drawn(json!([[format!("{p}minimumLineHeight"), 20, "dp"], [format!("{p}maximumLineHeight"), 0, "dp"]]), undef()), {"minLineBoxHeight": "20dp", "leadingDistribution": 1, "maxLineBoxHeight": "none"});
    same!(drawn(json!([[format!("{p}firstLineHeadIndent"), 4, "dp"], [format!("{p}headIndent"), 10, "dp"], [format!("{p}tailIndent"), -6, "dp"]]), undef()), {"textIndent": "-6dp", "paddingStart": "10dp", "paddingEnd": "6dp"});
    same!(
        size(&reasons(json!([[format!("{p}tailIndent"), 200, "dp"]]))),
        1
    );
}

#[test]
fn hidden_views_leave_a_stack_and_keep_their_place_elsewhere() {
    // UIStackView: "the stack view … removes hidden views from the layout".
    same!(drawn(json!([[format!("{U}UIView.isHidden"), true, undef(), {"parent": "row"}]]), undef()), {"display": "none"});
    same!(
        size(&reasons(json!([[format!("{U}UIView.isHidden"), true]]))),
        1
    );
}

#[test]
fn setters_name_the_state_and_the_part_they_set() {
    fn color(value: impl Js, state: impl Js) -> V {
        json!([format!("{U}UIButton.setTitleColor(_:for:)"), {"color": v(&value, undef()), "state": v(&state, undef())}])
    }
    let facts = json!([
        color(red(), "highlighted"),
        color(json!([0, 0, 255, 255]), "normal")
    ]);
    same!(drawn(&facts, json!({"on": "title"})), {"color": "#0000ffff"});
    same!(drawn(&facts, json!({"on": "title", "state": "highlighted"})), {"color": "#ff0000ff"});
    // A state that is not known must not read as the usual one.
    let unknown = convert_element(json!([fact(
        format!("{U}UIButton.setTitleColor(_:for:)"),
        json!({"color": v(red(), undef()), "state": v(NULL, undef())}),
        undef(),
        undef()
    )]));
    assert!(!holds(&json!(unknown.clone().to_string()), "#ff0000ff"));
}

#[test]
fn the_appearance_of_a_bar_item_holds_in_its_own_state() {
    fn text(color: impl Js) -> V {
        v(
            json!({"titleTextAttributes": v(json!({"foregroundColor": v(&color, undef())}), undef())}),
            undef(),
        )
    }
    let bars = json!([
        [
            "UITabBarAppearance.stackedLayoutAppearance",
            "item/title",
            ["selected", "focused"]
        ],
        [
            "UINavigationBarAppearance.buttonAppearance",
            "button/title",
            ["highlighted", "focused"]
        ]
    ]);
    for row15 in list(&bars) {
        for state in list(&row15[2]) {
            let facts = json!([[format!("{U}{}", say(&row15[0])), {"normal": text(json!([0, 0, 255, 255])), (word(&state)): text(red())}]]);
            same!(drawn(&facts, json!({"on": row15[1]})), {"color": "#0000ffff"});
            same!(drawn(&facts, json!({"on": row15[1], "state": state})), {"color": "#ff0000ff"});
        }
    }
}

#[test]
fn members_of_a_shared_type_mean_the_same_on_both_platforms() {
    same!(
        call(
            "definingInput",
            json!([format!("{A}NSMutableParagraphStyle.lineSpacing")])
        ),
        format!("{U}NSParagraphStyle.lineSpacing")
    );
    same!(
        call(
            "definingInput",
            json!(["macOS/SwiftUICore.Text.kerning(_:)"])
        ),
        format!("{V}kerning(_:)")
    );
    same!(
        drawn(
            json!([[format!("{A}NSMutableParagraphStyle.lineSpacing"), 4, "dp"]]),
            undef()
        )["lineSpacing"],
        "4dp"
    );
    let through = "adapters/native-map/inputs.mts#throughFamilies";
    for row16 in list(&apple()["families"]) {
        let home = format!("{}.", word(&row16["from"]));
        for type_ in list(&row16["types"]) {
            // The name is known when it is a member of the home of the family.
            let own = format!("{}.member", word(type_));
            let names = [own.clone(), format!("{home}member")].into_iter();
            let known = names.filter(|name| name.starts_with(&home));
            let known: Map<_, _> = known.map(|name| (name, json!(true))).collect();
            let known = json!({"$log": "asked", "table": known, "returns": false});
            let reply = batch(vec![
                json!(["$call", [null, {"$export": through}, [own, known]]]),
            ]);
            begins(&reply[0]["value"], &home);
        }
    }
}

/// Structures that a sample spells member by member.
fn whole() -> V {
    json!({"stroke": {"value": api("SwiftUICore.StrokeStyle.init(lineWidth:lineCap:lineJoin:miterLimit:dash:dashPhase:)", json!({"lineWidth": dp(3)}))}, "angle": {"value": api("SwiftUICore.Angle.degrees(_:)", json!({"degrees": v(45, undef())}))}, "anchor": {"value": api("SwiftUICore.UnitPoint.topLeading", undef())}, "transform": {"value": [2, 0, 0, 2, 5, 6]}, "content": {"value": red()}, "fill": {"value": api("SwiftUICore.FillStyle.init(eoFill:antialiased:)", json!({"eoFill": v(true, undef())}))}, "alignment": {"value": api("SwiftUICore.Alignment.topLeading", undef())}, "insets": {"value": api("SwiftUICore.EdgeInsets.init(top:leading:bottom:trailing:)", json!({"top": dp(1), "leading": dp(2), "bottom": dp(3), "trailing": dp(4)}))}})
}
/// Builds a value in the form an alias takes from the defining entry's sample.
fn in_form(form: &V, value: &V, unit: &V, as_: &str) -> Option<V> {
    if !truthy(form) {
        return Some(json!({"value": value, "unit": sent(unit)}));
    }
    if form.get("is").is_some() {
        return Some(json!({"value": undef(), "unit": undef()}));
    }
    let named = |part: &str| form[part].as_object().into_iter().flatten();
    // A sample of a member of an argument that this name leaves out does not apply to it.
    let members = || value.as_object().into_iter().flatten();
    if named("given").any(|(name, _)| {
        let member = format!("{name}.");
        members().any(|(key, _)| key.starts_with(&member))
    }) {
        return None;
    }
    if let Some(arg) = form["arg"].as_str() {
        let whole = whole();
        let form = match arg {
            "style" if as_.contains("Shape.stroke") => "stroke",
            "style" if as_.contains("Shape.fill") => "fill",
            "style" => "content",
            arg => arg,
        };
        let only = or(&value[arg], &whole[form]);
        return truthy(only)
            .then(|| json!({"value": sent(&only["value"]), "unit": sent(&only["unit"])}));
    }
    let mut args = value.clone();
    if let Some(take) = form["take"].as_str() {
        args = json!({(take): v(value, unit)});
    } else if truthy(&form["rename"]) {
        let mine = |name: &String| {
            let mut renamed = named("rename");
            let found = renamed.find(|(_, theirs)| *theirs == name);
            found.map_or(name, |(mine, _)| mine).clone()
        };
        args = members()
            .map(|(name, arg)| (mine(name), arg.clone()))
            .collect();
    }
    let dropped = form["drop"].as_array().into_iter().flatten();
    let mut fixed: Vec<_> = dropped.map(|name| (word(name), NULL)).collect();
    fixed.extend(named("only").map(|(name, allowed)| (name.as_str(), allowed[0].clone())));
    fixed.extend(
        form["stateFrom"]
            .as_str()
            .map(|name| (name, json!("normal"))),
    );
    fixed.extend(form["onFrom"].as_str().map(|name| (name, json!("slot"))));
    for (name, value) in fixed {
        args = with(
            if args.is_object() { args } else { json!({}) },
            json!({(name): {"value": value}}),
        );
    }
    let unit = if truthy(&form["take"]) || truthy(&form["rename"]) {
        undef()
    } else {
        sent(unit)
    };
    Some(json!({"value": args, "unit": unit}))
}
/// The value of the defining entry with the arguments that the other name leaves out.
fn with_given(form: impl Js, value: impl Js) -> V {
    let form = json!(form);
    let value = json!(value);
    if !truthy(&form["given"]) || truthy(&form["arg"]) {
        return value;
    }
    let given = each_of(
        &pairs(&form["given"]),
        |row20| json!([row20[0], {"value": row20[1]}]),
    );
    with(object(&given), value.clone())
}
/// The facts of the same element without which the entry is not drawn.
fn companions(rule: &V, all: &BTreeMap<String, Vec<V>>) -> V {
    each_of(
        &cat(&[
            each_of(
                &keep(&or(&rule["context"], &json!([])).clone(), |c| {
                    c["when"] == "missing"
                }),
                |c| flat(&json!([c["input"]]))[0].clone(),
            ),
            slice(
                &or(&rule["inherit"]["inputs"], &json!([])).clone(),
                0,
                Some(1),
            ),
        ]),
        |input| {
            let made21 = all[word(input)][0].clone();
            (if truthy(&rule["inherit"]) {
                fact(
                    format!("{V}font(_:)"),
                    api("SwiftUICore.Font.body", undef()),
                    undef(),
                    light(),
                )
            } else {
                fact(&input, &made21["value"], &made21["unit"], undef())
            })
        },
    )
}
#[test]
fn every_alias_converts_like_the_entry_that_defines_it() {
    let mut all: BTreeMap<String, Vec<V>> = BTreeMap::new();
    for sample in list(&script("native-samples.mjs#samples", json!([]))) {
        let input = word(&sample["input"]).to_owned();
        all.entry(input).or_default().push(sample.clone());
    }
    let mut compared = 0;
    let mut silent = Vec::new();
    for row22 in list(&apple()["platforms"]) {
        for row23 in list(&row22["aliases"]) {
            let home = or(&row23["from"], &row22["platform"].clone()).clone();
            let rule = call(
                "adapters/native-map/style-facts.mts#ruleFor",
                json!([format!("{}/{}", word(&home), word(&row23["as"]))]),
            );
            assert!(truthy(&rule), "{}", say(&row23["as"]));
            let flipped = json!({"yAxis": "down", "direction": "ltr"});
            let mine = json!(
                all.get(&format!("{}/{}", word(&home), word(&row23["as"])))
                    .cloned()
                    .unwrap_or_default()
            );
            for path in list(&row23["inputs"]) {
                let input = format!("{}/{}", say(&row22["platform"]), say(&path));
                check(
                    &call("definingInput", json!([input])),
                    &json!(format!("{}/{}", say(&home), say(&row23["as"]))),
                    &input,
                );
                let mut resolved = known(&rule["part"]);
                for sample in list(
                    &(if row23["value"].get("is").is_none() {
                        mine.clone()
                    } else {
                        json!([{"value": row23["value"]["is"]}])
                    }),
                ) {
                    let Some(given) = in_form(
                        &row23["value"],
                        &sample["value"],
                        &sample["unit"],
                        word(&row23["as"]),
                    ) else {
                        continue;
                    };
                    let extra = with(
                        flipped.clone(),
                        (if truthy(&sample["parent"]) {
                            json!({"parent": sample["parent"]})
                        } else {
                            json!({})
                        }),
                    );
                    let others = cat(&[
                        each_of(&or(&sample["with"], &json!([])).clone(), |row24| {
                            fact(&row24[0], &row24[1], undef(), undef())
                        }),
                        companions(&rule, &all),
                    ]);
                    let direct = convert_element(each_of(
                        &cat(&[
                            others.clone(),
                            json!([with(
                                fact(
                                    format!("{}/{}", say(&home), say(&row23["as"])),
                                    with_given(&row23["value"], &sample["value"]),
                                    &sample["unit"],
                                    &extra
                                ),
                                json!({"platform": row22["platform"]})
                            )]),
                        ]),
                        |f| {
                            with(
                                f.clone(),
                                (if equal(&f["path"], &row23["as"]) {
                                    json!({"platform": home})
                                } else {
                                    json!({})
                                }),
                            )
                        },
                    ));
                    let output = convert_element(cat(&[
                        others.clone(),
                        json!([fact(&input, &given["value"], &given["unit"], &extra)]),
                    ]));
                    fn styles(o: impl Js) -> V {
                        let o = json!(o);
                        each_of(
                            &flat(&each_of(
                                &cat(&[json!([o]), or(&o["parts"], &json!([])).clone()]),
                                |p| p["style"].clone(),
                            )),
                            |row25| json!([row25["property"], row25["value"]]),
                        )
                    }
                    let made26 = json!([styles(&direct), styles(&output)]);
                    if !truthy(&row23["value"]["arg"]) {
                        check(
                            &made26[1],
                            &made26[0],
                            &format!("{input} as {}", say(&row23["as"])),
                        );
                    } else {
                        for row27 in list(&made26[1]) {
                            assert!(
                                row27[1]["kind"] == "unresolved" || truthy(&row27[0]),
                                "{}",
                                input
                            );
                        }
                    }
                    if truthy(&json!(size(&made26[1]))) {
                        resolved = true;
                        if truthy(
                            &(if truthy(&row23["on"]) {
                                row23["on"].clone()
                            } else {
                                row23["part"].clone()
                            }),
                        ) || (truthy(&rule["on"]) && !known(&row23["part"]))
                            || truthy(&row23["value"]["onFrom"])
                        {
                            assert!(truthy(&json!(size(&output["parts"]))), "{}", input);
                        }
                    }
                }
                if truthy(&rule["noEffect"]) && !truthy(&json!(size(&rule["writes"]))) {
                    resolved = true;
                }
                if !resolved {
                    silent.push(input);
                }
                compared += 1;
            }
        }
    }
    same!(silent, []);
    let aliases = entries_of("inputs.mts#nativeAliases");
    let own = list(&aliases).iter().filter(|row| on_apple(&row[0]));
    assert_eq!(compared, own.count());
}

#[test]
fn every_bundle_opens_into_inputs_that_are_known() {
    let names = |export: &str| each_of(&entries_of(export), |row| row[0].clone());
    let members = cat(&[
        each_of(&registry()["entries"], |e| e["input"].clone()),
        names("inputs.mts#nativeAliases"),
        names("inputs.mts#nativeGaps"),
    ]);
    for row28 in list(&entries_of("inputs.mts#nativeBundles")) {
        if !on_apple(&row28[0]) {
            continue;
        }
        let homes = cat(&[
            json!([row28[1]["type"]]),
            each_of(
                &keep(&apple()["families"], |f| {
                    holds(&f["types"], &row28[1]["type"])
                }),
                |f| f["from"].clone(),
            ),
        ]);
        assert!(
            list(&members).iter().any(|name| list(&homes)
                .iter()
                .any(|home| word(&name).starts_with(&format!("{}.", say(&home))))),
            "{} of {}",
            say(&row28[0]),
            say(&row28[1]["type"])
        );
    }
}

#[test]
fn every_constant_and_color_of_the_value_table_resolves() {
    let table = entries_of("native-values.mts#nativeValues");
    let resolve = json!({"$export": "adapters/native-map/native-values.mts#resolveValues"});
    let problem_of = json!({"$export": "adapters/native-map/inputs.mts#problemOf"});
    let rows = list(&table)
        .iter()
        .filter(|row29| !truthy(&row29[1]["make"]));
    let asked: Vec<_> = rows
        .flat_map(|row29| ["light", "dark"].map(|color_scheme| (row29, color_scheme)))
        .collect();
    // The problem of a value is known by its identity, so both calls are of one batch.
    let steps = asked.iter().flat_map(|(row29, color_scheme)| {
        let made30 = split(&row29[0]);
        let environment = json!({"colorScheme": color_scheme, "contentSize": "large", "accentColor": "multicolor"});
        let fact = json!({"platform": made30["platform"], "path": "x", "value": api(&made30["path"], undef()), "environment": environment});
        [
            json!(["$call", ["resolved", resolve, [[fact]]]]),
            json!(["$call", [null, problem_of, [{"$ref": "resolved.0.value"}]]]),
        ]
    });
    let replies = batch(steps.collect());
    for ((row29, _), reply) in asked.iter().zip(replies.chunks(2)) {
        let (value, problem) = (&reply[0]["value"][0]["value"], &reply[1]);
        let input = word(&row29[0]);
        if row29[1].get("constant").is_some_and(V::is_null) {
            assert!(value.is_null(), "{input}: {value}");
        } else {
            assert!(!equal(value, &undef()), "{input}: {}", reply[0]);
            assert_eq!(problem["value"], undef(), "{input}: {problem}");
        }
    }
    assert!(asked.len() > 1000, "{}", asked.len());
}

#[test]
fn what_does_not_convert_says_why_and_names_an_input_that_exists() {
    let names = |rows: &V| each_of(rows, |row| row["input"].clone());
    let own = |export: &str| each_of(&entries_of(export), |row| row[0].clone());
    let every = cat(&[
        names(&registry()["entries"]),
        names(&registry()["unconverted"]),
        own("inputs.mts#nativeAliases"),
        own("inputs.mts#nativeBundles"),
        own("inputs.mts#nativeGaps"),
        own("native-values.mts#nativeValues"),
    ]);
    let names: BTreeSet<_> = list(&every).iter().map(word).collect();
    let table: Map<_, _> = names
        .iter()
        .map(|name| ((*name).into(), json!(true)))
        .collect();
    let table = json!({"$log": "asked", "table": table, "returns": false});
    let through = json!({"$export": "adapters/native-map/inputs.mts#throughFamilies"});
    let groups = list(&apple()["platforms"]).iter();
    let needed: Vec<_> = groups
        .flat_map(|row32| list(&row32["unconverted"]))
        .filter(|row33| row33["reason"] == "component")
        .map(|row33| &row33["needs"])
        .collect();
    let mut steps = vec![json!(["$let", ["known", table]])];
    let asked = needed.iter();
    steps.extend(asked.map(|needs| json!(["$call", [null, through, [needs, {"$ref": "known"}]]])));
    for (needs, reply) in needed.iter().zip(&batch(steps)[1..]) {
        assert!(names.contains(word(&reply["value"])), "{needs}: {reply}");
    }
    for row32 in list(&apple()["platforms"]) {
        for row33 in list(&row32["unconverted"]) {
            assert!(
                known(&registry()["reasons"][word(&row33["reason"])]),
                "{}",
                say(&row33["reason"])
            );
            assert!(truthy(&row33["needs"]), "{}", say(&row33["reason"]));
            let made34 = row33["inputs"].clone();
            let result = convert_element(json!([fact(
                format!("{}/{}", say(&row32["platform"]), say(&made34[0])),
                1,
                undef(),
                undef()
            )]));
            check(&result["style"], &json!([]), word(&made34[0]));
            let words = if row33["reason"] == "surroundings" {
                "It depends on "
            } else {
                "Not converted: "
            };
            begins(&result["unresolvedStyle"][0]["reason"], words);
        }
    }
    same!(measured()["schemaVersion"], 1);
}

#[test]
fn one_path_with_two_overloads_takes_a_plain_length_a_structure_or() {
    let padding = "iOS/SwiftUICore.View.padding(_:)";
    fn dp(value: impl Js) -> V {
        json!({"value": value, "unit": "dp"})
    }
    let sides = json!({"top": dp(1), "leading": dp(2), "bottom": dp(3), "trailing": dp(4)});
    let insets =
        json!({"api": "SwiftUICore.EdgeInsets.init(top:leading:bottom:trailing:)", "args": sides});
    let each = json!({"paddingTop": "1dp", "paddingBottom": "3dp", "paddingStart": "2dp", "paddingEnd": "4dp"});
    same!(drawn(json!([[padding, 16, "dp"]]), undef()), {"paddingTop": "16dp", "paddingBottom": "16dp", "paddingStart": "16dp", "paddingEnd": "16dp"});
    for value in list(&json!([insets, {"insets": {"value": insets}}, {"insets": {"value": sides}}]))
    {
        same!(drawn(json!([[padding, value]]), undef()), each);
    }
    // The call with a set of edges is another overload, so a lone length is not read as it.
    same!(
        reasons(json!([["iOS/SwiftUICore.View.padding(_:_:)", 16, "dp"]])),
        ["Unresolved native style value or unit"]
    );
    fn scale(value: impl Js) -> V {
        convert_element(json!([fact(
            "iOS/SwiftUICore.View.scaleEffect(_:anchor:)",
            json!({"scale": {"value": value}}),
            undef(),
            undef()
        )]))["style"][0]["value"]["operations"]
            .clone()
    }
    same!(scale(2), [{"scale": {"x": 2, "y": 2}}]);
    same!(scale(json!({"width": {"value": 2}, "height": {"value": 3}})), [{"scale": {"x": 2, "y": 3}}]);
}

#[test]
fn insets_grow_by_the_larger_one_of_the_two_corners_on_each_side() {
    fn dp(value: impl Js) -> V {
        json!({"value": value, "unit": "dp"})
    }
    fn corner(width: impl Js, height: impl Js) -> V {
        json!({"value": {"width": width, "height": height}})
    }
    fn insets(top: impl Js, leading: impl Js, bottom: impl Js, trailing: impl Js) -> V {
        let top = json!(top);
        let leading = json!(leading);
        let bottom = json!(bottom);
        let trailing = json!(trailing);
        json!({"api": "SwiftUICore.EdgeInsets.init(top:leading:bottom:trailing:)", "args": {"top": dp(&top), "leading": dp(&leading), "bottom": dp(&bottom), "trailing": dp(&trailing)}})
    }
    fn grown(self_: impl Js, by: impl Js, edges: impl Js) -> V {
        let by = json!(by);
        let edges = json!(edges);
        let value = json!({"api": "SwiftUICore.EdgeInsets.inset(by:edges:)", "args": with(json!({"self": {"value": self_}, "by": {"value": by}}), (if truthy(&edges) { json!({"edges": {"value": edges}}) } else { json!({}) }))});
        let made35 = drawn(
            json!([["macOS/SwiftUICore.View.padding(_:)", value]]),
            undef(),
        );
        each_of(
            &json!([
                made35["paddingTop"],
                made35["paddingStart"],
                made35["paddingBottom"],
                made35["paddingEnd"]
            ]),
            |v| json!(points(v)),
        )
    }
    // Measured on macOS 26.5 and under Mac Catalyst.
    let buttons = json!({"topLeading": corner(70, 30), "topTrailing": corner(20, 44)});
    same!(
        grown(insets(10, 10, 10, 10), &buttons, undef()),
        [54, 80, 10, 30]
    );
    same!(
        grown(insets(4, 50, 0, 6), &buttons, "horizontal"),
        [4, 120, 0, 26]
    );
    let below = json!({"bottomLeading": corner(9, 33), "bottomTrailing": corner(25, 18)});
    same!(
        grown(insets(0, 0, 0, 0), &below, json!(["top", "trailing"])),
        [0, 0, 0, 25]
    );
    same!(grown(insets(0, 0, 0, 0), &below, undef()), [0, 9, 33, 25]);
}

#[test]
fn a_popover_keeps_to_the_room_beside_its_source_unless_it_may() {
    // dui-layout's `popover_room_layout` compares these sizes with an iPad's popovers.
    let overlap = format!("{U}UIPopoverPresentationController.canOverlapSourceViewRect");
    let convert = |value: V| drawn(json!([[overlap, value]]), undef());
    let none = "none";
    same!(convert(json!(true)), {"maxWidth": none, "maxHeight": none});
    fn room(more: impl Js) -> V {
        let more = json!(more);
        json!({"kind": "lengthExpression", "expression": {"kind": "sum", "terms": cat(&[json!([{"kind": "dimension", "value": 100, "unit": "percent"}, {"kind": "dimension", "value": -13, "unit": "px"}]), more.clone()])}})
    }
    let half = json!({"kind": "product", "factors": [{"kind": "number", "value": 0.5}, {"kind": "anchor", "size": true, "side": "width"}]});
    same!(convert(json!(false)), {"maxWidth": room(json!([half])), "maxHeight": room(json!([]))});
    same!(size(&reasons(json!([[overlap, "yes"]]))), 1);
}

#[test]
fn replicator_copies_tick_marks_and_image_scales_follow_the_sdk() {
    // CAReplicatorLayer.h: the transform makes instance k from instance k-1 around the center;
    // the color offsets are added once per instance.
    let r = "iOS/QuartzCore.CAReplicatorLayer.";
    let made36 = json!([(PI / 6.).cos() * 2., (PI / 6.).sin() * 2.]);
    let turned = json!([
        made36[0],
        made36[1],
        0,
        0,
        -num(&made36[1]),
        made36[0],
        0,
        0,
        0,
        0,
        1,
        0,
        12,
        -4,
        0,
        1
    ]);
    let step = json!({"repeatedCopyOffsetX": "12dp", "repeatedCopyOffsetY": "-4dp", "repeatedCopyTurn": 30, "repeatedCopyScale": 2});
    same!(
        drawn(json!([[format!("{r}instanceTransform"), turned]]), undef()),
        step
    );
    // A layer whose y axis points up turns and moves the other way on screen.
    let mac = format!("{}instanceTransform", r.replace("iOS", "macOS"));
    same!(
        drawn(json!([[mac, turned]]), undef()),
        with(
            step.clone(),
            json!({"repeatedCopyOffsetY": "4dp", "repeatedCopyTurn": -30})
        )
    );
    let skewed = json!([1, 0, 0, 0, 0.5, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
    let deep = json!([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 5, 1]);
    for matrix in list(&json!([skewed, deep])) {
        same!(
            size(&reasons(json!([[format!("{r}instanceTransform"), matrix]]))),
            1
        );
    }
    same!(drawn(json!([[format!("{r}instanceCount"), 6], [format!("{r}instanceAlphaOffset"), -0.2]]), undef()), {"repeatedCopies": 6, "repeatedCopyOpacityStep": -0.2});
    // CAReplicatorLayer.h: instanceDelay is in seconds.
    same!(drawn(json!([[format!("{r}instanceDelay"), 0.25]]), undef()), {"repeatedCopyDelay": 250});
    same!(
        size(&reasons(json!([[format!("{r}instanceRedOffset"), 1.5]]))),
        1
    );
    same!(size(&reasons(json!([[format!("{r}instanceCount"), 0]]))), 1);
    // NSSliderCell.h: leading is above and trailing is below; below is the default side.
    let s = format!("{A}NSSlider.");
    for row37 in list(&json!([
        ["below", "after"],
        ["above", "before"],
        ["leading", "before"],
        ["trailing", "after"]
    ])) {
        same!(
            drawn(json!([[format!("{s}tickMarkPosition"), row37[0]]]), undef())["tickMarkSide"],
            row37[1]
        );
    }
    same!(
        drawn(json!([[format!("{s}numberOfTickMarks"), 11]]), undef())["tickMarks"],
        11
    );
    same!(
        drawn(
            json!([[format!("{A}NSLevelIndicator.numberOfTickMarks"), 5]]),
            undef()
        )["tickMarks"],
        5
    );
    let ticks = format!(
        "{U}UISlider.TrackConfiguration.init(allowsTickValuesOnly:neutralValue:enabledRange:numberOfTicks:)"
    );
    same!(
        drawn(
            json!([[ticks, {"numberOfTicks": v(5, undef()), "allowsTickValuesOnly": v(false, undef())}]]),
            undef()
        )["tickMarks"],
        5
    );
    // A neutral value fills the track from another point, which the model does not hold.
    same!(
        size(&reasons(
            json!([[ticks, {"numberOfTicks": v(5, undef()), "neutralValue": v(0.5, undef())}]])
        )),
        1
    );
    // The scale of an image made from pixels is the pixels per point of its natural size.
    let image = format!("{U}UIImage.init(cgImage:scale:orientation:)");
    same!(
        drawn(
            json!([[image, {"cgImage": v("photo", undef()), "scale": v(2, undef()), "orientation": v("up", undef())}]]),
            undef()
        )["imageResolution"],
        2
    );
    same!(
        size(&reasons(
            json!([[image, {"cgImage": v("photo", undef()), "scale": v(2, undef()), "orientation": v("sideways", undef())}]])
        )),
        1
    );
    same!(
        drawn(
            json!([[format!("{}init(decorative:scale:orientation:)", V.replace("View.", "Image.")), {"cgImage": v("photo", undef()), "scale": v(3, undef())}]]),
            undef()
        )["imageResolution"],
        3
    );
    same!(
        drawn(json!([[format!("{L}contentsScale"), 2]]), undef())["imageResolution"],
        2
    );
    // CAReplicatorLayer.h: instanceColor is "the color to multiply the first instance by".
    same!(
        drawn(json!([[format!("{r}instanceColor"), red()]]), undef())["repeatedCopyColor"],
        "#ff0000ff"
    );
}

#[test]
fn ignoressafearea_names_its_regions_then_its_edges_both_all_by() {
    // SwiftUICore.swiftinterface: `ignoresSafeArea(_ regions: SafeAreaRegions = .all,
    // edges: Edge.Set = .all)`.
    let call = format!("{V}ignoresSafeArea(_:edges:)");
    same!(drawn(json!([[call, {}]]), undef())["safeAreaInsets"], "all");
    same!(
        drawn(
            json!([[call, {"regions": v("keyboard", undef())}]]),
            undef()
        )["safeAreaInsets"],
        "keyboard"
    );
    same!(
        drawn(
            json!([[call, {"regions": v("container", undef()), "edges": v("vertical", undef())}]]),
            undef()
        )["safeAreaInsets"],
        "container top bottom"
    );
    same!(
        drawn(
            json!([[call, {"edges": v(json!(["leading", "top"]), undef())}]]),
            undef()
        )["safeAreaInsets"],
        "all top start"
    );
    same!(
        size(&reasons(
            json!([[call, {"regions": v("everything", undef())}]])
        )),
        1
    );
    // The older modifier leaves out the safe area of the screen, not that of the keyboard.
    same!(
        drawn(
            json!([[format!("{V}edgesIgnoringSafeArea(_:)"), "all"]]),
            undef()
        )["safeAreaInsets"],
        "container"
    );
}

#[test]
fn a_permitted_popover_arrow_direction_names_the_arrow_edge_and_the() {
    // UIPopoverArrowDirection: `.up` is "an arrow that points upward", so the arrow is on the
    // top edge of the popover, which sits below its source; `.any` leaves the choice to UIKit.
    let permitted = format!("{U}UIPopoverPresentationController.permittedArrowDirections");
    same!(drawn(json!([[permitted, "up"]]), undef()), {"anchorPlacement": "bottom", "popoverArrowEdge": "top", "placementFallbacks": "none"});
    same!(drawn(json!([[permitted, "left"]]), undef()), {"anchorPlacement": "right", "popoverArrowEdge": "left", "placementFallbacks": "none"});
    same!(drawn(json!([[permitted, "any"]]), undef()), {"anchorPlacement": "auto", "popoverArrowEdge": "auto", "placementFallbacks": "none"});
    same!(size(&reasons(json!([[permitted, ["up", "down"]]]))), 1);
}

#[test]
fn a_popover_keeps_the_height_of_its_arrow_to_its_source_and_takes() {
    let permitted = format!("{U}UIPopoverPresentationController.permittedArrowDirections");
    let height = format!("{U}UIPopoverBackgroundViewMethods.arrowHeight()");
    let margins = |direction: V| {
        keep(
            &pairs(&drawn(
                json!([[height, 18, "dp", {"direction": "ltr"}], [permitted, direction]]),
                undef(),
            )),
            |row38| word(&row38[0]).starts_with("margin"),
        )
    };
    same!(
        each_of(&json!(["up", "down", "left", "right", "any"]), |one| {
            each_of(&margins(one.clone()), |row39| row39[0].clone())
        }),
        [
            ["marginTop"],
            ["marginBottom"],
            ["marginStart"],
            ["marginEnd"],
            []
        ]
    );
    let size = json!([format!("{U}UIViewController.preferredContentSize"), {"width": {"value": 120, "unit": "dp"}, "height": {"value": 60, "unit": "dp"}}]);
    same!(
        drawn(json!([size, [permitted, "up"]]), undef())["boxSizing"],
        "content-box"
    );
    says(&reasons(json!([size]))[0], &["Only a popover"]);
}

#[test]
fn an_image_paint_repeats_a_part_of_its_image_from_where_swiftui() {
    // Measured with ImageRenderer on macOS 26.5: a quarter into an image of 24 by 16 pixels at
    // two pixels a point, a tile begins 5.75 and 3.75 pixels from the corner of the shape.
    let image = json!({"path": "tile.png", "width": 24, "height": 16, "scale": 2});
    fn paint(args: impl Js) -> V {
        json!({"style": v(json!({"api": "SwiftUICore.ImagePaint.init(image:sourceRect:scale:)", "args": args}), undef())})
    }
    let background = format!("{V}background(_:ignoresSafeAreaEdges:)");
    let part = json!({"x": 0.25, "y": 0.25, "width": 0.5, "height": 0.5});
    let given = json!({"image": v(&image, undef()), "sourceRect": v(&part, undef()), "scale": v(1, undef())});
    let made40 =
        drawn(json!([[background, paint(&given)]]), undef())["fillLayers"]["layers"].clone();
    same!(made40[0]["paint"]["part"], [0.25, 0.25, 0.5, 0.5]);
    same!(
        json!([
            made40[0]["size"]["width"]["value"],
            made40[0]["size"]["height"]["value"]
        ]),
        [6, 4]
    );
    let made41 = made40[0]["position"].clone();
    same!(
        json!([
            made41["x"]["offset"]["value"],
            made41["y"]["offset"]["value"]
        ]),
        [2.875, 1.875]
    );
    let made42 = drawn(
        json!([[background, paint(json!({"image": v(&image, undef())}))]]),
        undef(),
    )["fillLayers"]["layers"]
        .clone();
    same!(
        json!([
            made42[0]["paint"]["part"],
            made42[0]["position"]["x"]["offset"]
        ]),
        [undef(), undef()]
    );
    let named = v(
        json!({"api": "SwiftUICore.ShapeStyle.image(_:sourceRect:scale:)", "args": {"_": given["image"], "sourceRect": given["sourceRect"], "scale": given["scale"]}}),
        undef(),
    );
    same!(
        drawn(json!([[background, {"style": named}]]), undef())["fillLayers"]["layers"],
        [made40[0]]
    );
    // Without its pixels an image has no size.
    same!(
        size(&reasons(json!([[
            background,
            paint(json!({"image": v(json!({"path": "tile.png"}), undef())}))
        ]]))),
        1
    );
}

#[test]
fn contentsrect_and_contentscenter_are_unit_rectangles_of_the() {
    // CALayer.h: contentsRect is "a rectangle, in the unit coordinate space, that defines the
    // portion of the layer's contents that should be used"; contentsCenter "defines how the
    // layer contents are scaled": its outside keeps its size while the inside stretches.
    fn one(path: impl Js, value: impl Js, more: impl Js) -> V {
        convert_element(json!([fact(&path, &value, undef(), &more)]))
    }
    fn pct(value: impl Js) -> V {
        json!({"value": value, "unit": "percent"})
    }
    let crop = one(
        format!("{L}contentsRect"),
        json!({"x": 0.5, "y": 0, "width": 0.5, "height": 0.25}),
        undef(),
    )["style"][0]["value"]
        .clone();
    same!(crop, {"kind": "clipShape", "clips": [{"shape": {"xywh": {"x": pct(50), "y": pct(0), "width": pct(50), "height": pct(25)}}}]});
    let center = one(
        format!("{L}contentsCenter"),
        json!({"x": 0.25, "y": 0.5, "width": 0.5, "height": 0}),
        undef(),
    )["style"][0]["value"]
        .clone();
    same!(center, {"kind": "imageSlice", "slice": {"top": pct(50), "right": pct(25), "bottom": pct(50), "left": pct(25)}, "repeat": {"x": "stretch", "y": "stretch"}});
    // The whole image, the default, cuts nothing.
    same!(drawn(json!([[format!("{L}contentsCenter"), {"x": 0, "y": 0, "width": 1, "height": 1}]]), undef()), {"imageSlice": "none"});
    // On macOS the unit space has its origin at the bottom unless the geometry is flipped.
    fn mac(y_axis: impl Js) -> V {
        one(
            "macOS/QuartzCore.CALayer.contentsRect",
            json!({"x": 0, "y": 0, "width": 1, "height": 0.25}),
            json!({"yAxis": y_axis}),
        )
    }
    same!(
        mac(undef())["style"][0]["value"]["clips"][0]["shape"]["xywh"]["y"],
        pct(75)
    );
    same!(
        mac("down")["style"][0]["value"]["clips"][0]["shape"]["xywh"]["y"],
        pct(0)
    );
    // A rectangle outside the image, or a cut the gravity does not stretch, stays unresolved.
    same!(
        size(&reasons(
            json!([[format!("{L}contentsRect"), {"x": 0.5, "y": 0, "width": 1, "height": 1}]])
        )),
        1
    );
    same!(
        size(&reasons(
            json!([[format!("{L}contentsCenter"), {"x": 0.25, "y": 0.25, "width": 0.5, "height": 0.5}], [format!("{L}contentsGravity"), "center"]])
        )),
        1
    );
}

#[test]
fn scroll_indicator_and_alignment_rectangle_insets_are_the_models() {
    // UIScrollView: scrollIndicatorInsets is "the distance the scroll indicators are inset from
    // the edge of the scroll view"; UIView: alignmentRectInsets are "the insets from the view's
    // frame that define its alignment rectangle". Left and right are physical sides.
    let edges = json!({"top": dp(4), "left": dp(2), "bottom": dp(6), "right": dp(2)});
    same!(drawn(json!([[format!("{U}UIScrollView.scrollIndicatorInsets"), edges]]), undef()), {"scrollbarInsetTop": "4dp", "scrollbarInsetBottom": "6dp", "scrollbarInsetStart": "2dp", "scrollbarInsetEnd": "2dp"});
    same!(
        drawn(
            json!([[format!("{U}UIView.alignmentRectInsets"), edges]]),
            undef()
        )["opticalInsetBottom"],
        "6dp"
    );
    same!(
        drawn(
            json!([[format!("{A}NSScrollView.scrollerInsets"), edges]]),
            undef()
        )["scrollbarInsetTop"],
        "4dp"
    );
    // Unequal physical sides need the text direction.
    let uneven = with(edges.clone(), json!({"right": dp(8)}));
    same!(
        drawn(
            json!([[format!("{U}UIView.alignmentRectInsets"), uneven, undef(), {"direction": "rtl"}]]),
            undef()
        )["opticalInsetStart"],
        "8dp"
    );
    assert!(
        size(&reasons(json!([[
            format!("{U}UIView.alignmentRectInsets"),
            uneven
        ]])))
            >= 1.
    );
}

#[test]
fn swiftui_line_heights_a_multiple_of_the_point_size_a_fixed_total_or() {
    let lh = "Foundation.AttributedString.LineHeight.";
    for on in list(&json!([V, "macOS/SwiftUICore.View."])) {
        let line = |value: V| json!([format!("{}lineHeight(_:)", say(&on)), value]);
        same!(drawn(json!([line(api(format!("{lh}multiple(factor:)"), json!({"factor": v(1.5, undef())})))]), undef()), {"lineHeight": 1.5});
        same!(drawn(json!([line(api(format!("{lh}exact(points:)"), json!({"points": v(22, undef())})))]), undef()), {"lineHeight": "22dp"});
        same!(drawn(json!([line(api(format!("{lh}variable"), undef()))]), undef()), {"lineHeight": "normal"});
        // The reference gives no amounts for these, so they stay unresolved.
        for open in list(&json!([
            api(format!("{lh}loose"), undef()),
            api(format!("{lh}tight"), undef()),
            api(
                format!("{lh}leading(increase:)"),
                json!({"increase": v(4, undef())})
            )
        ])) {
            same!(size(&reasons(json!([line(open.clone())]))), 1);
        }
    }
}

#[test]
fn nsparagraphstyle_lineheightmultiple_a_multiple_of_the_fonts() {
    // TextKit adds all of the extra height above the glyphs (measured, `text-line-multiple`).
    for on in list(&json!([
        format!("{U}NSMutableParagraphStyle."),
        format!("{U}NSParagraphStyle."),
        format!("{A}NSParagraphStyle.")
    ])) {
        same!(drawn(json!([[format!("{}lineHeightMultiple", say(&on)), 1.5]]), undef()), {"lineHeightMultiple": 1.5, "leadingDistribution": 1});
        // "The default value of this property is 0.0": the natural line height.
        same!(drawn(json!([[format!("{}lineHeightMultiple", say(&on)), 0]]), undef()), {"lineHeightMultiple": "none", "leadingDistribution": 1});
        // "(if positive)": another factor leaves it too.
        same!(drawn(json!([[format!("{}lineHeightMultiple", say(&on)), -1]]), undef()), {"lineHeightMultiple": "none", "leadingDistribution": 1});
    }
}

#[test]
fn a_line_that_is_too_long_wraps_runs_on_or_starts_at_the_left_edge() {
    // Measured with scripts/platforms/value-cases (`text-clipped-…`, `text-wrapped-…`).
    fn placed(
        type_: impl Js,
        mode: impl Js,
        lines: impl Js,
        platform: impl Js,
        limit: impl Js,
    ) -> V {
        let type_ = json!(type_);
        let lines = json!(lines);
        let platform = preset(platform, "iOS");
        let limit = preset(limit, "numberOfLines");
        let mut facts = vec![json!([
            format!("{}/{}.lineBreakMode", say(&platform), say(&type_)),
            mode
        ])];
        if known(&lines) {
            let input = format!("{}/{}.{}", word(&platform), word(&type_), word(&limit));
            facts.push(json!([input, lines]));
        }
        let made43 = drawn(&facts, undef());
        json!([
            made43["whiteSpace"],
            made43["overlongLineAlign"],
            made43["truncationPosition"]
        ])
    }
    let one_line = json!(["pre", "left"]);
    // One line is what a label has when nothing says otherwise. A list text has no limit.
    same!(
        placed("UIKit.UILabel", "byClipping", undef(), undef(), undef()),
        cat(&[one_line.clone(), json!(["end-filled"])])
    );
    same!(
        placed("UIKit.UILabel", "byWordWrapping", 1, undef(), undef()),
        cat(&[one_line.clone(), json!([undef()])])
    );
    for lines in list(&json!([0, 2])) {
        same!(
            placed("UIKit.UILabel", "byClipping", &lines, undef(), undef()),
            [undef(), "aligned", "end-filled"]
        );
    }
    same!(
        placed("UIKit.UILabel", "byWordWrapping", 2, undef(), undef()),
        [undef(), undef(), undef()]
    );
    let text = "UIKit.UIListContentConfiguration.TextProperties";
    same!(
        placed(text, "byClipping", undef(), undef(), undef()),
        [undef(), "aligned", "end-filled"]
    );
    same!(
        placed(
            "UIKit.NSTextContainer",
            "byClipping",
            2,
            "iOS",
            "maximumNumberOfLines"
        ),
        [undef(), "left", "end-filled"]
    );
    for row44 in list(&json!([
        ["iOS", "UIKit.NSParagraphStyle"],
        ["macOS", "AppKit.NSParagraphStyle"],
        ["macOS", "AppKit.NSCell"]
    ])) {
        same!(
            placed(&row44[1], "byClipping", undef(), &row44[0], undef()),
            cat(&[one_line.clone(), json!([undef()])])
        );
        same!(
            placed(&row44[1], "byTruncatingTail", undef(), &row44[0], undef()),
            ["pre", undef(), "end-filled"]
        );
        same!(
            placed(&row44[1], "byWordWrapping", undef(), &row44[0], undef()),
            [undef(), undef(), undef()]
        );
    }
}

#[test]
fn macos_alternating_row_backgrounds_preserve_an_explicit_reset_and() {
    let setter = "macOS/AppKit.NSTableView.usesAlternatingRowBackgroundColors";
    let modifier = "macOS/SwiftUI.View.alternatingRowBackgrounds(_:)";
    for row45 in list(&json!([
        [setter, true, false],
        [modifier, "enabled", "disabled"]
    ])) {
        same!(drawn(json!([[row45[0], row45[1]]]), undef()), {"rowStripeColor": "auto"});
        same!(drawn(json!([[row45[0], row45[2]]]), undef()), {"rowStripeColor": "none"});
        let invalid = convert_element(json!([fact(&row45[0], "not-a-stripe", undef(), undef())]));
        assert!(size(&invalid["unresolvedStyle"]) > 0.);
        assert!(
            !list(&invalid["style"])
                .iter()
                .any(|row46| row46["value"]["kind"] == "keyword")
        );
    }
    let reset = convert_element(json!([
        fact(setter, true, undef(), undef()),
        fact(setter, false, undef(), undef())
    ]));
    same!(reset["unresolvedStyle"], []);
    same!(
        each_of(&reset["style"], |row47| row47["value"]["value"].clone()),
        ["auto", "none"]
    );
}
