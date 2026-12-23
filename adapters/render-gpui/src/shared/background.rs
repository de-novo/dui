//! Paints the background color of a box.

use super::{
    radii::{EllipticalRadii, circular_radii, elliptical_radii, inset, rounded_rectangle_path},
    style_values::{Rect, Values, color_value, frame, keyword, with_opacity},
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
        let (rect, radii) =
            warped_fill::color_area(node, values, clip, background_area(values, bounds, clip));
        let ink = with_opacity(hsla(color), opacity);
        if let Some(circular) = circular_radii(rect, radii) {
            crate::transform::fill_rect(window, rect, circular, ink);
        } else if let Some(path) = rounded_rectangle_path(rect, radii) {
            window.paint_path(path, ink);
        }
    }
    if let Some(crate::RValue::FillLayers(layers)) = values.get("fillLayers") {
        crate::fill_layers::paint(opacity, bounds, layers, values, env, window);
    } else if let Some(dots) = crate::fill_layers::dot_pattern(values) {
        crate::fill_layers::paint(opacity, bounds, &dots, values, env, window);
    }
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
