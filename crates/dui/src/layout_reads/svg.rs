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
    let entry_element = entry.element.clone();
    let entry_parent = entry.parent.clone();

    // 1. Never-rendered SVG elements (and any descendant of one) always return (0, 0, 0, 0).
    if svg_never_rendered(&entry_element.tag) {
        return Ok(Some(hidden_box_json()));
    }
    let mut scan = entry_parent.clone();
    while let Some(candidate) = scan {
        let Some(parent_entry) = ctx.elements.get(&candidate) else {
            break;
        };
        if svg_never_rendered(&parent_entry.element.tag) {
            return Ok(Some(hidden_box_json()));
        }
        scan = parent_entry.parent.clone();
    }

    // 2. Any element or ancestor with `display: none` returns (0, 0, 0, 0).
    if svg_element_display_none(&entry_element)? {
        return Ok(Some(hidden_box_json()));
    }
    let mut scan = entry_parent.clone();
    while let Some(candidate) = scan {
        let Some(parent_entry) = ctx.elements.get(&candidate) else {
            break;
        };
        if svg_element_display_none(parent_entry.element)? {
            return Ok(Some(hidden_box_json()));
        }
        scan = parent_entry.parent.clone();
    }

    // 3. Walk up to the outermost enclosing `<svg>` (the HTML CSS box where `inside_svg == false`),
    // collecting the inner SVG element chain `[..., parent, entry]` in bottom-up order.
    let mut chain: Vec<sm::Element> = vec![entry_element.clone()];
    let mut outer_svg_id: Option<String> = None;
    let mut current = entry_parent;
    while let Some(candidate) = current {
        let Some(parent_entry) = ctx.elements.get(&candidate) else {
            return Err("SVG ancestor is not in the settled model".to_owned());
        };
        if parent_entry.element.tag.eq_ignore_ascii_case("svg") && !parent_entry.inside_svg {
            outer_svg_id = Some(candidate);
            break;
        }
        match parent_entry.element.tag.to_ascii_lowercase().as_str() {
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
        chain.push(parent_entry.element.clone());
        current = parent_entry.parent.clone();
    }
    let Some(viewport_id) = outer_svg_id else {
        return Err("SVG content has no SVG viewport".to_owned());
    };
    let Some(viewport_entry) = ctx.elements.get(&viewport_id) else {
        return Err("SVG viewport is not in the settled model".to_owned());
    };
    let viewport_element = viewport_entry.element.clone();

    // 4. Verify the outer `<svg>` CSS box, zoom, and visual transform.
    match ctx.proof(&viewport_id) {
        Proof::Hidden | Proof::NoBox => return Ok(Some(hidden_box_json())),
        Proof::Proven => {}
        Proof::Unproven(_) => return Err("the outer SVG viewport box is unproven".to_owned()),
    }
    let Some(viewport_box) = ctx.boxes.get(&viewport_id).copied() else {
        return Err("the outer SVG viewport was not laid out".to_owned());
    };
    let Some(zoom) = ctx.effective_zoom(&viewport_id) else {
        return Err("the outer SVG viewport zoom is unproven".to_owned());
    };
    let content_width = (viewport_box.width
        - viewport_box.border.left
        - viewport_box.border.right
        - viewport_box.padding.left
        - viewport_box.padding.right)
        .max(0.0);
    let content_height = (viewport_box.height
        - viewport_box.border.top
        - viewport_box.border.bottom
        - viewport_box.padding.top
        - viewport_box.padding.bottom)
        .max(0.0);
    let Some(visual) = visuals.get(&viewport_id).copied().flatten() else {
        return Err("the outer SVG viewport visual transform is unproven".to_owned());
    };
    let Some(world) = visual.matrix.map(SvgMatrix::from) else {
        return Err("the outer SVG viewport visual transform is unproven".to_owned());
    };
    let (outer_view, mut current_viewport) = match svg_view_box(&viewport_element)? {
        Some((_, _, vb_width, vb_height)) => (
            svg_viewport_matrix(&viewport_element, content_width, content_height)?,
            SvgViewport {
                width: vb_width,
                height: vb_height,
            },
        ),
        None => (
            SvgMatrix::scale(zoom, zoom),
            SvgViewport {
                width: content_width / zoom,
                height: content_height / zoom,
            },
        ),
    };
    let mut ctm = world
        .multiply(SvgMatrix::translate(
            viewport_box.border.left + viewport_box.padding.left,
            viewport_box.border.top + viewport_box.padding.top,
        ))
        .multiply(outer_view);
    if !ctm.finite() {
        return Err("the outer SVG viewport transform is not finite".to_owned());
    }

    // 5. Compose transforms top-down from the outer `<svg>` to the target element.
    chain.reverse();
    for node in &chain {
        if node.tag.eq_ignore_ascii_case("svg") {
            let (nested_matrix, nested_viewport) =
                nested_svg_viewport(node, Some(current_viewport))?;
            ctm = ctm.multiply(nested_matrix);
            current_viewport = nested_viewport;
        } else {
            ctm = ctm.multiply(svg_transform_matrix(node)?);
        }
        if !ctm.finite() {
            return Err("SVG transform is not finite".to_owned());
        }
    }

    // 6. Compute the target's local object bounding box and transform it once through the CTM.
    let local = svg_element_local_bbox(&entry_element, Some(current_viewport), 0)?
        .unwrap_or_else(SvgRect::empty);
    let rect = ctm.transform_rect(local)?;
    Ok(Some(svg_measurement_json(rect)))
}
