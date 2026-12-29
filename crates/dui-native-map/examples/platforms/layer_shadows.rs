//! The shadow of a Compose layer that fades: by the public source of the layer its outline takes
//! the opacity as well, and the Android host shows that a view's shadow lies below its picture
//! (`faded-picture-*` in fixtures/native-motion/android.json).
use super::*;

fn from() -> V {
    json!({"syntax": "modifier", "text": "sample", "location": {"file": "a.kt", "line": 1, "column": 1, "start": 0, "end": 6}})
}
const LAYER: &str = "androidx.compose.ui.graphics.GraphicsLayer";
fn high() -> V {
    json!({"value": 8, "unit": "dp"})
}
fn red() -> V {
    json!([255, 0, 0, 255])
}
fn shadow(calls: impl Js) -> V {
    let calls = json!(calls);
    let made2 = convert_element(each_of(
        &calls,
        |row| json!({"platform": "Compose", "path": row[0], "value": row[1], "unit": sent(&row[2]), "from": from()}),
    ));
    same!(made2["unresolvedStyle"], []);
    let last = |name: V| {
        find_last(&made2["style"], |row3| equal(&row3["property"], &name))["value"]["value"].clone()
    };
    json!([
        last(json!("elevationAmbientColor")),
        last(json!("elevationSpotColor")),
        last(json!("elevationUnderBox")),
        last(json!("opacityCompositing"))
    ])
}
fn layer(values: impl Js) -> V {
    let values = json!(values);
    json!([
        format!("{LAYER}ModifierKt.graphicsLayer"),
        object(&each_of(&pairs(&values), |row4| json!([
            row4[0],
            (if truthy(&row4[1]["unit"]) {
                row4[1].clone()
            } else {
                json!({"value": row4[1]})
            })
        ])))
    ])
}
fn block(name: impl Js, value: impl Js, unit: impl Js) -> V {
    let name = json!(name);
    json!([format!("{LAYER}Scope.{}", say(&name)), value, unit])
}
#[test]
fn the_shadow_of_a_faded_layer_fades_twice_below_the_picture_of_the() {
    let faded = json!(["#00000080", "#00000080", "whole", "shadow-apart"]);
    same!(
        shadow(json!([layer(
            json!({"alpha": 0.5, "shadowElevation": high()})
        )])),
        faded
    );
    same!(
        shadow(json!([
            block("alpha", 0.5, undef()),
            block("shadowElevation", 8, "dp")
        ])),
        faded
    );
    same!(
        shadow(json!([layer(
            json!({"alpha": 0.5, "shadowElevation": high(), "spotShadowColor": red()})
        )])),
        ["#00000080", "#ff000080", "whole", "shadow-apart"]
    );
    same!(
        shadow(json!([layer(
            json!({"alpha": 0.5, "shadowElevation": high(), "compositingStrategy": "ModulateAlpha"})
        )])),
        ["#00000080", "#00000080", "whole", "per-draw"]
    );
}

#[test]
fn a_layer_that_is_opaque_flat_or_inside_another_one_keeps_its_shadow() {
    let none = json!([undef(), undef(), undef(), undef()]);
    same!(
        shadow(json!([layer(
            json!({"alpha": 1, "shadowElevation": high()})
        )])),
        none
    );
    same!(
        shadow(json!([layer(
            json!({"alpha": 0.5, "shadowElevation": {"value": 0, "unit": "dp"}})
        )])),
        none
    );
    let outer = json!(["androidx.compose.ui.draw.AlphaKt.alpha", 0.5]);
    same!(
        shadow(json!([outer, ["androidx.compose.ui.draw.ShadowKt.shadow", {"elevation": high()}]])),
        none
    );
}
