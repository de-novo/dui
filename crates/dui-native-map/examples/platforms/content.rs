//! Contents of controls, through the readers and the checked source model.
use super::*;

fn location() -> V {
    json!({"file": "a", "line": 1, "column": 1, "start": 0, "end": 20})
}
fn tree(platform: impl Js, type_: impl Js, args: impl Js, more: impl Js) -> V {
    let more = preset(more, json!({}));
    let node = converted_tree(with(
        json!({"platform": platform, "type": type_, "arguments": args, "location": location()}),
        more.clone(),
    ));
    let valid = "adapters/native-map/offline-styles.mts#validateNode";
    same!(call(valid, json!([node])), true);
    node
}
fn styles(node: impl Js) -> V {
    let node = json!(node);
    object(&each_of(&or(&node["style"], &json!([])).clone(), |row| {
        json!([row["property"], row["value"]["value"]])
    }))
}
fn texts(node: impl Js) -> V {
    let node = json!(node);
    (if node["kind"] == "text" {
        json!([node["parts"][0]["value"]])
    } else {
        flat(&each_of(&or(&node["children"], &json!([])).clone(), |v| {
            texts(v)
        }))
    })
}
#[test]
fn a_callback_without_a_result_keeps_its_argument_name_through_the() {
    let widget =
        json!({"platform": "ios", "type": "UIKit.UIAlertAction", "arguments": {"title": undef()}});
    let prepared = call(
        "adapters/native-map/content-host.mts#content",
        json!(["widgets.prepare", widget]),
    );
    let content = call(
        "readContent",
        json!([
            with(widget.clone(), json!({"arguments": prepared["arguments"]})),
            "class",
            &prepared["class"],
        ]),
    );
    same!(content["uncalled"], ["title"]);
    same!(content["unresolved"], ["title"]);
}

