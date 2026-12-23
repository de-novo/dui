//! Conservative, spec-grounded `getBoundingClientRect()` proofs for SVG graphics content
//! during browserless execution (#980).
//!
//! Geometry follows SVG 2 (§5.4, §8.2, §8.3, §8.5, §9.3, §10, §15.5) and CSSOM View §7:
//! - Never-rendered SVG elements (`defs`, `title`, `desc`, `metadata`, `symbol`, `marker`,
//!   `pattern`, `clipPath`, `mask`, gradients, `filter` / `fe*`, `script`, `style`, `view`,
//!   animation elements, and all their descendants) and elements hidden by `display: none`
//!   answer an empty zero-sized rectangle `(0, 0, 0, 0)`.
//! - Rendered SVG shapes (`rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `path`),
//!   explicitly sized `image`, and containers (`g`, `a`, nested `svg`) compute their exact
//!   object bounding box (fill box, excluding stroke) in their own inner user space, then
//!   transform its four corners through the single composed 2D affine CTM from the proven
//!   outer `<svg>` CSS content box.
//! - Anything that cannot be proven exactly (`text`, `tspan`, `textPath`, `use`,
//!   `foreignObject`, `switch`, auto-sized `image`, unresolved CSS overrides of geometry or
//!   transform properties, malformed paths/number lists, non-finite values, or degenerate
//!   child contributions to a container union) returns `Err` with a specific reason instead
//!   of guessing.

mod element_bbox;
mod geometry;
mod lengths;
mod path_bbox;
mod path_extrema;
mod path_tokens;
mod rendering;
mod shapes;
#[cfg(test)]
mod tests;
mod transforms;
mod viewports;

use super::{answers::hidden_box_json, context::Context, proof::Proof, rects::VisualRect};
use dui_core::source_model as sm;
use element_bbox::svg_element_local_bbox;
use geometry::{SvgMatrix, SvgRect, SvgViewport};
use rendering::{svg_element_display_none, svg_never_rendered};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use transforms::svg_transform_matrix;
use viewports::{nested_svg_viewport, svg_view_box, svg_viewport_matrix};

fn svg_measurement_json(rect: SvgRect) -> Value {
    json!({
        "hidden": false,
        "x": rect.x,
        "y": rect.y,
        "width": rect.width,
        "height": rect.height,
        // SVG attribute transforms are already part of this rect. Reporting the same visual
        // rect keeps the worker from treating a proven SVG transform as an unknown CSS transform.
        "visualStatus": "known",
        "visualX": rect.x,
        "visualY": rect.y,
        "visualWidth": rect.width,
        "visualHeight": rect.height,
    })
}

/// Answer one SVG-content `getBoundingClientRect()` from the proven CSS box of its outermost
/// inline `<svg>` viewport, composing the outer viewport `viewBox`/`preserveAspectRatio`,
/// any nested `<svg>` viewports, and all ancestor and element transforms into one 2D affine
/// CTM before transforming the target's local object bounding box.
pub(super) fn svg_measurement(
    ctx: &mut Context<'_>,
    id: &str,
    visuals: &BTreeMap<String, Option<VisualRect>>,
) -> Result<Option<Value>, String> {
    let Some(entry) = ctx.elements.get(id) else {
        return Err("element is not in the settled model".to_owned());
    };
    let element = entry.element;
    if svg_not_rendered(ctx, id)? {
        return Ok(Some(hidden_box_json()));
    }
    let (outer_id, chain) = outer_svg_chain(ctx, id)?;
    let Some((mut ctm, mut viewport)) = outer_svg_viewport(ctx, &outer_id, visuals)? else {
        return Ok(Some(hidden_box_json()));
    };
    // Compose transforms top-down from the outer `<svg>` to the target element.
    for node in chain.into_iter().rev() {
        if node.tag.eq_ignore_ascii_case("svg") {
            let (nested_matrix, nested_viewport) = nested_svg_viewport(node, Some(viewport))?;
            ctm = ctm.multiply(nested_matrix);
            viewport = nested_viewport;
        } else {
            ctm = ctm.multiply(svg_transform_matrix(node)?);
        }
        if !ctm.finite() {
            return Err("SVG transform is not finite".to_owned());
        }
    }
    // Compute the target's local object bounding box and transform it once through the CTM.
    let local = svg_element_local_bbox(element, Some(viewport), 0)?.unwrap_or_else(SvgRect::empty);
    let rect = ctm.transform_rect(local)?;
    Ok(Some(svg_measurement_json(rect)))
}

