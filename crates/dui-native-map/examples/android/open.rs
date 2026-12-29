//! Android and Compose inputs that found their place in the model in the round of the open rows.
//! Each group names the document or source file its expected values come from.
use super::*;

const A: &str = "Android/R.attr.";
const C: &str = "Compose/androidx.compose.";
const ANNOTATION: &str = "Compose/androidx.compose.ui.text.BackgroundAnnotation.";

/// A fact of `platform/path`.
fn fact(input: impl AsRef<str>, value: impl Into<V>) -> V {
    let (platform, path) = input.as_ref().split_once('/').expect("a platform");
    let location = json!({"file": "test", "line": 1, "column": 1, "start": 0, "end": 4});
    let from = json!({"syntax": "inline", "text": "test", "location": location});
    json!({"platform": platform, "path": path, "value": value.into(), "from": from})
}

fn android(name: &str, value: impl Into<V>) -> V {
    fact(format!("{A}{name}"), value)
}

fn on_compose(name: &str, value: impl Into<V>) -> V {
    fact(format!("{C}{name}"), value)
}

fn toward(fact: V, direction: Option<&str>) -> V {
    let direction = direction.map_or_else(undef, |v| json!(v));
    with(fact, json!({"direction": direction}))
}

fn em(value: f64) -> V {
    json!({"value": value, "unit": "em"})
}

fn at(x: i32, y: i32) -> V {
    v(json!({"x": dp(x), "y": dp(y)}))
}

fn api(name: &str, args: V) -> V {
    json!({"api": format!("androidx.compose.{name}"), "args": args})
}

fn convert(facts: &[V]) -> V {
    let options = json!({
        "unordered": facts[0]["platform"] == "Android", "values": {"$reply": [0]}
    });
    batch(vec![
        json!([
            "adapters/native-map/inputs.mts#sdkTheme",
            ["Compose", "light"]
        ]),
        json!(["convertElement", [facts, undef(), options]]),
    ])
    .remove(1)
}

/// The element and its parts.
fn elements(made: &V) -> impl Iterator<Item = &V> {
    assert!(made["style"].is_array(), "no element");
    std::iter::once(made).chain(list(&made["parts"]))
}

fn unresolved(made: &V) -> Vec<&V> {
    elements(made)
        .flat_map(|e| list(&e["unresolvedStyle"]))
        .collect()
}

/// The last value of each property, with its unit as text.
#[track_caller]
fn drawn(facts: &[V]) -> V {
    let made = convert(facts);
    assert!(unresolved(&made).is_empty(), "{:?}", unresolved(&made));
    let mut all = json!({});
    for element in elements(&made) {
        let own = styles(element, |value| {
            if value["kind"] == "length" {
                return format!("{}{}", value["value"], word(&value["unit"])).into();
            }
            or(&value["operations"], or(&value["value"], value)).clone()
        });
        all = with(all, own);
    }
    all
}

#[track_caller]
fn open(facts: &[V]) {
    assert!(!unresolved(&convert(facts)).is_empty());
}

/// The text of a declaration that holds a JSON string.
fn quoted(value: &V) -> String {
    serde_json::from_str(word(value)).expect("a quoted value")
}

#[test]
fn android_text_sizes_line_spacing_and_ink_follow_r_attr_and_text_view() {
    let sizes = |sizes: V| android("autoSizePresetSizes", sizes);
    let made = drawn(&[sizes(json!([sp(24), sp(12), sp(12)]))]);
    assert_eq!(quoted(&made["textFitSizes"]), "12 24");
    open(&[sizes(json!([sp(0)]))]);
    same!(
        drawn(&[android("lineSpacingMultiplier", 1.5)]),
        {"lineHeightMultiple": 1.5, "lineHeightMode": "between"}
    );
    // "Whether to shift the drawing offset … when useBoundsForWidth is true".
    let shift = android("shiftDrawingOffsetForStartOverhang", true);
    let bounds = android("useBoundsForWidth", true);
    same!(
        drawn(&[bounds.clone(), shift.clone()]),
        {"textWidthMeasure": "ink-shifted"}
    );
    same!(drawn(&[bounds]), {"textWidthMeasure": "ink"});
    same!(drawn(&[shift]), {});
}

