//! The images that styles name: backgrounds, markers and generated boxes.

use super::{MaterializeOutcome, Materializer, materialize_node_in};
use dui_core::source_model as sm;
use serde_json::Value;

fn annotate_image_style_value(value: &mut sm::StyleValue, materializer: &mut Materializer) {
    let original = std::mem::replace(
        value,
        sm::StyleValue::Keyword {
            value: "none".into(),
        },
    );
    *value = match original {
        sm::StyleValue::Image {
            paint,
            mut intrinsic_width,
            mut intrinsic_height,
            mut intrinsic_ratio,
        } => {
            if let sm::FillPaint::Image { reference, .. } = &paint
                && let Some(evidence) = materializer.css_image_evidence(reference)
            {
                intrinsic_width = evidence.width;
                intrinsic_height = evidence.height;
                intrinsic_ratio = evidence.ratio;
            }
            sm::StyleValue::Image {
                paint,
                intrinsic_width,
                intrinsic_height,
                intrinsic_ratio,
            }
        }
        sm::StyleValue::Token { token, resolved } => {
            if let Some(mut resolved) = resolved {
                annotate_image_style_value(&mut resolved, materializer);
                sm::StyleValue::Token {
                    token,
                    resolved: Some(resolved),
                }
            } else {
                sm::StyleValue::Token {
                    token,
                    resolved: None,
                }
            }
        }
        sm::StyleValue::Unresolved {
            text,
            reason,
            refinement,
        } => {
            if let Some(mut refinement) = refinement {
                annotate_image_style_value(&mut refinement, materializer);
                sm::StyleValue::Unresolved {
                    text,
                    reason,
                    refinement: Some(refinement),
                }
            } else {
                sm::StyleValue::Unresolved {
                    text,
                    reason,
                    refinement: None,
                }
            }
        }
        other => other,
    };
}

pub(super) fn annotate_image_styles(element: &mut sm::Element, materializer: &mut Materializer) {
    for declaration in &mut element.style {
        if declaration.property == sm::StyleProperty::ListStyleImage {
            annotate_image_style_value(&mut declaration.value, materializer);
        }
    }
    // The cascade copies the winning image into the marker, which layout reads.
    if let Some(marker) = element.marker.as_deref_mut()
        && let sm::ListMarkerContent::Image { image, .. } = &mut marker.content
    {
        annotate_image_style_value(image, materializer);
    }
}

/// Publish the project image of a CSS image value (`list-style-image`, a marker image):
/// copy its bytes as an archive asset, point the value at it and stamp its natural size.
pub(super) fn materialize_css_image(
    value: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    match value.get("kind").and_then(Value::as_str) {
        Some("token") => {
            if let Some(resolved) = value.get_mut("resolved") {
                materialize_css_image(resolved, materializer, outcome);
            }
        }
        Some("image") => {
            let Some(path) = value
                .pointer("/paint/reference")
                .filter(|reference| reference["kind"] == "project")
                .and_then(|reference| reference["path"].as_str())
                .map(str::to_owned)
            else {
                return;
            };
            let Some((reference, evidence)) = materializer.publish_css_image(&path) else {
                return;
            };
            value["paint"]["reference"] = reference;
            for (key, side) in [
                ("intrinsicWidth", evidence.width),
                ("intrinsicHeight", evidence.height),
                ("intrinsicRatio", evidence.ratio),
            ] {
                if let (Some(side), Some(object)) = (side, value.as_object_mut()) {
                    object.insert(key.into(), serde_json::json!(side));
                }
            }
            outcome.linked += 1;
        }
        _ => {}
    }
}

/// The list-marker image of an element: its marker content and its `listStyleImage` winners.
pub(super) fn materialize_marker_images(
    node: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    if let Some(image) = node
        .pointer_mut("/marker/content")
        .filter(|content| content["kind"] == "image")
        .and_then(|content| content.get_mut("image"))
    {
        materialize_css_image(image, materializer, outcome);
    }
    for declaration in node
        .get_mut("style")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if declaration["property"] == "listStyleImage"
            && let Some(value) = declaration.get_mut("value")
        {
            materialize_css_image(value, materializer, outcome);
        }
    }
}

/// Generated boxes hold the anonymous image boxes of `content: url()`.
pub(super) fn materialize_generated_boxes(
    node: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    if let Some(boxes) = node
        .get_mut("generatedBoxes")
        .and_then(Value::as_object_mut)
    {
        for side in ["before", "after"] {
            if let Some(generated) = boxes.get_mut(side) {
                materialize_node_in(generated, materializer, outcome, true);
            }
        }
    }
}

/// The CSS images of an executed tree: list-marker images and the image boxes of
/// `content: url()`. They come from the built CSS, not from a load the runtime saw, so they
/// are read from the served output with the containment, digest and magic checks of
/// published CSS images. Elements' own `img` loads are left to [`ExecutedImages::visit`].
pub(super) fn materialize_css_images(
    node: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    if node.get("kind").and_then(Value::as_str) == Some("element") {
        materialize_marker_images(node, materializer, outcome);
        super::fill_images::materialize_fill_images(node, materializer, outcome);
        super::wrap_shape_alpha::materialize_wrap_shapes(node, materializer, outcome);
        materialize_generated_boxes(node, materializer, outcome);
    }
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            materialize_css_images(child, materializer, outcome);
        }
    }
}