/// Whether the element answers (0, 0, 0, 0): it or an ancestor is never rendered or has
/// `display: none`.
fn svg_not_rendered(ctx: &Context<'_>, id: &str) -> Result<bool, String> {
    let lineage = || {
        std::iter::successors(ctx.elements.get(id), |entry| {
            ctx.elements.get(entry.parent.as_deref()?)
        })
    };
    if lineage().any(|entry| svg_never_rendered(&entry.element.tag)) {
        return Ok(true);
    }
    for entry in lineage() {
        if svg_element_display_none(entry.element)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The outermost enclosing `<svg>` (the HTML CSS box where `inside_svg == false`) and the SVG
/// elements from the target up to it, `[target, parent, ...]`.
fn outer_svg_chain<'a>(
    ctx: &Context<'a>,
    id: &str,
) -> Result<(String, Vec<&'a sm::Element>), String> {
    let mut chain = Vec::new();
    let mut current = ctx.elements.get(id);
    while let Some(entry) = current {
        chain.push(entry.element);
        let Some(parent_id) = &entry.parent else {
            break;
        };
        let Some(parent) = ctx.elements.get(parent_id) else {
            return Err("SVG ancestor is not in the settled model".to_owned());
        };
        if parent.element.tag.eq_ignore_ascii_case("svg") && !parent.inside_svg {
            return Ok((parent_id.clone(), chain));
        }
        match parent.element.tag.to_ascii_lowercase().as_str() {
            "foreignobject" => {
                return Err("SVG foreignObject content geometry is not proven".to_owned());
            }
            "switch" => {
                return Err("SVG switch child visibility is not proven".to_owned());
            }
            "text" | "tspan" | "textpath" => {
                return Err("SVG text geometry is not proven".to_owned());
            }
            _ => {}
        }
        current = Some(parent);
    }
    Err("SVG content has no SVG viewport".to_owned())
}

/// The page transform and the user-space viewport of the outer `<svg>`, once its CSS box, zoom
/// and visual transform are proven; `None` when it has no box.
fn outer_svg_viewport(
    ctx: &mut Context<'_>,
    id: &str,
    visuals: &BTreeMap<String, Option<VisualRect>>,
) -> Result<Option<(SvgMatrix, SvgViewport)>, String> {
    let Some(entry) = ctx.elements.get(id) else {
        return Err("SVG viewport is not in the settled model".to_owned());
    };
    let element = entry.element;
    match ctx.proof(id) {
        Proof::Hidden | Proof::NoBox => return Ok(None),
        Proof::Proven => {}
        Proof::Unproven(_) => return Err("the outer SVG viewport box is unproven".to_owned()),
    }
    let Some(node) = ctx.boxes.get(id).copied() else {
        return Err("the outer SVG viewport was not laid out".to_owned());
    };
    let Some(zoom) = ctx.effective_zoom(id) else {
        return Err("the outer SVG viewport zoom is unproven".to_owned());
    };
    let content_width = (node.width
        - node.border.left
        - node.border.right
        - node.padding.left
        - node.padding.right)
        .max(0.0);
    let content_height = (node.height
        - node.border.top
        - node.border.bottom
        - node.padding.top
        - node.padding.bottom)
        .max(0.0);
    let Some(world) = visuals
        .get(id)
        .copied()
        .flatten()
        .and_then(|visual| visual.matrix)
        .map(SvgMatrix::from)
    else {
        return Err("the outer SVG viewport visual transform is unproven".to_owned());
    };
    let (view, viewport) = match svg_view_box(element)? {
        Some((_, _, width, height)) => (
            svg_viewport_matrix(element, content_width, content_height)?,
            SvgViewport { width, height },
        ),
        None => (
            SvgMatrix::scale(zoom, zoom),
            SvgViewport {
                width: content_width / zoom,
                height: content_height / zoom,
            },
        ),
    };
    let ctm = world
        .multiply(SvgMatrix::translate(
            node.border.left + node.padding.left,
            node.border.top + node.padding.top,
        ))
        .multiply(view);
    if !ctm.finite() {
        return Err("the outer SVG viewport transform is not finite".to_owned());
    }
    Ok(Some((ctm, viewport)))
}
