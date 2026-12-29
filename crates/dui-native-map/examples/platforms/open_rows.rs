//! Inputs that found their place in the model in the round of the open rows. Each group names
//! the document or source file its expected values come from.
use super::*;

fn from() -> V {
    json!({"syntax": "inline", "text": "test", "location": {"file": "test", "line": 1, "column": 1, "start": 0, "end": 4}})
}
fn fact(given: impl Js) -> V {
    let given = json!(given);
    let (platform, path) = word(&given[0])
        .split_once("/")
        .expect("a platform and a path");
    with(
        with(
            with(
                json!({"platform": platform, "path": path, "value": given[1]}),
                if truthy(&given[2]) {
                    json!({"unit": given[2]})
                } else {
                    json!({})
                },
            ),
            given[3].clone(),
        ),
        json!({"from": from()}),
    )
}
fn v(value: impl Js, unit: impl Js) -> V {
    let unit = json!(unit);
    if truthy(&unit) {
        json!({"value": value, "unit": unit})
    } else {
        json!({"value": value})
    }
}
fn dp(value: impl Js) -> V {
    v(&value, "dp")
}
fn api(name: impl Js, args: impl Js) -> V {
    let args = json!(args);
    with(
        json!({"api": name}),
        if truthy(&args) {
            json!({"args": args})
        } else {
            json!({})
        },
    )
}
fn convert(facts: impl Js) -> V {
    let facts = json!(facts);
    convert_element(each_of(&facts, |v| fact(v)))
}
fn short(value: impl Js) -> V {
    let value = json!(value);
    if value["kind"] == "length" {
        json!(format!("{}{}", say(&value["value"]), word(&value["unit"])))
    } else {
        or(&or(&value["operations"], &value["value"]).clone(), &value).clone()
    }
}
fn drawn(facts: impl Js) -> V {
    let facts = json!(facts);
    let made2 = convert(cat(std::slice::from_ref(&facts)));
    let parts = or(&made2["parts"], &json!([])).clone();
    let missing = flat(&cat(&[
        json!([made2["unresolvedStyle"]]),
        each_of(&parts, |part| part["unresolvedStyle"].clone()),
    ]));
    same!(each_of(&missing, |item| item["reason"].clone()), []);
    let all = flat(&cat(&[
        json!([made2["style"]]),
        each_of(&parts, |part| part["style"].clone()),
    ]));
    object(&each_of(&all, |row3| {
        json!([row3["property"], short(&row3["value"])])
    }))
}
fn open(facts: impl Js) {
    let facts = json!(facts);
    let made4 = convert(cat(std::slice::from_ref(&facts)));
    let parts = or(&made4["parts"], &json!([])).clone();
    assert!(
        size(&flat(&cat(&[
            json!([made4["unresolvedStyle"]]),
            each_of(&parts, |part| part["unresolvedStyle"].clone())
        ]))) > 0.
    );
}
#[test]
fn tab_stops_of_a_paragraph_style_a_list_or_edits_of_the_twelve() {
    let p = "iOS/UIKit.NSMutableParagraphStyle.";
    fn tab(alignment: impl Js, at: impl Js, options: impl Js) -> V {
        let alignment = json!(alignment);
        let options = json!(options);
        api(
            "UIKit.NSTextTab.init(textAlignment:location:options:)",
            with(
                json!({"textAlignment": v(api(format!("UIKit.NSTextAlignment.{}", say(&alignment)), undef()), undef()), "location": dp(&at)}),
                if truthy(&options) {
                    json!({"options": v(&options, undef())})
                } else {
                    json!({})
                },
            ),
        )
    }
    fn stops(facts: impl Js) -> V {
        let facts = json!(facts);
        drawn(cat(std::slice::from_ref(&facts)))["tabStops"].clone()
    }
    same!(stops(json!([[format!("{p}tabStops"), []]])), "none");
    let list = json!([
        format!("{p}tabStops"),
        [tab("center", 120, undef()), tab("natural", 40, undef())]
    ]);
    same!(stops(json!([list])), "start 40px, center 120px");
    same!(
        stops(json!([
            list,
            [format!("{p}removeTabStop(_:)"), tab("natural", 40, undef())]
        ])),
        "center 120px"
    );
    same!(
        stops(json!([
            list,
            [format!("{p}addTabStop(_:)"), tab("center", 80, undef())]
        ])),
        "start 40px, center 80px, center 120px"
    );
    // "The default value is an array of 12 left-aligned tabs at 28-point intervals."
    same!(
        size(&split(
            &stops(json!([[
                format!("{p}addTabStop(_:)"),
                tab("center", 40, undef())
            ]])),
            ", "
        )),
        13
    );
    // A right tab ends its text at the stop, and a column terminator aligns on it.
    let right = json!([format!("{p}tabStops"), [tab("right", 200, undef())]]);
    same!(
        stops(json!([cat(&[
            right.clone(),
            json!([undef(), {"direction": "ltr"}])
        ])])),
        "end 200px"
    );
    same!(
        stops(json!([cat(&[
            right.clone(),
            json!([undef(), {"direction": "rtl"}])
        ])])),
        "start 200px"
    );
    open(json!([right]));
    let terminated = tab("right", 90, json!({"columnTerminators": "."}));
    same!(
        stops(json!([[format!("{p}tabStops"), [terminated]]])),
        "decimal 90px"
    );
}