#[test]
fn android_scroll_indicators_and_optical_insets_need_the_text_direction_for_one_side() {
    let edges = |value: V, direction: Option<&str>| {
        drawn(&[toward(android("scrollIndicators", value), direction)])["scrollEdgeLine"].take()
    };
    assert_eq!(edges(json!(["bottom", "top"]), None), "top bottom");
    assert_eq!(edges(json!(["left"]), Some("rtl")), "end");
    assert_eq!(edges(json!(["left", "right"]), None), "start end");
    open(&[android("scrollIndicators", json!(["left"]))]);
    let inset = |name: &str| with(android(name, 3), json!({"unit": "dp"}));
    let left = inset("opticalInsetLeft");
    open(std::slice::from_ref(&left));
    same!(
        drawn(&[left, inset("opticalInsetRight")]),
        {"opticalInsetStart": "3dp", "opticalInsetEnd": "3dp"}
    );
}

#[test]
fn the_themes_shadow_alphas_weaken_the_two_parts_of_an_elevation_shadow() {
    // The platform draws the ambient part with 0.039 and the spot part with 0.19 of black.
    same!(
        drawn(&[android("ambientShadowAlpha", 0.0195)]),
        {"elevationAmbientColor": "#00000080"}
    );
    same!(
        drawn(&[android("spotShadowAlpha", 0.19)]),
        {"elevationSpotColor": "#000000ff"}
    );
    open(&[android("spotShadowAlpha", 0.5)]);
    let red = android("outlineSpotShadowColor", json!([255, 0, 0, 255]));
    open(&[android("spotShadowAlpha", 0.1), red]);
}

#[test]
fn a_compose_corner_is_a_share_of_the_smaller_side_shrunk_with_the_corner_next_to_it() {
    let shape = |value: V| {
        let fact = on_compose("foundation.style.AppearanceScope.shape", value);
        [toward(fact, Some("ltr"))]
    };
    let rounded = |corners: V| shape(json!({"shape": "RoundedCornerShape", "corners": corners}));
    let corner = |start: V, end: V| json!({"topStart": start, "bottomStart": start, "topEnd": end, "bottomEnd": end});
    let share = |value: i32| json!({"value": value, "unit": "percent"});
    let mixed = drawn(&rounded(corner(share(100), dp(8))));
    assert_eq!(mixed["borderTopLeftRadius"], "50percent");
    assert_eq!(mixed["borderTopRightRadius"], "8dp");
    assert_eq!(mixed["cornerRadiusBasis"], "short-side");
    let lengths = drawn(&rounded(corner(dp(4), dp(8))));
    assert!(lengths["cornerRadiusBasis"].is_null());
    let uneven = json!({"topStart": share(80), "bottomStart": dp(8)});
    open(&rounded(with(corner(share(20), dp(8)), uneven)));
    let segment = |index: i32, more: V| {
        let args = with(json!({"index": v(index), "count": v(3)}), more);
        shape(api("material3.SegmentedButtonDefaults.itemShape", args))
    };
    let first = drawn(&segment(0, json!({})));
    assert_eq!(first["borderTopRightRadius"], "0dp");
    assert_eq!(first["borderTopLeftRadius"], "50percent");
    let second = drawn(&segment(1, json!({})));
    assert_eq!(second["borderTopLeftRadius"], "0dp");
    open(&segment(0, json!({"baseShape": v("RectangleShape")})));
}

