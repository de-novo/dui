//! What a cached group raster depends on: box geometry, styles and text, quantised so float noise
//! does not change the key.

use super::plan::{box_extent, layered, line_area};
use crate::shared::{controls::is_field_tag, painter::SharedPainter, style_values::Rect};
use dui_layout::BoxNode;
use gpui::{Pixels, Point, px};
use serde_json::Value;
use std::{
    fmt::Write as _,
    hash::{Hash, Hasher},
};

/// A device coordinate quantised to 1/64 pixel, so float noise does not change a key.
pub(super) fn quantised(value: f64) -> i64 {
    (value * 64.0).round() as i64
}

/// `rect` quantised, relative to `offset`.
pub(super) fn key_rect(rect: Rect, offset: Point<Pixels>) -> [i64; 4] {
    let rect = rect - offset;
    [
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    ]
    .map(|value| quantised(f64::from(f32::from(value))))
}

/// A hash of what a node's paint depends on besides its geometry: its style, its
/// opacity, and its image or its text as a form control. Made once per paint context.
fn style_key(painter: &SharedPainter<'_>, id: &str) -> u64 {
    let context = painter.context;
    if let Some(key) = context.style_keys.borrow().get(id) {
        return *key;
    }
    let mut hasher = std::hash::DefaultHasher::new();
    format!(
        "{:?}|{:?}|{:?}",
        context.styles.get(id),
        context.opacities.get(id),
        context.placeholders.get(id)
    )
    .hash(&mut hasher);
    if let Some(entry) = context.nodes.get(id)
        && let Some(tag) = entry.get("tag").and_then(Value::as_str)
        && (entry.get("symbol").is_some()
            || matches!(tag, "svg" | "img" | "canvas")
            || is_field_tag(tag))
    {
        entry.to_string().hash(&mut hasher);
        context.drawings.text(id).hash(&mut hasher);
    }
    let key = hasher.finish();
    context.style_keys.borrow_mut().insert(id.to_owned(), key);
    key
}

/// What can reach `area`: a pixel more, as the drawer takes (see `Drawer::shown`).
fn near(area: Rect) -> Rect {
    area.dilate(px(1.0))
}

/// Writes everything the drawn raster depends on, relative to `offset`. Boxes that paint
/// nothing inside `area` are left out.
pub(super) fn describe(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    offset: Point<Pixels>,
    area: Option<Rect>,
    out: &mut String,
) {
    if area.is_some_and(|area| !box_extent(painter, node).intersects(&near(area))) {
        return;
    }
    let _ = write!(out, "[{}|", node.id);
    // A filter or a mask of a group can bring paint from outside of the area into it.
    let area = area.filter(|_| !layered(painter, node));
    describe_box(painter, node, offset, area, out);
    for child in &node.children {
        describe(painter, child, offset, area, out);
    }
    out.push(']');
}

/// [`describe`] for what a box paints by itself, without its name: boxes that look the same
/// have the same description. The lines of text that do not reach `area` are left out.
pub(super) fn describe_box(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    offset: Point<Pixels>,
    area: Option<Rect>,
    out: &mut String,
) {
    let (dx, dy) = (
        f64::from(f32::from(offset.x)),
        f64::from(f32::from(offset.y)),
    );
    let _ = write!(
        out,
        "{}|{}|{}|{}|{}|{:?}|{:?}|{:x}|{:?}|{:?}",
        node.kind,
        quantised(node.x - dx),
        quantised(node.y - dy),
        quantised(node.width),
        quantised(node.height),
        node.border,
        node.padding,
        style_key(painter, &node.id),
        node.inline_fragments,
        node.transform,
    );
    let material = super::plan::own(painter, node).is_some_and(super::material::is_drawn);
    if material && painter.dark(&node.id) {
        out.push_str("|dark");
    }
    if let Some(glass) = painter.groups.glass.borrow().get(&node.id) {
        let _ = write!(out, "|{:?}", glass.moved(offset));
    }
    out.push_str(&painter.light_key(node).unwrap_or_default());
    let shown = area.map(near);
    for fragment in &node.text_lines {
        if shown.is_some_and(|shown| !line_area(node, fragment).intersects(&shown)) {
            continue;
        }
        let owner = fragment.node_id.as_deref().unwrap_or(&node.id);
        let _ = write!(
            out,
            "|{}|{}|{}|{:?}|{:x}",
            quantised(fragment.x),
            quantised(fragment.y),
            quantised(fragment.baseline),
            (
                &fragment.text,
                &fragment.style,
                fragment.width,
                fragment.height
            ),
            style_key(painter, owner),
        );
    }
}
