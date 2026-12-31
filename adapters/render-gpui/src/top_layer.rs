//! Boxes in the top layer: open popovers and modal dialogs (`topLayer: auto`, CSS Position 4
//! §3.2, set by the user-agent sheet), and elements that move over the screen from one place
//! to another (`painted`), which keep their place in the layout. Both are painted after the
//! document, outside the groups, clips and opacity of their ancestors; Chrome 159 paints a
//! shown popover inside an `opacity: 0` wrapper fully opaque, and so does Compose an element
//! in the overlay of a shared transition. A box with `topLayerScope: painted` takes the place
//! of the document for the `painted` ones inside it: they are painted at its end, within its
//! own clip, opacity and effects.

use std::collections::BTreeMap;

use crate::RValue;

/// How a box got into the top layer.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum TopLayer {
    /// It only is painted there, below the boxes that opened: `zIndex` orders these.
    Painted,
    /// It opened there: such boxes lie in the order of the tree.
    Opened,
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

/// Whether the `painted` boxes inside a box with these values are painted at its end.
pub(crate) fn holds_painted(values: &BTreeMap<String, RValue>) -> bool {
    matches!(values.get("topLayerScope"), Some(RValue::Keyword(scope)) if scope == "painted")
}

/// The opacity that boxes get from those around them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Opacity {
    pub parent: f32,
    /// That of the box at whose end `painted` boxes are painted.
    pub scope: f32,
}

impl Opacity {
    pub(crate) const FULL: Self = Self {
        parent: 1.0,
        scope: 1.0,
    };

    /// What reaches a box with these values.
    pub(crate) fn reaching(self, values: &BTreeMap<String, RValue>) -> f32 {
        match TopLayer::of(values) {
            Some(TopLayer::Opened) => 1.0,
            Some(TopLayer::Painted) => self.scope,
            None => self.parent,
        }
    }

    /// What the children of such a box get, which has the opacity `own` itself.
    pub(crate) fn inside(self, values: &BTreeMap<String, RValue>, own: f32) -> Self {
        let scope = if holds_painted(values) {
            own
        } else if TopLayer::of(values) == Some(TopLayer::Opened) {
            1.0
        } else {
            self.scope
        };
        Self { parent: own, scope }
    }
}