#[test]
fn a_progressive_blur_is_a_ramp_of_standard_deviations() {
    let spec = |name: &str, args: V| {
        api(
            &format!("ui.graphics.blur.BlurRadiusSpec.Companion.{name}"),
            args,
        )
    };
    let blurred = |name: &str, args: V| {
        drawn(&[on_compose(
            "ui.draw.BlurScope.blurRadiusSpec",
            spec(name, args),
        )])
    };
    let ramp = |name: &str, args: V| {
        let style = blurred(name, args);
        assert!(style["filter"].is_null());
        quoted(&style["blurRamp"])
    };
    let ends = json!({"startRadius": dp(0), "endRadius": dp(12)});
    assert_eq!(
        ramp("verticalGradient", ends.clone()),
        "linear 0 0 0 1, 0 0, 1 6"
    );
    assert_eq!(
        ramp("radialGradient", ends.clone()),
        "radial 0.5 0.5 auto, 0 0, 1 6"
    );
    let line = json!({"start": at(0, 10), "end": at(40, 10)});
    assert_eq!(
        ramp("linearGradient", with(line, ends.clone())),
        "linear 0px 10px 40px 10px, 0 0, 1 6"
    );
    // "Accepts stops in any order and sorts them stably".
    let stops = json!([{"fraction": 1, "radius": dp(0)}, {"fraction": 0.5, "radius": dp(8)}]);
    assert_eq!(
        ramp("horizontalGradient", json!({"stops": v(stops)})),
        "linear 0 0 1 0, 0.5 4, 1 0"
    );
    let radius = json!({"blurRadiusSpec": v(spec("verticalGradient", ends))});
    let behind = drawn(&[on_compose("ui.draw.BackdropBlurKt.backdropBlur", radius)]);
    assert_eq!(
        quoted(&behind["blurRamp"]),
        "backdrop linear 0 0 0 1, 0 0, 1 6"
    );
    assert!(behind["backdropBlur"].is_null());
    assert!(known(
        &blurred("uniform", json!({"radius": dp(8)}))["filter"]
    ));
}

#[test]
fn compose_lights_materials_and_reliefs_follow_their_constructors() {
    let lighting = |name: &str| format!("ui.lighting.{name}");
    let ink = v(json!([255, 0, 0, 255]));
    let scope = |name: &str, value: V| {
        drawn(&[on_compose(
            &lighting(&format!("IlluminationScope.{name}")),
            value,
        )])
    };
    let light = |name: &str, args: V| {
        let name = lighting(&format!("{name}.Companion.fromAngles"));
        quoted(&scope("lights", json!([api(&name, args)]))["surfaceLighting"])
    };
    // `fromAngles`: the direction is (cos e · cos p, cos e · sin p, sin e).
    let flat = json!({
        "color": ink, "planeAngleDegrees": v(90), "elevationDegrees": v(0), "intensity": v(1)
    });
    assert_eq!(
        light("DirectionalLight", flat),
        "distant 0 1 0 color #ff0000ff intensity 1"
    );
    let place = api(
        &lighting("LightPosition.Local"),
        json!({"offset": at(10, 20)}),
    );
    let spot = json!({
        "color": ink, "position": v(place), "elevation": dp(40), "falloffRadius": dp(200),
        "coneAngleDegrees": v(30), "intensity": v(1), "planeAngleDegrees": v(90),
        "elevationDegrees": v(45)
    });
    // At 45 degrees the target lies as far aside as the light is high, opposite the angle.
    let made = light("SpotLight", spot);
    let end = "at local 10 20 40 falloff 200 to 0 -40 cone 30 penumbra 0";
    assert!(made.ends_with(end), "{made}");
    let diffuse = api(
        &lighting("SurfaceMaterial.Companion.diffuse"),
        json!({"color": ink}),
    );
    let shiny = json!({"receiver": v(diffuse), "color": ink, "shininess": v(20)});
    let shiny = api(&lighting("SurfaceMaterial.specular"), shiny);
    assert_eq!(
        quoted(&scope("surfaceMaterial", shiny)["surfaceReflection"]),
        "diffuse #ff0000ff, specular #ff0000ff 20"
    );
    let relief = json!({"shape": v("CircleShape"), "thickness": dp(4), "bevelWidth": dp(6)});
    let relief = api(&lighting("SurfaceGeometrySpec.Companion.convex"), relief);
    let surface = scope("surfaceGeometrySpec", relief);
    assert_eq!(quoted(&surface["surfaceRelief"]), "convex 4 6");
    assert_eq!(surface["borderTopLeftRadius"], "9999dp");
}

