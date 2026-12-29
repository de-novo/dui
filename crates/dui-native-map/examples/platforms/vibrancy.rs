//! The effects of a UIVisualEffectView: a material, and content that takes color from the material.
use super::*;

fn from() -> V {
    json!({"syntax": "inline", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn blur() -> V {
    json!({"api": "UIKit.UIBlurEffect.init(style:)", "args": {"style": {"value": "systemThinMaterial"}}})
}
fn vibrancy(style: impl Js) -> V {
    let style = json!(style);
    json!({"api": "UIKit.UIVibrancyEffect.init(blurEffect:style:)", "args": {"blurEffect": {"value": blur()}, "style": {"value": style}}})
}
fn converted(value: impl Js) -> V {
    let made = convert_element(
        json!([{"platform": "iOS", "path": "UIKit.UIVisualEffectView.effect", "value": value, "from": from(), "owner": "UIVisualEffectView", "direction": "ltr", "environment": {"contentSize": "large"}}]),
    );
    same!(made["unresolvedStyle"], []);
    object(&each_of(&made["style"], |one| {
        json!([one["property"], one["value"]["value"]])
    }))
}
#[test]
fn a_blur_effect_is_a_material_of_an_iphone() {
    same!(converted(blur()), {"surfaceMaterial": "thin", "surfaceMaterialSystem": "ios"});
}

#[test]
fn a_vibrancy_effect_says_how_content_takes_color_and_leaves_the() {
    for row2 in list(&json!([
        ["label", "label"],
        ["secondaryLabel", "secondary-label"],
        ["tertiaryFill", "tertiary-fill"],
        ["separator", "separator"]
    ])) {
        same!(converted(vibrancy(&row2[0])), {"contentVibrancy": row2[1], "surfaceMaterialSystem": "ios"});
    }
}