/// Compare complete models with the pre-migration reader. The short proof form omits
/// source locations and unresolved declarations.
#[test]
fn the_inherited_appearance_reaches_a_button_through_its_named_and() {
    let modifiers =
        json!([{"name": "environment", "arguments": {"_": r#"\.appearsActive"#, "value": false}}]);
    let expected = json!({"kind": "element", "id": "root", "tag": "SwiftUI.Button", "location": location(), "control": {"kind": "button", "look": "appkit", "variant": "bordered-prominent", "state": ["inactive"], "slots": {"label": ["root.0"]}}, "children": [{"kind": "text", "id": "root.0", "parts": [{"kind": "literal", "value": "Go"}], "location": location()}]});
    for label in list(&json!([{"_": "Go"}, {"label": "Go"}])) {
        same!(
            tree(
                "macos",
                "SwiftUI.Button",
                with(label.clone(), json!({"buttonStyle": "borderedProminent"})),
                json!({"modifiers": modifiers})
            ),
            expected
        );
    }
}

#[test]
fn a_missing_carousel_callback_retains_its_diagnostic_and_source() {
    let tag = "HorizontalCenteredHeroCarousel";
    same!(tree("compose", tag, json!({}), undef()), {"kind": "element", "id": "root", "tag": tag, "location": location(), "control": {"kind": "carousel", "look": "compose", "variant": "centered-hero"}, "unresolvedStyle": [{"syntax": "inline", "text": tag, "location": location(), "reason": "What the code in content of HorizontalCenteredHeroCarousel returns for its items is not known"}]});
}

#[test]
fn a_mirrored_vector_follows_the_reading_direction() {
    same!(
        styles(tree(
            "compose",
            "Icon",
            json!({"imageVector": "Icons.AutoMirrored.Filled.ArrowBack"}),
            undef()
        ))["contentMirroring"],
        "rtl"
    );
}

#[test]
fn a_plain_icon_name_on_a_control_becomes_the_icon_in_its_slot() {
    let label = tree(
        "ios",
        "Label",
        json!({"_": "Favorites", "systemImage": "heart.fill"}),
        undef(),
    );
    same!(label["control"]["slots"], {"icon": ["root.0"], "label": ["root.1"]});
    same!(label["children"][0]["symbol"], {"set": "sf-symbols", "name": "heart.fill"});
    same!(texts(&label), ["Favorites"]);
}

#[test]
fn an_sf_symbol_keeps_its_variable_value_and_is_asked_from_the_system() {
    let wifi = tree(
        "ios",
        "SwiftUI.Image",
        json!({"systemName": "wifi", "variableValue": 0.4}),
        undef(),
    );
    same!(wifi["symbol"], {"set": "sf-symbols", "name": "wifi"});
    same!(styles(&wifi)["symbolVariableValue"], 0.4);
    same!(tree("macos", "AppKit.NSImageView", json!({"image": {"type": "NSImage", "arguments": {"systemSymbolName": "gear"}}}), undef())["symbol"], {"set": "sf-symbols", "name": "gear"});
}

#[test]
fn an_emitter_layer_becomes_a_particle_system() {
    let cell = json!({"type": "CAEmitterCell", "arguments": {"birthRate": 20, "lifetime": 2, "velocity": 50, "emissionLongitude": -PI / 2., "emissionRange": PI / 2., "color": [255, 0, 0, 255], "alphaSpeed": -0.5, "contents": {"width": 12, "height": 6}, "contentsScale": 2}});
    let node = tree(
        "ios",
        "QuartzCore.CAEmitterLayer",
        json!({"emitterCells": [cell], "emitterPosition": [100, 10], "emitterShape": "circle", "emitterSize": [30, 0], "birthRate": 2, "seed": 7}),
        undef(),
    );
    // "birthRate: a multiplier applied to the cell-defined birth rate"; the circle has the
    // radius `emitterSize.width`.
    same!(node["particles"], {"x": 100, "y": 10, "shape": "ellipse", "width": 60, "height": 60, "seed": 7, "cells": [{"rate": 40, "lifetime": 2, "speed": 50, "spin": 0, "scale": 1, "width": 6, "height": 3, "color": [1, 0, 0, 1], "direction": -90, "cone": 90, "colorSpeed": [0, 0, 0, -0.5]}]});
    // Without the file of the picture a particle is a box of its color.
    same!(
        each_of(&node["unresolvedStyle"], |row2| row2["reason"].clone()),
        ["The argument contents of QuartzCore.CAEmitterLayer is not converted"]
    );
}

#[test]
fn a_particle_has_the_picture_the_depth_and_the_cells_of_its_emitter() {
    fn cell(more: impl Js) -> V {
        let more = json!(more);
        json!({"type": "CAEmitterCell", "arguments": with(json!({"birthRate": 2, "lifetime": 1, "velocity": 40, "contents": {"asset": "spark.png", "width": 16, "height": 8}}), more.clone())})
    }
    let inner = cell(
        json!({"contentsRect": [0.5, 0, 0.5, 1], "magnificationFilter": "nearest", "minificationFilter": "trilinear"}),
    );
    let layer = json!({"emitterPosition": [100, 10], "emitterShape": "cuboid", "emitterSize": [30, 20], "emitterDepth": 10, "emitterZPosition": 5, "emitterMode": "points", "renderMode": "additive", "preservesDepth": true, "birthRate": 3, "velocity": 2, "lifetime": 0.5, "scale": 4, "spin": 3, "emitterCells": [cell(json!({"emissionLatitude": PI / 4., "zAcceleration": 7, "spin": PI, "minificationFilterBias": 1, "emitterCells": [inner]}))]});
    let made3 = tree("ios", "QuartzCore.CAEmitterLayer", &layer, undef());
    assert!(!known(&made3["unresolvedStyle"]));
    let made4 = made3["particles"].clone();
    let system = without(&made4, &["cells"]);
    same!(system, {"x": 100, "y": 10, "z": 5, "shape": "box", "width": 30, "height": 20, "depth": 10, "on": "corners", "additive": true, "facesViewer": true, "seed": 0});
    same!(
        json!([
            made4["cells"][0]["elevation"],
            made4["cells"][0]["accelerationZ"],
            made4["cells"][0]["rate"],
            made4["cells"][0]["spin"],
            made4["cells"][0]["scale"]
        ]),
        [-45, 7, 6, 540, 4]
    );
    same!(made4["cells"][0]["picture"], {"image": {"kind": "asset", "asset": "spark.png"}});
    // The layer's speed and lifetime reach the inner cell, its birth rate and scale do not.
    let made5 = made4["cells"][0]["cells"].clone();
    same!(
        json!([
            made5[0]["rate"],
            made5[0]["lifetime"],
            made5[0]["speed"],
            made5[0]["scale"]
        ]),
        [2, 0.5, 80, 1]
    );
    same!(made5[0]["picture"], {"image": {"kind": "asset", "asset": "spark.png"}, "part": [0.5, 0, 0.5, 1], "pixels": [16, 8], "enlarged": "none", "reduced": "medium"});
    // On macOS a layer's y axis points up unless it says otherwise.
    let reasons = |more: V| {
        size(
            &or(
                &tree(
                    "macos",
                    "QuartzCore.CAEmitterLayer",
                    with(layer.clone(), more.clone()),
                    undef(),
                )["unresolvedStyle"],
                &json!([]),
            )
            .clone(),
        )
    };
    same!(
        json!([reasons(json!({})), reasons(json!({"yAxis": "down"}))]),
        [1, 0]
    );
}

#[test]
fn the_selected_item_of_a_control_is_marked() {
    let apple = tree(
        "ios",
        "UIKit.UISegmentedControl",
        json!({"items": ["A", "B"], "selectedSegmentIndex": 1}),
        undef(),
    );
    same!(
        each_of(&apple["children"], |row6| json!([
            row6["control"]["kind"],
            row6["control"]["look"],
            row6["control"]["state"]
        ])),
        [
            ["segment", "uikit", undef()],
            ["segment", "uikit", ["selected"]]
        ]
    );
}

#[test]
fn macos_image_rules_name_the_system_symbol_set() {
    let rule = "adapters/native-map/content.mts#contentRule";
    same!(
        call(rule, json!(["macos", "Image", "systemName"]))["rule"]["symbol"],
        "sf-symbols"
    );
    same!(
        call(rule, json!(["macos", "SwiftUICore.Image", "systemName"]))["rule"]["symbol"],
        "sf-symbols"
    );
}

#[test]
fn the_orientation_of_a_picture_is_the_turn_that_brings_its_stored() {
    // UIImage.Orientation.right: the pixels match the display after a turn by 90 degrees
    // clockwise. leftMirrored is Exif 5, a transpose: the turn to the right, then mirrored.
    fn shown(orientation: impl Js) -> V {
        let image = json!({"type": "UIKit.UIImage", "arguments": {"cgImage": "a.png", "scale": 1, "orientation": orientation}});
        let node = tree("ios", "UIKit.UIImageView", json!({"image": image}), undef());
        assert!(!known(&node["unresolvedStyle"]));
        styles(&node)["imageOrientation"].clone()
    }
    same!(
        each_of(&json!(["up", "right", "down", "left"]), |v| shown(v)),
        ["none", "rotate-90", "rotate-180", "rotate-270"]
    );
    same!(
        each_of(&json!(["upMirrored", "leftMirrored"]), |v| shown(v)),
        ["flip", "flip-rotate-90"]
    );
    // Two pixels to a point halve the size, for which the model has no property.
    let image = json!({"type": "UIKit.UIImage", "arguments": {"cgImage": "a.png", "scale": 2}});
    same!(
        size(
            &tree("ios", "UIKit.UIImageView", json!({"image": image}), undef())["unresolvedStyle"]
        ),
        1
    );
}
