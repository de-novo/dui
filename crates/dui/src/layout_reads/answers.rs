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
    let inline_item = ctx.fact(id).and_then(|fact| fact.inline_item);
    let mut out = rectangle_fields(ctx, id, node, visual);
    fn put(out: &mut Map<String, Value>, key: &str, value: f64) {
        out.insert(key.to_owned(), json!(value));
    }
    let zoom = ctx.effective_zoom(id);
    if let Some(width) = ctx.unscaled_rounded_size(id, node.width) {
        put(&mut out, "offsetWidth", width);
    }
    if let Some(height) = ctx.unscaled_rounded_size(id, node.height) {
        put(&mut out, "offsetHeight", height);
    }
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
    match inline_item {
        // A non-atomic inline box has no client area and no scrolling area (CSSOM View §4),
        // and a ResizeObserver reports zero sizes for it.
        Some(false) => {
            for key in [
                "clientWidth",
                "clientHeight",
                "clientLeft",
                "clientTop",
                "scrollWidth",
                "scrollHeight",
            ] {
                put(&mut out, key, 0.0);
            }
            out.insert("inline".to_owned(), json!(true));
            out.insert(
                "resize".to_owned(),
                json!({"contentWidth": 0.0, "contentHeight": 0.0, "paddingLeft": 0.0,
                       "paddingTop": 0.0, "borderWidth": 0.0, "borderHeight": 0.0}),
            );
        }
        // An atomic inline box's padding and border are not in the box tree.
        Some(true) => {}
        None => {
            // Unproven classic scroll-indicator space consumes content-box size on one
            // axis only. It never moves or sizes the outer border box, so the box stays
            // proven while exactly the affected content-box measurements stay unknown.
            let (inline_unknowns, block_unknowns) = ctx
                .fact(id)
                .map(|fact| {
                    (
                        fact.scrollbar_inline_unknowns.clone(),
                        fact.scrollbar_block_unknowns.clone(),
                    )
                })
                .unwrap_or_default();
            let inline_unknown = !inline_unknowns.is_empty();
            let block_unknown = !block_unknowns.is_empty();
            let mut unproven_metrics = Map::new();
            let mut unproven = |out: &mut Map<String, Value>, key: &str, reasons: &[String]| {
                out.remove(key);
                unproven_metrics.insert(
                    key.to_owned(),
                    Value::Array(reasons.iter().map(|r| json!(r)).collect()),
                );
            };
            if inline_unknown {
                unproven(&mut out, "clientWidth", &inline_unknowns);
            } else if let Some(width) = ctx.unscaled_rounded_size(id, client_width) {
                put(&mut out, "clientWidth", width);
            }
            if block_unknown {
                unproven(&mut out, "clientHeight", &block_unknowns);
            } else if let Some(height) = ctx.unscaled_rounded_size(id, client_height) {
                put(&mut out, "clientHeight", height);
            }
            if let Some(left) = ctx.unscaled_rounded(id, node.border.left + node.scrollbar.left) {
                put(&mut out, "clientLeft", left);
            }
            if let Some(top) = ctx.unscaled_rounded(id, node.border.top + node.scrollbar.top) {
                put(&mut out, "clientTop", top);
            }
            if let Some(zoom) = zoom {
                let mut resize = resize_dimensions(node, zoom);
                if inline_unknown {
                    resize.as_object_mut().map(|r| r.remove("contentWidth"));
                }
                if block_unknown {
                    resize.as_object_mut().map(|r| r.remove("contentHeight"));
                }
                out.insert("resize".to_owned(), resize);
            }
            if let Some((width, height)) = ctx.scroll_size(id, node) {
                if let Some(width) = width {
                    if inline_unknown {
                        unproven(&mut out, "scrollWidth", &inline_unknowns);
                    } else {
                        put(&mut out, "scrollWidth", width);
                    }
                }
                if let Some(height) = height {
                    if block_unknown {
                        unproven(&mut out, "scrollHeight", &block_unknowns);
                    } else {
                        put(&mut out, "scrollHeight", height);
                    }
                }
            }
            if !unproven_metrics.is_empty() {
                out.insert(
                    "unprovenMetrics".to_owned(),
                    Value::Object(unproven_metrics),
                );
            }
        }
    }
    if let Some((left, top)) = ctx.offset_position(id, node) {
        out.insert("offsetLeft".to_owned(), json!(left));
        out.insert("offsetTop".to_owned(), json!(top));
    }
    Value::Object(out)
}
