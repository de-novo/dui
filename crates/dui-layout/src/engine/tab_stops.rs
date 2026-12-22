//! Explicit tab stops (`tabStops`), as a native text system's paragraph style lists them.
//!
//! A preserved tab advances to the first stop past the position where it starts; past the
//! last stop it advances by `tabSize`. Positions count from the start of the line box, as
//! the tab origin of CSS Text 3 §4.1.2 does. Only stops whose text starts at the stop are
//! laid out. A list with another alignment is reported as pending by the source model and
//! leaves every tab on the `tabSize` interval.

use crate::style::ComputedStyle;
use dui_core::source_model as sm;

/// The positions of the start-aligned stops the style sets, in increasing order. Empty when
/// the style sets none or sets one that is not laid out.
pub(super) fn positions(computed: &ComputedStyle) -> Vec<f64> {
    let Some(sm::StyleValue::Keyword { value }) = computed.values.get(&sm::StyleProperty::TabStops)
    else {
        return Vec::new();
    };
    let stops = sm::parse_tab_stops(value).unwrap_or_default();
    if stops
        .iter()
        .any(|stop| stop.alignment != sm::TabAlignment::Start)
    {
        return Vec::new();
    }
    stops.iter().map(|stop| stop.position).collect()
}

/// The advance from `x` to the first stop past it, if there is one.
pub(super) fn advance_to_next(positions: &[f64], x: f64) -> Option<f64> {
    positions
        .iter()
        .find(|position| **position > x)
        .map(|position| position - x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_goes_to_the_first_stop_past_it() {
        let stops = [28.0, 120.0];
        assert_eq!(advance_to_next(&stops, 0.0), Some(28.0));
        assert_eq!(advance_to_next(&stops, 28.0), Some(92.0));
        assert_eq!(advance_to_next(&stops, 119.5), Some(0.5));
        assert_eq!(advance_to_next(&stops, 120.0), None);
    }
}
