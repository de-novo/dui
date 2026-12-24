//! The size of a symbol list marker and its gap to the content of the item
//! (`listMarkerSize`, `listMarkerGap`), as a bullet of a native text list sets them.
//!
//! The symbol markers `disc`, `circle` and `square` are one shape in a box with a padding
//! of one pixel on each side. `listMarkerSize` is the side of the shape, which then has no
//! padding and stands in the middle of its line (Compose `Bullet`). `listMarkerGap` is the room between the marker box and
//! the content: for an outside marker the distance from the box to the start of the first
//! line, for an inside one the advance after the box. `auto` keeps the geometry the shared
//! layout gives the marker (CSS Lists 3 with Chrome's measured shape).

use super::list_marker::PreparedListMarker;
use crate::style::{ComputedStyle, LayoutEnvironment, value_length_px};
use dui_core::source_model as sm;

/// A gap or size given to a marker that is text or an image, not a symbol.
pub(super) const NOT_A_SYMBOL: &str =
    "listMarkerSize and listMarkerGap apply to symbol markers; this marker is text or an image";

/// Sets the shape and gap the item's style gives its marker. A reason when they are set on
/// a marker they do not apply to.
pub(super) fn apply(
    marker: &mut PreparedListMarker,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<&'static str> {
    let length = |property| {
        style
            .values
            .get(&property)
            .filter(|value| !matches!(value, sm::StyleValue::Keyword { value } if value == "auto"))
            .and_then(|value| value_length_px(value, env, font_size, 0.0))
            .filter(|length| length.is_finite() && *length >= 0.0)
    };
    let size = length(sm::StyleProperty::ListMarkerSize);
    let gap = length(sm::StyleProperty::ListMarkerGap);
    if size.is_none() && gap.is_none() {
        return None;
    }
    let Some(symbol) = marker
        .symbol
        .as_mut()
        .filter(|symbol| matches!(symbol.kind.as_str(), "disc" | "circle" | "square"))
    else {
        return Some(NOT_A_SYMBOL);
    };
    if let Some(size) = size {
        let middle = (marker.line_ascent + marker.line_descent) / 2.0;
        (symbol.x, symbol.y) = (0.0, middle - size / 2.0);
        (symbol.width, symbol.height) = (size, size);
        marker.width = size;
    }
    // The end margin is the gap. An outside marker takes no room in the line: its start
    // margin puts its box the gap before the content.
    let gap = gap.unwrap_or(marker.margin_end);
    marker.margin_end = gap;
    if marker.outside {
        marker.margin_start = -(marker.width + gap);
    }
    None
}
