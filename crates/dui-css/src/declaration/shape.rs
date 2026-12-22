//! Clip shapes, wrap shapes and other shape properties.

use dui_core::source_model::{StyleProperty as P, StyleValue as V};

pub(super) fn declaration(name: &str, raw: &str) -> Option<(P, Option<V>)> {
    Some(match name {
        "clip-path" => (P::ClipShape, crate::clip::clip_path_value(raw)),
        "clip" => (P::ClipShape, crate::clip::legacy_clip_value(raw)),
        "shape-outside" => (P::WrapShape, crate::wrap_shape::value(raw)),
        "object-view-box" => (P::ImageCrop, crate::image_crop::value(raw)),
        "border-shape" => (P::BoxShape, crate::box_shape::value(raw)),
        _ => return None,
    })
}
