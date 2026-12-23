//! `decorationArea`: the rectangle that a box paints its background, borders, outline and
//! shadows on in place of its border box. The box keeps its size and its content its place.

use super::{output::BoxNode, table::BoxArea, text_style::specified_font_size_of};
use crate::style::{ComputedStyle, LayoutEnvironment};
use dui_core::source_model as sm;

pub(super) const UNRESOLVED: &str = "decorationArea: the area is not a proven rectangle";

/// The declared rectangle, which is known once the box has a size.
#[derive(Clone, Debug)]
pub(in crate::engine) struct Spec {
    shape: Option<sm::ClipShape>,
    env: LayoutEnvironment,
    font_size: f64,
}

pub(super) fn spec(style: &ComputedStyle, env: LayoutEnvironment) -> Option<Spec> {
    let shape = match style.values.get(&sm::StyleProperty::DecorationArea)? {
        sm::StyleValue::Keyword { value } if value == "none" => return None,
        sm::StyleValue::ClipShape { clips } if clips.len() == 1 => Some(clips[0].shape.clone()),
        _ => None,
    };
    Some(Spec {
        shape,
        env,
        font_size: specified_font_size_of(style, env, env.root_font_size),
    })
}

/// Gives the sized box its area. One without a size paints nothing.
pub(super) fn place(out: &mut BoxNode, spec: &Spec) {
    let shape = spec.shape.as_ref();
    let size = (out.width, out.height);
    match shape.and_then(|shape| rectangle(shape, size, spec.env, spec.font_size)) {
        Some(area) => {
            out.decoration_area = Some(BoxArea {
                width: area.width.max(0.0),
                height: area.height.max(0.0),
                ..area
            });
        }
        None => out.unresolved.push(UNRESOLVED.to_owned()),
    }
}

/// The rectangle that a basic shape describes in a box of `(width, height)`.
pub(super) fn rectangle(
    shape: &sm::ClipShape,
    (width, height): (f64, f64),
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<BoxArea> {
    let length = |length: &sm::LengthSum, basis: f64| {
        crate::length_sum::px(length, env, font_size, basis).filter(|value| value.is_finite())
    };
    match shape {
        sm::ClipShape::Inset(inset) => {
            let i = &inset.inset;
            let (left, top) = (length(&i.left, width)?, length(&i.top, height)?);
            Some(BoxArea {
                x: left,
                y: top,
                width: width - left - length(&i.right, width)?,
                height: height - top - length(&i.bottom, height)?,
            })
        }
        sm::ClipShape::Xywh(xywh) => {
            let r = &xywh.xywh;
            Some(BoxArea {
                x: length(&r.x, width)?,
                y: length(&r.y, height)?,
                width: length(&r.width, width)?,
                height: length(&r.height, height)?,
            })
        }
        sm::ClipShape::Rect(rect) => {
            let r = &rect.rect;
            let edge = |edge: &sm::ClipShapeRectEdge, basis: f64, auto: f64| match edge {
                sm::ClipShapeRectEdge::Auto(_) => Some(auto),
                sm::ClipShapeRectEdge::Length(value) => length(value, basis),
            };
            let (left, top) = (edge(&r.left, width, 0.0)?, edge(&r.top, height, 0.0)?);
            Some(BoxArea {
                x: left,
                y: top,
                width: edge(&r.right, width, width)?.max(left) - left,
                height: edge(&r.bottom, height, height)?.max(top) - top,
            })
        }
        sm::ClipShape::Box(_)
        | sm::ClipShape::Circle(_)
        | sm::ClipShape::Ellipse(_)
        | sm::ClipShape::Polygon(_)
        | sm::ClipShape::Path(_)
        | sm::ClipShape::BoxPath(_)
        | sm::ClipShape::Ray(_) => None,
    }
}
