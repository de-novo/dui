//! Helpers of the painter tests.

use gpui::{Bounds, Pixels, point, px, size};
use std::collections::BTreeMap;

pub(super) fn rect(width: f32, height: f32) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(0.0), px(0.0)),
        size: size(px(width), px(height)),
    }
}

pub(super) fn values_with_radius(value: crate::LengthValue) -> BTreeMap<String, crate::RValue> {
    BTreeMap::from([("borderRadius".to_owned(), crate::RValue::Length(value))])
}
