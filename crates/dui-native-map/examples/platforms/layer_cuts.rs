//! A Compose layer that paints into a picture of its own cuts its content at its box. The host
//! measured where a red child that is wider than the layer begins and ends (`layerCuts`).
use super::*;

fn measured() -> &'static V {
    &read("fixtures/native-motion/samples.json")["compose"]["layerCuts"]
}
fn faded() -> &'static V {
    &read("fixtures/native-motion/samples.json")["compose"]["fadeCuts"]
}
fn shared() -> &'static V {
    &read("fixtures/native-motion/samples.json")["compose"]["sharedCuts"]
}
fn from() -> V {
    json!({"syntax": "modifier", "text": "sample", "location": {"file": "a.kt", "line": 1, "column": 1, "start": 0, "end": 6}})
}
const LAYER: &str = "androidx.compose.ui.graphics.GraphicsLayer";
fn v(value: impl Js, unit: impl Js) -> V {
    let unit = json!(unit);
    (if truthy(&unit) {
        json!({"value": value, "unit": unit})
    } else {
        json!({"value": value})
    })
}
fn convert(calls: impl Js) -> V {
    let calls = json!(calls);
    convert_element(each_of(
        &calls,
        |row2| json!({"platform": "Compose", "path": row2[0], "value": row2[1], "unit": sent(&row2[2]), "from": from(), "direction": "ltr"}),
    ))
}
fn alpha(value: impl Js) -> V {
    json!(["androidx.compose.ui.draw.AlphaKt.alpha", value])
}
fn scale() -> V {
    json!(["androidx.compose.ui.draw.ScaleKt.scale", {"scale": v(1.5, undef())}])
}
fn layer(values: impl Js) -> V {
    json!([format!("{LAYER}ModifierKt.graphicsLayer"), values])
}
fn radius() -> V {
    v(3, "dp")
}
fn round_clip() -> V {
    json!(["androidx.compose.ui.draw.ClipKt.clip", {"shape": v(json!({"shape": "RoundedCornerShape", "corners": {"topStart": radius(), "topEnd": radius(), "bottomEnd": radius(), "bottomStart": radius()}}), undef())}])
}
fn small() -> V {
    json!(["androidx.compose.ui.draw.ScaleKt.scale", {"scale": v(0.75, undef())}])
}
fn strategy(name: impl Js, more: impl Js) -> V {
    let more = json!(more);
    layer(with(
        more.clone(),
        json!({"compositingStrategy": v(&name, undef())}),
    ))
}
fn block(name: impl Js, value: impl Js, unit: impl Js) -> V {
    let name = json!(name);
    json!([format!("{LAYER}Scope.{}", say(&name)), value, unit])
}
fn corner() -> V {
    block(
        "transformOrigin",
        json!({"pivotFractionX": v(0, undef()), "pivotFractionY": v(0, undef())}),
        undef(),
    )
}
fn darker() -> V {
    json!({"filter": "lighting", "multiply": [128, 128, 128, 255], "add": [0, 0, 0, 255]})
}
fn cases() -> V {
    json!({"alpha 1": [alpha(1)], "alpha 0.999": [alpha(0.999)], "alpha 0.5": [alpha(0.5)], "layer alpha 1": [layer(json!({"alpha": v(1, undef())}))], "layer alpha 0.5": [layer(json!({"alpha": v(0.5, undef())}))], "layer Auto alpha 0.5": [strategy("Auto", json!({"alpha": v(0.5, undef())}))], "Offscreen": [strategy("Offscreen", undef())], "Offscreen alpha 0.5": [strategy("Offscreen", json!({"alpha": v(0.5, undef())}))], "ModulateAlpha": [strategy("ModulateAlpha", undef())], "ModulateAlpha alpha 0.5": [strategy("ModulateAlpha", json!({"alpha": v(0.5, undef())}))], "blendMode": [layer(json!({"blendMode": v("Multiply", undef())}))], "scale alpha 0.5": [layer(json!({"alpha": v(0.5, undef()), "scaleX": v(1.5, undef()), "scaleY": v(1.5, undef())}))], "scale outside alpha": [scale(), alpha(0.5)], "alpha outside scale": [alpha(0.5), scale()], "alpha outside move": [alpha(0.5), layer(json!({"translationX": v(30, "px")}))], "clip outside small scale": [round_clip(), small()]})
}
fn blocks() -> V {
    json!({"layer alpha 1": [block("alpha", 1, undef())], "layer alpha 0.5": [block("alpha", 0.5, undef())], "Offscreen": [block("compositingStrategy", "Offscreen", undef())], "ModulateAlpha alpha 0.5": [block("alpha", 0.5, undef()), block("compositingStrategy", "ModulateAlpha", undef())], "blendMode": [block("blendMode", "Multiply", undef())], "scale alpha 0.5": [block("scaleX", 1.5, undef()), block("alpha", 0.5, undef()), block("scaleY", 1.5, undef())], "alpha outside scale and move right": [alpha(0.5), block("scaleX", 2, undef()), block("translationX", 50, "px"), corner()], "alpha outside scale and move left": [alpha(0.5), block("scaleX", 2, undef()), block("translationX", -90, "px"), corner()]})
}
const SIZE: f64 = 40.;
fn in_pixels(length: &V) -> f64 {
    let one = |length: &V| {
        let value = num(&length["value"]);
        if length["unit"] == "percent" {
            value / 100. * SIZE
        } else {
            value
        }
    };
    if known(&length["sum"]) {
        list(&length["sum"]).iter().map(one).sum()
    } else {
        one(length)
    }
}
/// The part of the row from 20 to 100 that these declarations leave of the child of a box from
/// 40 to 80, as its first and its last pixel.
fn painted(element: &V) -> [f64; 2] {
    same!(element["unresolvedStyle"], []);
    let value =
        |name: &str| find(&element["style"], |row| row["property"] == name)["value"].clone();
    let (mut start, mut end) = (-20_f64, 60_f64);
    for clip in list(&value("clipShape")["clips"]) {
        let inset = &clip["shape"]["inset"];
        start = start.max(in_pixels(&inset["left"]));
        end = end.min(SIZE - in_pixels(&inset["right"]));
    }
    let origin = in_pixels(or(
        &value("transformOriginX"),
        &json!({"value": 50, "unit": "percent"}),
    ));
    let operations = value("transform")["operations"].clone();
    let seen = |point: f64| {
        let steps = list(&operations).iter();
        let seen = steps.fold(point - origin, |x, step| {
            let scale = step["scale"]["x"].as_f64().unwrap_or(1.);
            let moved = &step["translate"]["x"];
            x * scale + if known(moved) { in_pixels(moved) } else { 0. }
        });
        seen + origin + 40.
    };
    [seen(start).round(), seen(end).round() - 1.]
}

