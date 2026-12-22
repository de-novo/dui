//! Boxes in the top layer (CSS Position 4 §3.2): open popovers and modal dialogs, marked
//! `topLayer: auto` by the user-agent sheet. They are painted after the document, outside the
//! groups, clips and opacity of their ancestors; Chrome 159 paints a shown popover inside an
//! `opacity: 0` wrapper fully opaque.

use std::collections::BTreeMap;

use crate::RValue;

/// Whether computed style values put the box in the top layer.
pub(crate) fn is_top_layer(values: &BTreeMap<String, RValue>) -> bool {
    matches!(values.get("topLayer"), Some(RValue::Keyword(keyword)) if keyword == "auto")
}

/// The opacity a box inherits from its ancestors: none in the top layer.
pub(crate) fn inherited_opacity(values: &BTreeMap<String, RValue>, parent: f32) -> f32 {
    if is_top_layer(values) { 1.0 } else { parent }
}
