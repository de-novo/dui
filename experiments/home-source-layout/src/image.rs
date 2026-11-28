use serde_json::Value;
use taffy::prelude::{Style, length};

/// Supply replaced-element intrinsic sizing to Taffy while respecting explicit CSS axes.
pub(super) fn apply(style: &mut Style, node: &Value) {
    let intrinsic = &node["intrinsic"];
    let (Some(width), Some(height)) = (intrinsic["width"].as_f64(), intrinsic["height"].as_f64())
    else {
        return;
    };
    if width <= 0. || height <= 0. {
        return;
    }
    style.aspect_ratio = Some((width / height) as f32);

    let css = &node["css"];
    let is_auto = |axis: &str| matches!(css[axis].as_str(), None | Some("auto"));
    if is_auto("width") && is_auto("height") {
        style.size.width = length(width as f32);
    }
}
