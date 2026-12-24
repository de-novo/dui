//! `pixelSnapping`: how the edges of a box and its content meet the device pixels (WinUI
//! `UseLayoutRounding`, Qt `anchors.alignWhenCentered`). The value is inherited. dui-layout
//! marks each box with its value; only the painter knows the device scale, so it moves the
//! edges.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::BoxNode;

/// The computed `pixelSnapping` of a box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PixelSnapping {
    /// Drawn edges go to the nearest device pixel, and halves to the farther one.
    #[default]
    Auto,
    /// The box itself has its edges on whole device pixels, and its text with it.
    Round,
    /// As `Round`, but an edge halfway between two device pixels goes to the nearer one.
    RoundHalfDown,
    /// As `Auto`, but an edge halfway between two device pixels goes to the nearer one.
    HalfDown,
    /// As `Auto`, but a text starts at the whole point before its place, on both axes.
    TextPoint,
    /// As `TextPoint`, but across a text starts at the nearest whole point, and from halfway
    /// between two at the farther one.
    TextNearestPoint,
    /// As `Auto`, but a text starts at the next device pixel across and at the one before down.
    TextPixel,
    /// Edges stay between the device pixels and cover them in part.
    None,
}

impl PixelSnapping {
    pub(crate) fn of(value: Option<&str>) -> Self {
        match value {
            Some("round") => Self::Round,
            Some("round-half-down") => Self::RoundHalfDown,
            Some("half-down") => Self::HalfDown,
            Some("text-point") => Self::TextPoint,
            Some("text-nearest-point") => Self::TextNearestPoint,
            Some("text-pixel") => Self::TextPixel,
            Some("none") => Self::None,
            Some(_) | None => Self::Auto,
        }
    }

    /// Whether the platform places and sizes in whole points, as GTK does.
    pub(crate) fn whole_points(self) -> bool {
        matches!(self, Self::TextPoint | Self::TextNearestPoint)
    }

    /// Whether this is the painter's own rounding.
    pub fn is_auto(&self) -> bool {
        *self == Self::Auto
    }
}

/// Mark the boxes named in `values`.
pub(crate) fn mark(node: &mut BoxNode, values: &BTreeMap<String, PixelSnapping>) {
    if values.is_empty() {
        return;
    }
    node.pixel_snapping = values.get(&node.id).copied().unwrap_or_default();
    for child in &mut node.children {
        mark(child, values);
    }
}