#[test]
fn swiftui_shader_effects_name_the_kind_of_the_apps_shader() {
    for on in list(&json!([
        "iOS/SwiftUICore.View.",
        "macOS/SwiftUICore.VisualEffect."
    ])) {
        let effect = |call: V, more: V| {
            drawn(json!([[
                format!("{}{}", word(on), word(&call)),
                or(&more, &NULL).clone()
            ]]))["shaderEffect"]
                .clone()
        };
        same!(effect(json!("colorEffect(_:isEnabled:)"), undef()), "color");
        same!(
            effect(
                json!("distortionEffect(_:maxSampleOffset:isEnabled:)"),
                undef()
            ),
            "distortion"
        );
        let off = json!({"isEnabled": v(false, undef())});
        same!(
            effect(
                json!("layerEffect(_:maxSampleOffset:isEnabled:)"),
                off.clone()
            ),
            "none"
        );
    }
}

#[test]
fn the_outline_and_the_viewport_of_a_vector_shape() {
    let line = json!({"kind": "line", "x": 10, "y": 0});
    fn segments(value: impl Js) -> V {
        let value = json!(value);
        value["clips"][0]["shape"]["path"]["segments"].clone()
    }
    let path = drawn(json!([["Android/R.attr.pathData", "M0 0h10z"]]))["pathData"].clone();
    same!(segments(&path), [{"kind": "move", "x": 0, "y": 0}, line, {"kind": "close"}]);
    let nodes = json!([{"op": "moveTo", "x": 0, "y": 0}, {"op": "lineTo", "x": 10, "y": 0}]);
    let vector = "Compose/androidx.compose.ui.graphics.vector.";
    same!(
        segments(&drawn(json!([[format!("{vector}VectorPath.pathData"), nodes]]))["pathData"])[1],
        line
    );
    // A circle of a shape layer: arcs become cubic curves.
    let circle = json!({"fillType": "nonzero", "segments": [{"op": "addOval", "rect": {"left": 0, "top": 0, "right": 10, "bottom": 10}}]});
    let layer = segments(&drawn(json!([["iOS/QuartzCore.CAShapeLayer.path", circle]]))["pathData"]);
    same!(
        each_of(&layer, |s| s["kind"].clone()),
        ["move", "cubic", "cubic", "cubic", "cubic", "close"]
    );
    // The y axis of a macOS layer runs up unless the fact says otherwise.
    open(json!([["macOS/QuartzCore.CAShapeLayer.path", circle]]));
    let box_ = drawn(json!([
        [format!("{vector}ImageVector.viewportWidth"), 24],
        [format!("{vector}ImageVector.viewportHeight"), 12]
    ]))["vectorViewBox"]
        .clone();
    same!(box_["clips"][0]["shape"]["xywh"]["height"]["value"], 12);
    open(json!([["Android/R.attr.viewportWidth", 24]]));
}

