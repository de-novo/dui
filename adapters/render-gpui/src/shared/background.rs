//! Paints the background color of a box.

use super::{
    border_sides::{Stroke, border_sides},
    pixel_snapping::{paint_shares, paint_split},
    radii::{
        EllipticalRadii, circular_radii, elliptical_radii, inset, rounded_rectangle_path, snap,
    },
    style_values::{Rect, Values, color_value, edges, frame, keyword, with_opacity},
    warped_fill,
};
use crate::{RenderEnv, hsla};
use dui_layout::{BoxNode, PixelSnapping};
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
        let under = (clip == "border-box" && opacity >= 1.0)
            .then(|| under_border(node, values, on_pixels(node, area, window.scale_factor())))
            .flatten();
        area = under.unwrap_or(area);
        let (rect, radii) = warped_fill::color_area(node, values, clip, area);
        let ink = with_opacity(hsla(color), opacity);
        // Half of a border of one pixel ends between two of them.
        if under.is_some() && paint_shares((rect, radii), None, ink, window)
            || paint_split(node, (rect, radii), None, ink, window)
        {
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

/// `area` where its box is drawn: on whole device pixels, unless the box is not put on them.
fn on_pixels(
    node: &BoxNode,
    (rect, radii): (Rect, EllipticalRadii),
    device: f32,
) -> (Rect, EllipticalRadii) {
    if node.pixel_snapping == PixelSnapping::None || crate::transform::active() {
        (rect, radii)
    } else {
        (snap(rect, device), radii)
    }
}

/// The border box of a box with round corners, drawn in to the middle of a border that hides
/// what is under it. Both fills cover a pixel at the edge of a corner partly, and the
/// background would show between the border and what is around the box. Chrome lets it show
/// around an inline box, whose parts keep their `inline_fragments`. `None` where the background
/// is to be seen up to its own edge.
fn under_border(
    node: &BoxNode,
    values: &Values,
    (rect, radii): (Rect, EllipticalRadii),
) -> Option<(Rect, EllipticalRadii)> {
    let widths = edges(node.border);
    let hides = |side: &Stroke<'_>| {
        side.width <= px(0.0) || (side.style == "solid" && side.color & 0xff == 0xff)
    };
    if !node.inline_fragments.is_empty()
        || (values.contains_key("borderImage") && keyword(values, "borderImage") != Some("none"))
        || node.collapsed_borders.is_some()
        || radii == EllipticalRadii::default()
        || !border_sides(values, widths).iter().all(hides)
    {
        return None;
    }
    Some(inset(rect, radii, widths.map(|width| *width / 2.0)))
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
        let whole = (frame(&node), radii);
        under_border(&node, &values, on_pixels(&node, whole, 1.0))
            .unwrap_or(whole)
            .0
    }

    #[test]
    fn only_free_edges_split_a_pixel_before_the_border_inset() {
        let rect = Bounds::new(gpui::point(px(7.5), px(2.0)), gpui::size(px(4.0), px(1.0)));
        for (pixel_snapping, left) in [(PixelSnapping::None, 7.5), (PixelSnapping::Auto, 8.0)] {
            let mut node: BoxNode = serde_json::from_value(json!({
                "id": "b", "kind": "element", "x": 7.5, "y": 2.0, "width": 4.0, "height": 1.0,
            }))
            .expect("box");
            node.pixel_snapping = pixel_snapping;
            let (area, _) = on_pixels(&node, (rect, EllipticalRadii::default()), 1.0);
            assert_eq!(area.left(), px(left));
        }
    }

    #[test]
    fn a_background_ends_under_the_middle_of_an_opaque_border() {
        let rect = area(&[], json!({}));
        assert_eq!((rect.left(), rect.top()), (px(3.0), px(2.0)));
        assert_eq!((rect.right(), rect.bottom()), (px(37.0), px(30.0)));
        // The box is on whole pixels before half of its border is taken off.
        let moved = area(
            &[],
            json!({"x": 0.4, "border": {"left": 1.0, "top": 1.0,
            "right": 1.0, "bottom": 1.0}}),
        );
        assert_eq!((moved.left(), moved.right()), (px(0.5), px(39.5)));
        // A style sheet that sets every border back says `border-image: none`.
        let none = [("borderImage", RValue::Keyword("none".into()))];
        assert_eq!(area(&none, json!({})), rect);
        // A border that shows what is under it keeps the whole background.
        for (name, value) in [
            ("borderLeftColor", RValue::Color(0x00000080)),
            ("borderLeftStyle", RValue::Keyword("dashed".into())),
        ] {
            assert_eq!(area(&[(name, value)], json!({})).left(), px(0.0), "{name}");
        }
    }
}
