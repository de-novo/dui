//! Applies the zoom of an element to the environment its lengths resolve in.

use super::reasons::push_unresolved_once;
use crate::style::{ComputedStyle, LayoutEnvironment};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

pub(super) fn positive_zoom(zoom: f64) -> f64 {
    if zoom.is_finite() && zoom > 0.0 {
        zoom
    } else {
        1.0
    }
}

/// The element's own zoom factor, without any ancestor factor. `zoom` is not
/// inherited; the multiplicative chain is a used-value relation, not inheritance.
pub(super) fn local_zoom_factor(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
) -> (f64, Option<&'static str>) {
    match values.get(&sm::StyleProperty::Zoom) {
        None => (1.0, None),
        Some(sm::StyleValue::Number { value }) if value.is_finite() && *value >= 0.0 => {
            // CSS Viewport 1 §zoom: zero is not negative, but it has no meaningful
            // magnifier interpretation and is treated as `1` when converted.
            (if *value == 0.0 { 1.0 } else { *value }, None)
        }
        Some(sm::StyleValue::Keyword { value }) if value == "initial" || value == "unset" => {
            (1.0, None)
        }
        Some(sm::StyleValue::Number { .. }) => {
            (1.0, Some("zoom: negative zoom factors are illegal"))
        }
        Some(_) => (1.0, Some("zoom: computed factor is not proven")),
    }
}

/// CSS Viewport 1 §zoom: each element's used zoom is the product of its own
/// factor and every flat-tree ancestor factor. Invalid or unresolved factors keep
/// the initial factor for the approximate box while their evidence stays unproven.
pub(super) fn apply_element_zoom(
    style: &mut ComputedStyle,
    env: LayoutEnvironment,
) -> LayoutEnvironment {
    let (local, reason) = local_zoom_factor(&style.values);
    if let Some(reason) = reason {
        push_unresolved_once(&mut style.unresolved, reason);
    }
    let mut out = env;
    out.zoom *= local;
    if !out.zoom.is_finite() || out.zoom <= 0.0 {
        push_unresolved_once(
            &mut style.unresolved,
            "zoom: effective factor is not finite",
        );
        out.zoom = 1.0;
    }
    out
}

/// Convert a used length in the element's zoomed coordinate space back to the
/// computed pixel value that produces the same used length when zoom is applied.
pub(super) fn unzoomed_used_length(px: f64, zoom: f64) -> f64 {
    px / positive_zoom(zoom)
}