#[test]
fn safe_areas_the_regions_content_extends_into_and_insets_that_add_to() {
    fn area(input: impl Js, value: impl Js, more: impl Js) -> V {
        drawn(json!([[input, value, undef(), more]]))["safeAreaInsets"].clone()
    }
    let hosting = "iOS/SwiftUI.UIHostingController.safeAreaRegions";
    same!(area(hosting, json!(["all"]), undef()), "auto");
    same!(area(hosting, json!(["container"]), undef()), "keyboard");
    same!(
        area(
            "macOS/SwiftUI.NSHostingView.safeAreaRegions",
            json!([]),
            undef()
        ),
        "all"
    );
    let edges = "iOS/UIKit.UIViewController.edgesForExtendedLayout";
    same!(area(edges, "all", undef()), "container");
    same!(
        area(edges, json!(["top", "left"]), json!({"direction": "ltr"})),
        "container top start"
    );
    same!(area(edges, json!([]), undef()), "auto");
    same!(
        area(
            "iOS/UIKit.UIScrollView.contentInsetAdjustmentBehavior",
            "never",
            undef()
        ),
        "container"
    );
    same!(
        area(
            "macOS/AppKit.NSScrollView.automaticallyAdjustsContentInsets",
            true,
            undef()
        ),
        "auto"
    );
    same!(
        drawn(
            json!([["iOS/SwiftUICore.View.safeAreaPadding(_:_:)", {"edges": v("top", undef()), "length": dp(8)}]])
        )["paddingTop"],
        "8dp"
    );
    let more = json!({"top": dp(1), "left": dp(2), "bottom": dp(3), "right": dp(2)});
    same!(
        drawn(json!([[
            "macOS/AppKit.NSView.additionalSafeAreaInsets",
            more
        ]]))["paddingStart"],
        "2dp"
    );
}

#[test]
fn single_values_glass_unions_vertical_text_grain_and_image_scale() {
    let union = "iOS/SwiftUICore.View.glassEffectUnion(id:namespace:)";
    same!(
        drawn(json!([[union, {"id": v(1, undef()), "namespace": v("bar", undef())}]]))["materialUnion"],
        r#""bar 1""#
    );
    same!(drawn(json!([[union, {"id": v(NULL, undef())}]])), {});
    fn container(spacing: impl Js) -> V {
        let spacing = json!(spacing);
        drawn(json!([["iOS/SwiftUICore.GlassEffectContainer.init(spacing:content:)", {"spacing": spacing}]]))["materialUnionDistance"].clone()
    }
    same!(
        json!([container(dp(20)), container(v(NULL, undef()))]),
        ["20dp", "8dp"]
    );
    let orientation = "macOS/AppKit.NSTextLayoutOrientationProvider.layoutOrientation";
    same!(
        drawn(json!([[orientation, "vertical"]]))["writingMode"],
        "vertical-rl"
    );
    let backdrop = "Compose/androidx.compose.ui.draw.BackdropBlurScope.grainIntensity";
    same!(drawn(json!([[backdrop, 0.2]]))["grainTexture"], 0.2);
    same!(
        drawn(json!([["iOS/SwiftUICore.ImageRenderer.scale", 2]]))["imageResolution"],
        2
    );
}

#[test]
fn offsets_of_popups() {
    let popup = drawn(json!([["Android/R.attr.dropDownVerticalOffset", 4, "dp"]]));
    same!(
        json!([
            popup["marginTop"],
            popup["marginBottom"],
            popup["marginStart"]
        ]),
        ["4dp", "-4dp", "0dp"]
    );
    same!(
        drawn(json!([["Android/R.attr.keyPreviewOffset", -12, "dp"]]))["marginBottom"],
        "12dp"
    );
    same!(
        drawn(json!([[
            "macOS/AppKit.NSPopUpButton.preferredEdge",
            "maxX"
        ]]))["anchorPlacement"],
        "right"
    );
}

#[test]
fn a_page_places_its_floating_button_by_name_compose_fabposition() {
    let f = "Compose/androidx.compose.material3.ScaffoldKt.Scaffold";
    fn named(name: impl Js) -> V {
        let name = json!(name);
        json!({"floatingActionButtonPosition": v(api(format!("androidx.compose.material3.FabPosition.Companion.{}", say(&name)), undef()), undef())})
    }
    let ltr = json!({"direction": "ltr"});
    let start = drawn(json!([[f, named("Start"), undef(), ltr]]));
    same!(json!([start["left"], start["right"]]), ["16px", "auto"]);
    same!(
        drawn(json!([[f, named("EndOverlay"), undef(), ltr]]))["bottom"],
        "16px"
    );
}