#[test]
fn compose_bullets_and_text_motion() {
    let builder = |name: &str, value: V| {
        [on_compose(
            &format!("ui.text.AnnotatedString.Builder.{name}"),
            value,
        )]
    };
    // `Bullet.Default`: a circle of 0.25em, 0.25em before the text, in an indentation of 1em.
    same!(
        drawn(&builder("withBulletList", json!({}))),
        {
            "display": "list-item", "listStyleType": "disc", "listMarkerSize": "0.25em",
            "listMarkerGap": "0.25em", "paddingStart": "1em"
        }
    );
    let bullet = |more: V| {
        let given = json!({
            "bullet.shape": v("RectangleShape"), "bullet.width": em(0.5),
            "bullet.height": em(0.5), "bullet.padding": em(0.3)
        });
        builder("pushBullet", with(given, more))
    };
    assert_eq!(drawn(&bullet(json!({})))["listStyleType"], "square");
    open(&bullet(json!({"bullet.height": em(0.25)})));
    open(&bullet(json!({"bullet.brush": v(json!([255, 0, 0, 255]))})));
    // `TextMotion.android.kt`: Static puts glyphs on whole pixels, Animated between them. The
    // hinting that Static turns on rounds the advances and changes no picture (measured).
    for (motion, placement, rounding) in [
        ("Static", "pixel", "device-pixel"),
        ("Animated", "subpixel", "none"),
    ] {
        same!(
            drawn(&[on_compose("ui.text.TextStyle.textMotion", motion)]),
            {"glyphPlacement": placement, "glyphAdvanceRounding": rounding}
        );
    }
}

fn annotation(name: &str, value: impl Into<V>) -> V {
    fact(format!("{ANNOTATION}{name}"), value)
}

fn spread(value: V, direction: Option<&str>) -> V {
    toward(annotation("spread", value), direction)
}

fn sides() -> V {
    json!({"left": dp(2), "top": dp(-1), "right": dp(4), "bottom": dp(0)})
}

/// Two facts in both orders.
fn orders(one: &V, other: &V) -> [[V; 2]; 2] {
    [[one.clone(), other.clone()], [other.clone(), one.clone()]]
}

#[test]
fn compose_spread_alone_sets_line_height_for_the_background_independently_of_ink() {
    // Compose's fillRangeBoundingBoxes uses the line top and bottom. SpreadValues adds physical
    // edges to that box. An equal pair needs no direction.
    let ink = annotation("color", json!([20, 40, 80, 128]));
    same!(drawn(std::slice::from_ref(&ink)), {"background": "#14285080"});
    for (direction, right, start, end) in [
        (None, 2, "2dp", "2dp"),
        (Some("ltr"), 4, "2dp", "4dp"),
        (Some("rtl"), 4, "4dp", "2dp"),
    ] {
        let input = spread(with(sides(), json!({"right": dp(right)})), direction);
        let expected = json!({
            "textBackgroundHeight": "line", "textBackgroundSpreadTop": "-1dp",
            "textBackgroundSpreadBottom": "0dp", "textBackgroundSpreadStart": start,
            "textBackgroundSpreadEnd": end
        });
        same!(drawn(std::slice::from_ref(&input)), expected);
        let both = with(expected, json!({"background": "#14285080"}));
        for pair in orders(&input, &ink) {
            same!(drawn(&pair), both);
        }
    }
}

#[test]
fn compose_spread_and_merge_lines_share_a_single_background_height_in_either_order() {
    let input = spread(sides(), Some("ltr"));
    for (merged, word) in [(false, "separate"), (true, "merged")] {
        let join = annotation("mergeLines", merged);
        let expected = json!({"textBackgroundJoin": word, "textBackgroundHeight": "line"});
        same!(drawn(std::slice::from_ref(&join)), expected);
        let both = with(drawn(std::slice::from_ref(&input)), expected);
        for pair in orders(&join, &input) {
            let made = convert(&pair);
            same!(made["unresolvedStyle"], []);
            let style = list(&made["style"]).iter();
            let heights = style.filter(|d| d["property"] == "textBackgroundHeight");
            assert_eq!(heights.count(), 1);
            same!(drawn(&pair), both);
        }
    }
}

