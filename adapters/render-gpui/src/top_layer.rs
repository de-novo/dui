//! Boxes in the top layer: open popovers and modal dialogs (`topLayer: auto`, CSS Position 4
//! §3.2, set by the user-agent sheet), and elements that move over the screen from one place
//! to another (`painted`), which keep their place in the layout. Both are painted after the
//! document, outside the groups, clips and opacity of their ancestors; Chrome 159 paints a
//! shown popover inside an `opacity: 0` wrapper fully opaque, and so does Compose an element
//! in the overlay of a shared transition.

use std::collections::BTreeMap;

use crate::RValue;

/// How a box got into the top layer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TopLayer {
    /// It opened there: such boxes lie in the order of the tree.
    Opened,
    /// It only is painted there, below the boxes that opened: `zIndex` orders these.
    Painted,
}

impl TopLayer {
    pub(crate) fn of(values: &BTreeMap<String, RValue>) -> Option<Self> {
        let Some(RValue::Keyword(keyword)) = values.get("topLayer") else {
            return None;
        };
        match keyword.as_str() {
            "auto" => Some(Self::Opened),
            "painted" => Some(Self::Painted),
            _ => None,
        }
    }
}

/// The opacity a box inherits from its ancestors: none in the top layer.
pub(crate) fn inherited_opacity(values: &BTreeMap<String, RValue>, parent: f32) -> f32 {
    if TopLayer::of(values).is_some() {
        1.0
    } else {
        parent
    }
}
