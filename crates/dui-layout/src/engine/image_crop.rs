//! `imageCrop`: the view box of a replaced image (CSS Images 5 §object-view-box).
//!
//! The view box is an `inset()`, `xywh()` or `rect()` resolved against the image's natural
//! size; percentages are of the natural width and height. It becomes the element's natural
//! size, so the box is laid out as if the image were only that part, and the painter draws
//! only that part. The box records the view box as fractions of the natural size, which is
//! all the painter needs to place the whole image.

use super::{
    replaced::natural_size::oriented_natural_sides, table::BoxArea,
    text_style::specified_font_size_of, tree_build::builder::Builder,
};
use crate::style::{ComputedStyle, LayoutEnvironment};
use dui_core::source_model as sm;
use taffy::NodeId;

pub(super) const UNRESOLVED: &str = "imageCrop: the view box is not a proven rectangle";
pub(super) const OTHER_ELEMENT: &str =
    "imageCrop: only an img is cropped; videos, canvases and SVG drawings are laid out whole";

/// The view box of `element`'s image in its natural pixels, if it has one. `natural` is the
/// natural size before the crop.
pub(super) fn view_box(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    (width, height): (f64, f64),
) -> Option<Result<BoxArea, &'static str>> {
    let value = style.values.get(&sm::StyleProperty::ImageCrop)?;
    let shape = match value {
        sm::StyleValue::Keyword { value } if value == "none" => return None,
        sm::StyleValue::ClipShape { clips } if clips.len() == 1 => &clips[0].shape,
        _ => return Some(Err(UNRESOLVED)),
    };
    let font_size = specified_font_size_of(style, env, env.root_font_size);
    let length = |length: &sm::LengthSum, basis: f64| {
        crate::length_sum::px(length, env, font_size, basis).filter(|value| value.is_finite())
    };
    let area = match shape {
        sm::ClipShape::Inset(inset) => {
            let i = &inset.inset;
            let top = length(&i.top, height);
            let right = length(&i.right, width);
            let bottom = length(&i.bottom, height);
            let left = length(&i.left, width);
            top.zip(right)
                .zip(bottom)
                .zip(left)
                .map(|(((top, right), bottom), left)| BoxArea {
                    x: left,
                    y: top,
                    width: width - left - right,
                    height: height - top - bottom,
                })
        }
        sm::ClipShape::Xywh(xywh) => {
            let r = &xywh.xywh;
            length(&r.x, width)
                .zip(length(&r.y, height))
                .zip(length(&r.width, width).zip(length(&r.height, height)))
                .map(|((x, y), (width, height))| BoxArea {
                    x,
                    y,
                    width,
                    height,
                })
        }
        sm::ClipShape::Rect(rect) => {
            let r = &rect.rect;
            let edge = |edge: &sm::ClipShapeRectEdge, basis: f64, auto: f64| match edge {
                sm::ClipShapeRectEdge::Auto(_) => Some(auto),
                sm::ClipShapeRectEdge::Length(value) => length(value, basis),
            };
            let top = edge(&r.top, height, 0.0);
            let right = edge(&r.right, width, width);
            let bottom = edge(&r.bottom, height, height);
            let left = edge(&r.left, width, 0.0);
            top.zip(right)
                .zip(bottom)
                .zip(left)
                .map(|(((top, right), bottom), left)| BoxArea {
                    x: left,
                    y: top,
                    width: right.max(left) - left,
                    height: bottom.max(top) - top,
                })
        }
        sm::ClipShape::Box(_)
        | sm::ClipShape::Circle(_)
        | sm::ClipShape::Ellipse(_)
        | sm::ClipShape::Polygon(_)
        | sm::ClipShape::Path(_)
        | sm::ClipShape::BoxPath(_)
        | sm::ClipShape::Ray(_) => None,
    };
    match area {
        // Chrome 159 ignores an empty view box: `inset(1em 0 0 0)` on a 10px tall image
        // shows the whole image.
        Some(area) if area.width <= 0.0 || area.height <= 0.0 => None,
        Some(area) => Some(Ok(area)),
        None => Some(Err(UNRESOLVED)),
    }
}

/// The view box as fractions of the natural size, for the painter.
pub(super) fn fractions(area: BoxArea, (width, height): (f64, f64)) -> BoxArea {
    BoxArea {
        x: area.x / width,
        y: area.y / height,
        width: area.width / width,
        height: area.height / height,
    }
}

/// The view box of the image `element` as fractions of its natural size, if it has one. A
/// view box that does not resolve is put in `unresolved`.
pub(super) fn of_image(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    unresolved: &mut Vec<String>,
) -> Option<BoxArea> {
    if element.tag != "img" {
        if view_box(style, env, (1.0, 1.0)).is_some() {
            unresolved.push(OTHER_ELEMENT.to_owned());
        }
        return None;
    }
    let (Some(width), Some(height)) = oriented_natural_sides(element, style) else {
        return None;
    };
    match view_box(style, env, (width, height))? {
        Ok(area) => Some(fractions(area, (width, height))),
        Err(reason) => {
            unresolved.push(reason.to_owned());
            None
        }
    }
}

impl Builder<'_> {
    /// Record the view box of the image `element` laid out as `node`.
    pub(super) fn record_image_view_box(
        &mut self,
        element: &sm::Element,
        style: &ComputedStyle,
        node: NodeId,
    ) {
        let env = self.env;
        let Some(record) = self.records.iter_mut().find(|record| record.taffy == node) else {
            return;
        };
        record.image_view_box = of_image(element, style, env, &mut record.unresolved);
        super::image_resolution::check(element, style, &mut record.unresolved);
    }
}
