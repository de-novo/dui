//! Paints the background color of a box.

use super::{
    border_sides::{Stroke, border_sides},
    pixel_snapping::paint_split,
    radii::{EllipticalRadii, circular_radii, elliptical_radii, inset, rounded_rectangle_path},
    style_values::{Rect, Values, color_value, edges, frame, keyword, with_opacity},
    warped_fill,
};
use crate::{RenderEnv, hsla};
use dui_layout::BoxNode;
use gpui::{Bounds, Corners, Edges, Hsla, Pixels, Window, fill, px};
use std::collections::BTreeMap;

pub(super) fn quad(
    rect: Bounds<Pixels>,
    radii: Corners<Pixels>,
    background: Hsla,
) -> gpui::PaintQuad {
    let mut quad = fill(rect, background);
    quad.corner_radii = radii;
    quad
}

pub(super) fn paint_fill(
    node: &BoxNode,
    values: &BTreeMap<String, crate::RValue>,
    env: &RenderEnv,
    opacity: f32,
    window: &mut Window,
) {
    let bounds = frame(node);
    if let Some(color) =
        color_value(values, "backgroundColor").or_else(|| color_value(values, "background"))
    {
        let clip = keyword(values, "backgroundClip").unwrap_or("border-box");
        let mut area = background_area(values, bounds, clip);
        if clip == "border-box" && opacity >= 1.0 {
            area = under_border(node, values, area);
        }
        let (rect, radii) = warped_fill::color_area(node, values, clip, area);
        let ink = with_opacity(hsla(color), opacity);
        if paint_split(node, (rect, radii), None, ink, window) {
            // Drawn with the shares of its pixels.
        } else if let Some(circular) = circular_radii(rect, radii) {
            crate::transform::fill_rect(window, rect, circular, ink);
        } else if let Some(path) = rounded_rectangle_path(rect, radii) {
            crate::pen::path(window, path, ink);
        }
    }
    if let Some(crate::RValue::FillLayers(layers)) = values.get("fillLayers") {
        crate::fill_layers::paint(opacity, bounds, layers, values, env, window);
    } else if let Some(dots) = crate::fill_layers::dot_pattern(values) {
        crate::fill_layers::paint(opacity, bounds, &dots, values, env, window);
    }
}

/// The border box of a box with round corners, drawn in to the middle of a border that hides
/// what is under it. Both fills cover a pixel at the edge of a corner partly, and the
/// background would show between the border and what is around the box. Chrome lets it show
/// around an inline box, whose parts keep their `inline_fragments`.
fn under_border(
    node: &BoxNode,
    values: &Values,
    (rect, radii): (Rect, EllipticalRadii),
) -> (Rect, EllipticalRadii) {
    let widths = edges(node.border);
    let hides = |side: &Stroke<'_>| {
        side.width <= px(0.0) || (side.style == "solid" && side.color & 0xff == 0xff)
    };
    // With independent draws the antialiased edge of a border covers the fill only
    // partly. The fill needs its own complete edge underneath, even for opaque ink.
    if keyword(values, "opacityCompositing") == Some("per-draw")
        || !node.inline_fragments.is_empty()
        || values.contains_key("borderImage")
        || node.collapsed_borders.is_some()
        || radii == EllipticalRadii::default()
        || !border_sides(values, widths).iter().all(hides)
    {
        return (rect, radii);
    }
    inset(rect, radii, widths.map(|width| *width / 2.0))
}

/// The part of a box that a background clipped to one of its boxes covers. The inner boxes
/// have the inner corners (CSS Backgrounds 3 §3.7, §4.2). `kind` is a CSS keyword or the
/// model's name of the box.
pub(crate) fn background_area(values: &Values, rect: Rect, kind: &str) -> (Rect, EllipticalRadii) {
    let kind = match kind {
        "padding-box" => "paddingBox",
        "content-box" => "contentBox",
        other => other,
    };
    let (left, right) = crate::fill_insets_for_box(values, kind, true);
    let (top, bottom) = crate::fill_insets_for_box(values, kind, false);
    let radii = elliptical_radii(values, rect);
    if (left, right, top, bottom) == (0., 0., 0., 0.) {
        return (rect, radii);
    }
    let widths = Edges {
        top: px(top),
        right: px(right),
        bottom: px(bottom),
        left: px(left),
    };
    let (mut inner, radii) = inset(rect, radii, widths);
    inner.size.width = inner.size.width.max(px(0.));
    inner.size.height = inner.size.height.max(px(0.));
    (inner, radii)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RValue;
    use serde_json::json;

    fn area(extra: &[(&str, RValue)], node: serde_json::Value) -> Rect {
        let mut entry = json!({"id": "b", "kind": "element", "x": 0.0, "y": 0.0, "width": 40.0,
            "height": 30.0, "border": {"left": 6.0, "top": 4.0, "right": 6.0, "bottom": 0.0}});
        for (key, value) in node.as_object().into_iter().flatten() {
            entry[key] = value.clone();
        }
        let node: BoxNode = serde_json::from_value(entry).expect("box");
        let mut values = Values::new();
        for side in ["Top", "Right", "Bottom", "Left"] {
            values.insert(
                format!("border{side}Style"),
                RValue::Keyword("solid".into()),
            );
            values.insert(format!("border{side}Color"), RValue::Color(0x000000ff));
        }
        for (name, value) in extra {
            values.insert((*name).to_owned(), value.clone());
        }
        let round = crate::shared::radii::EllipticalRadius {
            horizontal: 8.0,
            vertical: 5.0,
            ..Default::default()
        };
        let radii = EllipticalRadii {
            top_left: round,
            ..EllipticalRadii::default()
        };
        under_border(&node, &values, (frame(&node), radii)).0
    }

    #[test]
    fn a_background_ends_under_the_middle_of_an_opaque_border() {
        let rect = area(&[], json!({}));
        assert_eq!((rect.left(), rect.top()), (px(3.0), px(2.0)));
        assert_eq!((rect.right(), rect.bottom()), (px(37.0), px(30.0)));
        // A border that shows what is under it keeps the whole background.
        for (name, value) in [
            ("opacityCompositing", RValue::Keyword("per-draw".into())),
            ("borderLeftColor", RValue::Color(0x00000080)),
            ("borderLeftStyle", RValue::Keyword("dashed".into())),
        ] {
            assert_eq!(area(&[(name, value)], json!({})).left(), px(0.0), "{name}");
        }
    }
}
