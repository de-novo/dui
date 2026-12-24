//! Explicit tab stops (`tabStops`), as a native text system's paragraph style lists them.
//!
//! A preserved tab advances to the first stop past the position where it starts; past the
//! last stop it advances by `tabSize`. Positions count from the start of the line box, as
//! the tab origin of CSS Text 3 §4.1.2 does.
//!
//! The text up to the next tab or the end of the line starts at a `start` stop, ends at an
//! `end` stop and has its middle at a `center` stop. At a `decimal` stop its first point has
//! its middle there; a text without a point ends there. A text too long for the room before
//! the stop starts right where the tab does, and its trailing spaces count. Measured with
//! TextKit on macOS 26 (`NSTextTab`, 32 lines). `NSLayoutManager` alone lets the point start
//! at the stop; strings, labels and TextKit 2 center it.

use super::inline::items::{InlineSegment, InlineToken};
use crate::{measure::TextMeasurer, style::ComputedStyle};
use dui_core::source_model::{self as sm, TabAlignment, TabStopSpec};
use std::sync::Arc;

/// The stops the style sets, in increasing order.
pub(super) fn stops(computed: &ComputedStyle) -> Vec<TabStopSpec> {
    match computed.values.get(&sm::StyleProperty::TabStops) {
        Some(sm::StyleValue::Keyword { value }) => sm::parse_tab_stops(value).unwrap_or_default(),
        Some(_) | None => Vec::new(),
    }
}

/// The text between a tab and the next one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Column {
    width: f64,
    /// The part of `width` up to the middle of the first point.
    whole: f64,
}

impl Column {
    /// How much of the text lies before the stop.
    fn before(self, alignment: TabAlignment) -> f64 {
        match alignment {
            TabAlignment::Start => 0.0,
            TabAlignment::Center => self.width / 2.0,
            TabAlignment::End => self.width,
            TabAlignment::Decimal => self.whole,
        }
    }
}

/// The advance of a tab at `x` with `column` after it, if a stop lies past it.
pub(super) fn advance_to_next(stops: &[TabStopSpec], x: f64, column: Column) -> Option<f64> {
    stops
        .iter()
        .find(|stop| stop.position > x)
        .map(|stop| (stop.position - x - column.before(stop.alignment)).max(0.0))
}

/// The width of `segment` up to the middle of its first point, if it has one.
fn before_point(segment: &InlineSegment, measurer: &mut dyn TextMeasurer) -> Option<f64> {
    let (whole, _) = segment.text.split_once('.')?;
    let mut width = |text: &str| measurer.measure(text, &segment.style, None).width;
    Some(width(whole) + width(".") / 2.0)
}

fn column_of(tokens: &[InlineToken], measurer: &mut dyn TextMeasurer) -> Column {
    let mut width = 0.0;
    let mut whole = None;
    let ends = |token: &&InlineToken| token.tab.is_none() && !token.hard_break;
    for token in tokens.iter().take_while(ends) {
        for segment in &token.segments {
            whole = whole.or_else(|| before_point(segment, measurer).map(|part| width + part));
            width += segment.width;
        }
    }
    Column {
        width,
        whole: whole.unwrap_or(width),
    }
}

/// Tells each tab that has a stop of another alignment than `start` what follows it.
pub(super) fn read_columns(tokens: &mut [InlineToken], measurer: &mut dyn TextMeasurer) {
    for index in 0..tokens.len() {
        let Some(tab) = tokens[index].tab.as_ref().filter(|tab| tab.is_aligned()) else {
            continue;
        };
        let mut tab = (**tab).clone();
        tab.set_column(column_of(&tokens[index + 1..], measurer));
        tokens[index].tab = Some(Arc::new(tab));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(alignment: TabAlignment, positions: &[f64]) -> Vec<TabStopSpec> {
        let stop = |position: &f64| TabStopSpec {
            alignment,
            position: *position,
        };
        positions.iter().map(stop).collect()
    }

    #[test]
    fn a_tab_goes_to_the_first_stop_past_it() {
        let stops = at(TabAlignment::Start, &[28.0, 120.0]);
        let advance = |x| advance_to_next(&stops, x, Column::default());
        assert_eq!(advance(0.0), Some(28.0));
        assert_eq!(advance(28.0), Some(92.0));
        assert_eq!(advance(119.5), Some(0.5));
        assert_eq!(advance(120.0), None);
    }

    #[test]
    fn a_column_lies_about_its_stop_or_right_after_the_text_before() {
        let column = Column {
            width: 34.0,
            whole: 20.0,
        };
        let place = |alignment, x| advance_to_next(&at(alignment, &[90.0]), x, column);
        assert_eq!(place(TabAlignment::Center, 9.0), Some(64.0));
        assert_eq!(place(TabAlignment::End, 9.0), Some(47.0));
        assert_eq!(place(TabAlignment::Decimal, 9.0), Some(61.0));
        assert_eq!(place(TabAlignment::End, 73.0), Some(0.0));
    }
}