fn written(result: impl Js) -> V {
    let result = json!(result);
    each_of(&result["style"], |row9| row9["property"].clone())
}
#[test]
fn the_cut_of_name_in_form_is_that_of_compose() {
    for (form, cases) in [("a modifier", cases()), ("a block", blocks())] {
        for (name, calls) in cases.as_object().expect("cases") {
            let row = &measured()[name]["row"];
            let note = format!("the cut of {name} in {form}");
            check(&json!(painted(&convert(calls))), row, &note);
        }
    }
}

#[test]
fn the_shadow_of_the_layer_itself_and_the_spread_of_a_blur_are_not() {
    assert!(
        (num(&measured()["layer shadow alpha 0.5"]["row"][0]) < 40.
            && num(&measured()["renderEffect"]["row"][0]) < 40.)
    );
    let shadow = convert(json!([layer(
        json!({"alpha": v(0.5, undef()), "shadowElevation": v(12, "px")})
    )]));
    same!(
        keep(&written(&shadow), |name| word(name).starts_with("overflow")
            || word(name).starts_with("clip")),
        ["overflowX", "overflowY"]
    );
    same!(
        written(convert(json!([layer(
            json!({"alpha": v(0.5, undef()), "renderEffect": v(4, "dp")})
        )]))),
        ["opacity", "filter", "overflowX", "overflowY"]
    );
    // A round layer has round corners in the model, but its picture is a rectangle.
    let round = convert(json!([layer(
        json!({"alpha": v(0.5, undef()), "shadowElevation": v(12, "px"), "shape": v("CircleShape", undef())})
    )]));
    same!(round["unresolvedStyle"], []);
    same!(
        find(&round["style"], |row10| row10["property"]
            == "overflowClipRadius")["value"]["value"],
        0
    );
}

#[test]
fn a_color_filter_of_a_layer_cuts_too() {
    same!(measured()["colorFilter"]["row"], [40, 79]);
    assert!(holds(
        &written(convert(json!([layer(
            json!({"colorFilter": v(darker(), undef())})
        )]))),
        "clipShape"
    ));
}

#[test]
fn a_layer_that_cuts_to_its_shape_needs_no_second_cut() {
    let made11 = convert(json!([layer(
        json!({"alpha": v(0.5, undef()), "clip": v(true, undef()), "shape": v("CircleShape", undef())})
    )]));
    same!(
        size(&find(&made11["style"], |row12| row12["property"] == "clipShape")["value"]["clips"]),
        1
    );
}

#[test]
fn a_round_clip_outside_a_scale_is_as_round_as_before() {
    let made14 = find(&convert(json!([round_clip(), small()]))["style"], |row13| {
        row13["property"] == "clipShape"
    })["value"]["clips"][0]["shape"]["inset"]
        .clone();
    same!(made14["round"]["topLeft"], {"x": v(4, "dp"), "y": v(4, "dp")});
}