#[test]
fn only_supplied_spread_edges_contribute_and_failed_calls_write_no_constants() {
    same!(drawn(&[spread(json!({}), None)]), {});
    for (edge, suffix) in [
        ("top", "Top"),
        ("bottom", "Bottom"),
        ("left", "End"),
        ("right", "Start"),
    ] {
        let property = format!("textBackgroundSpread{suffix}");
        same!(
            drawn(&[spread(json!({edge: dp(3)}), Some("rtl"))]),
            {"textBackgroundHeight": "line", property: "3dp"}
        );
    }
    let less = |more: V| with(sides(), more);
    for bad in [
        spread(V::Null, None),
        spread(undef(), None),
        spread(sides(), None),
        spread(sides(), Some("unknown")),
        spread(json!({"left": dp(3)}), None),
        spread(less(json!({"top": em(2.0)})), Some("ltr")),
        spread(less(json!({"right": dp(V::Null)})), Some("rtl")),
        spread(less(json!({"extra": dp(1)})), Some("ltr")),
    ] {
        let made = convert(std::slice::from_ref(&bad));
        same!(made["style"], []);
        assert_eq!(list(&made["unresolvedStyle"]).len(), 1, "{bad}");
    }
    let join = annotation("mergeLines", false);
    let alone = convert(std::slice::from_ref(&join));
    for pair in orders(&join, &spread(json!({"top": em(3.0)}), None)) {
        let made = convert(&pair);
        same!(made["style"], alone["style"]);
        assert_eq!(list(&made["unresolvedStyle"]).len(), 1);
    }
}

#[test]
fn compose_color_matrices_offsets_and_image_fits() {
    let layer = |name: &str, value: V| {
        drawn(&[on_compose(
            &format!("ui.graphics.GraphicsLayerScope.{name}"),
            value,
        )])
    };
    let matrix = json!([1, 0, 0, 0, 51, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0]);
    let filter = api(
        "ui.graphics.ColorFilter.Companion.colorMatrix",
        json!({"colorMatrix": v(matrix)}),
    );
    let filter = layer("colorFilter", filter)["filter"].take();
    assert_eq!(filter[0]["kind"], "colorMatrix");
    same!(filter[0]["values"][4], 0.2);
    let offset = json!({"offsetX": v(4), "offsetY": v(8)});
    let offset = api("ui.graphics.RenderEffectKt.OffsetEffect", offset);
    same!(
        layer("renderEffect", offset)["transform"],
        [{"translate": {"x": {"value": 4, "unit": "px"}, "y": {"value": 8, "unit": "px"}}}]
    );
    let scale = json!({"contentScale": v("FillWidth")});
    let image = drawn(&[on_compose("foundation.ImageKt.Image", scale)]);
    assert_eq!(image["replacedContentFit"], "fit-width");
}

#[test]
fn the_parts_of_a_transition_that_wait_for_a_gesture_are_those_of_a_layer() {
    let part =
        |name: &str, value: V| on_compose(&format!("animation.TransformScope.{name}"), value);
    let origin = json!({"pivotFractionX": v(0.5), "pivotFractionY": v(1)});
    let made = drawn(&[
        part("alpha", json!(0.5)),
        part("scale", json!(0.8)),
        part("offset", json!({"x": 0, "y": -40})),
        part("transformOrigin", origin),
    ]);
    same!(made["opacity"], 0.5);
    same!(
        made["transform"],
        [
            {"scale": {"x": 0.8, "y": 0.8}},
            {"translate": {"x": {"value": 0, "unit": "px"}, "y": {"value": -40, "unit": "px"}}}
        ]
    );
    same!(
        [&made["transformOriginX"], &made["transformOriginY"]],
        ["50percent", "100percent"]
    );
    open(&[part("offset", json!({"x": 0.5, "y": 1}))]);
}
