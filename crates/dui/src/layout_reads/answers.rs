//! Writes the measurement answers of one element.

use super::{
    context::Context,
    rects::{VisualRect, resize_dimensions},
};
use dui_layout::BoxNode;
use serde_json::{Map, Value, json};

pub(super) fn hidden_box_json() -> Value {
    json!({
        "hidden": true,
        "x": 0.0, "y": 0.0, "width": 0.0, "height": 0.0,
        "offsetWidth": 0.0, "offsetHeight": 0.0,
        "offsetLeft": 0.0, "offsetTop": 0.0,
        "clientWidth": 0.0, "clientHeight": 0.0, "clientLeft": 0.0, "clientTop": 0.0,
        "scrollWidth": 0.0, "scrollHeight": 0.0,
        "resize": {"contentWidth": 0.0, "contentHeight": 0.0, "paddingLeft": 0.0, "paddingTop": 0.0,
                   "borderWidth": 0.0, "borderHeight": 0.0},
    })
}

pub(super) fn rectangle_fields(
    ctx: &Context<'_>,
    id: &str,
    node: &BoxNode,
    visual: Option<VisualRect>,
) -> Map<String, Value> {
    let mut out = Map::new();
    if ctx.inside_scrollport(id) {
        out.insert("insideScrollport".to_owned(), json!(true));
    }
    // A translated viewport cannot be subtracted from the document
    // rectangle of a fixed or sticky subtree without additional evidence.
    let mut ancestor = Some(id);
    while let Some(key) = ancestor {
        if matches!(ctx.position(key), "fixed" | "sticky") {
            out.insert("viewportAnchored".to_owned(), json!(true));
            break;
        }
        ancestor = ctx
            .elements
            .get(key)
            .and_then(|entry| entry.parent.as_deref());
    }
    out.insert("x".to_owned(), json!(node.x));
    out.insert("y".to_owned(), json!(node.y));
    out.insert("width".to_owned(), json!(node.width));
    out.insert("height".to_owned(), json!(node.height));
    out.insert(
        "visualStatus".to_owned(),
        json!(if visual.is_some() {
            "known"
        } else {
            "unresolved"
        }),
    );
    out.insert("visualX".to_owned(), json!(visual.map(|rect| rect.x)));
    out.insert("visualY".to_owned(), json!(visual.map(|rect| rect.y)));
    out.insert(
        "visualWidth".to_owned(),
        json!(visual.map(|rect| rect.width)),
    );
    out.insert(
        "visualHeight".to_owned(),
        json!(visual.map(|rect| rect.height)),
    );
    out
}

pub(super) fn proven_box_json(
    ctx: &mut Context<'_>,
    id: &str,
    node: &BoxNode,
    visual: Option<VisualRect>,
) -> Value {
    let mut out = rectangle_fields(ctx, id, node, visual);
    if let Some(width) = ctx.unscaled_rounded_size(id, node.width) {
        put(&mut out, "offsetWidth", width);
    }
    if let Some(height) = ctx.unscaled_rounded_size(id, node.height) {
        put(&mut out, "offsetHeight", height);
    }
    match ctx.fact(id).and_then(|fact| fact.inline_item) {
        Some(false) => inline_box_fields(&mut out),
        // An atomic inline box's padding and border are not in the box tree.
        Some(true) => {}
        None => content_box_fields(ctx, id, node, &mut out),
    }
    if let Some((left, top)) = ctx.offset_position(id, node) {
        out.insert("offsetLeft".to_owned(), json!(left));
        out.insert("offsetTop".to_owned(), json!(top));
    }
    Value::Object(out)
}

fn put(out: &mut Map<String, Value>, key: &str, value: f64) {
    out.insert(key.to_owned(), json!(value));
}

/// A non-atomic inline box has no client area and no scrolling area (CSSOM View §4),
/// and a ResizeObserver reports zero sizes for it.
fn inline_box_fields(out: &mut Map<String, Value>) {
    for key in [
        "clientWidth",
        "clientHeight",
        "clientLeft",
        "clientTop",
        "scrollWidth",
        "scrollHeight",
    ] {
        put(out, key, 0.0);
    }
    out.insert("inline".to_owned(), json!(true));
    out.insert(
        "resize".to_owned(),
        json!({"contentWidth": 0.0, "contentHeight": 0.0, "paddingLeft": 0.0,
               "paddingTop": 0.0, "borderWidth": 0.0, "borderHeight": 0.0}),
    );
}

/// Unproven classic scroll-indicator space consumes content-box size on one
/// axis only. It never moves or sizes the outer border box, so the box stays
/// proven while exactly the affected content-box measurements stay unknown.
fn content_box_fields(
    ctx: &mut Context<'_>,
    id: &str,
    node: &BoxNode,
    out: &mut Map<String, Value>,
) {
    let fact = ctx.fact(id);
    let inline_unknowns: &[String] = fact.map_or(&[], |fact| &fact.scrollbar_inline_unknowns);
    let block_unknowns: &[String] = fact.map_or(&[], |fact| &fact.scrollbar_block_unknowns);
    let client_width = (node.width
        - node.border.left
        - node.border.right
        - node.scrollbar.left
        - node.scrollbar.right)
        .max(0.0);
    let client_height = (node.height
        - node.border.top
        - node.border.bottom
        - node.scrollbar.top
        - node.scrollbar.bottom)
        .max(0.0);
    let mut unproven = Map::new();
    let mut metric =
        |out: &mut Map<String, Value>, key: &str, unknowns: &[String], value: Option<f64>| {
            if !unknowns.is_empty() {
                unproven.insert(key.to_owned(), json!(unknowns));
            } else if let Some(value) = value {
                put(out, key, value);
            }
        };
    let width = ctx.unscaled_rounded_size(id, client_width);
    metric(out, "clientWidth", inline_unknowns, width);
    let height = ctx.unscaled_rounded_size(id, client_height);
    metric(out, "clientHeight", block_unknowns, height);
    if let Some(left) = ctx.unscaled_rounded(id, node.border.left + node.scrollbar.left) {
        put(out, "clientLeft", left);
    }
    if let Some(top) = ctx.unscaled_rounded(id, node.border.top + node.scrollbar.top) {
        put(out, "clientTop", top);
    }
    if let Some(zoom) = ctx.effective_zoom(id) {
        let mut resize = resize_dimensions(node, zoom);
        if let Some(sizes) = resize.as_object_mut() {
            for (key, unknowns) in [
                ("contentWidth", inline_unknowns),
                ("contentHeight", block_unknowns),
            ] {
                if !unknowns.is_empty() {
                    sizes.remove(key);
                }
            }
        }
        out.insert("resize".to_owned(), resize);
    }
    if let Some((width, height)) = ctx.scroll_size(id, node) {
        if width.is_some() {
            metric(out, "scrollWidth", inline_unknowns, width);
        }
        if height.is_some() {
            metric(out, "scrollHeight", block_unknowns, height);
        }
    }
    if !unproven.is_empty() {
        out.insert("unprovenMetrics".to_owned(), Value::Object(unproven));
    }
}