#[test]
fn a_blur_outside_a_scale_keeps_its_radius_and_its_cut_needs_a_node() {
    let blur = json!(["androidx.compose.ui.graphics.GraphicsLayerModifierKt.graphicsLayer", {"renderEffect": v(6, "dp")}]);
    fn of(given15: impl Js) -> V {
        let given15 = json!(given15);

        find(&given15["style"], |row16| row16["property"] == "filter")["value"]["operations"][0]["radius"]["value"].clone()
    }
    let made17 = convert(json!([blur, small()]));
    let inside = without(&made17, &["unresolvedStyle"]);
    assert!(((num(&of(&inside)) * 0.75) - num(&of(convert(json!([blur]))))).abs() < 1e-5);
    same!(
        each_of(&made17["unresolvedStyle"], |row18| json!(
            word(&row18["reason"]).contains("moves inside this effect")
        )),
        [true, true]
    );
}

#[test]
fn a_cut_around_a_turned_element_needs_a_node_of_its_own() {
    let made19 = convert(
        json!([alpha(0.5), ["androidx.compose.ui.draw.RotateKt.rotate", {"degrees": v(30, undef())}]]),
    );
    same!(
        each_of(&made19["style"], |row20| row20["property"].clone()),
        ["opacity", "transform"]
    );
    says(
        &made19["unresolvedStyle"][0]["reason"],
        &["moves inside this effect"],
    );
}

fn spec() -> V {
    json!({"type": "tween", "arguments": {"durationMillis": 1000, "easing": "LinearEasing"}})
}
fn appears(type_: impl Js) -> V {
    json!({"motion": "transition", "transition": {"type": type_, "arguments": {"animationSpec": spec()}}})
}
fn fades() -> V {
    json!({"fadeIn": appears("fadeIn"), "scaleIn": {"motion": "transition", "transition": {"type": "scaleIn", "arguments": {"animationSpec": spec(), "initialScale": 0.5}}}, "Crossfade": {"motion": "widget", "type": "Crossfade", "arguments": {"animationSpec": spec()}}, "alpha": {"motion": "change", "inputs": ["alpha"], "spec": spec()}})
}
fn cut_of(fact: impl Js) -> V {
    let fact = json!(fact);
    let made21 = native_motion(
        json!([with(
            json!({"platform": "Compose", "from": from()}),
            fact.clone()
        )]),
        json!({"target": "card"}),
    );
    same!(made21["unresolved"], []);
    each_of(&made21["animations"], |row22| {
        each_of(
            &find(&row22["tracks"], |row23| row23["property"] == "clipShape")["keyframes"],
            |row24| json!([row24["offset"], known(&row24["value"])]),
        )
    })
}
#[test]
fn the_cut_while_name_runs_is_that_of_compose() {
    for row25 in list(&pairs(&fades())) {
        // Without a cut the scaled child of 80 reaches from 30 to 89 half way.
        let is_cut = row25[0] != "scaleIn";
        same!(faded()[word(&row25[0])], {"half": (if is_cut { json!([40, 79]) } else { json!([30, 89]) }), "after": [20, 99]});
        same!(
            cut_of(&row25[1])[0],
            (if is_cut {
                json!([[0, true], [1, true], [1, false]])
            } else {
                undef()
            })
        );
    }
}

#[test]
fn a_scaled_shared_element_that_fades_is_cut_at_the_changing_box() {
    // At 75% its content of 80 by 40 is only 30 high, in a box of 60 by 40.
    same!(shared()["scaled fadeIn"]["half"], {"row": [110, 169], "column": [100, 139]});
    fn bounds(given: impl Js) -> V {
        native_motion(json!([{"platform": "Compose", "from": from(), "motion": "shared", "type": "sharedBounds", "matched": "other", "arguments": given}]), json!({"target": "card"}))["animations"].clone()
    }
    fn geometry(given: impl Js) -> V {
        find(&bounds(&given), |animation| truthy(&animation["geometry"]))["geometry"].clone()
    }
    same!(geometry(json!({}))["clipsFading"], true);
    assert!(!known(
        &geometry(json!({"enter": "EnterTransition.None", "exit": "ExitTransition.None"}))["clipsFading"]
    ));
    // One that is laid out in the changing box has the cut of any layer.
    let laid_out = bounds(json!({"resizeMode": "ResizeMode.RemeasureToBounds"}));
    assert!(list(&laid_out).iter().any(|row26| {
        list(&row26["tracks"])
            .iter()
            .any(|row27| row27["property"] == "clipShape")
    }));
    assert!(
        list(&laid_out)
            .iter()
            .all(|row28| !known(&row28["geometry"]["clipsFading"]))
    );
}

#[test]
fn a_layer_that_fades_out_stays_cut_and_one_that_is_seen_in_between() {
    same!(cut_of(appears("fadeOut")), [[[0, true], [1, true]]]);
    let keyframes = json!({"type": "keyframes", "arguments": {"durationMillis": 100, "at": [{"at": 40, "value": 1}, {"at": 60, "value": 1}]}});
    same!(
        cut_of(
            json!({"motion": "animate", "trigger": {"kind": "change"}, "input": "alpha", "values": {"from": 0, "to": 0.5}, "spec": keyframes})
        )[0],
        [
            [0, true],
            [0.4, true],
            [0.4, false],
            [0.6, false],
            [0.6, true],
            [1, true]
        ]
    );
}
