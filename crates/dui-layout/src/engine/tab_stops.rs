//! Explicit tab stops (`tabStops`), as a native text system's paragraph style lists them.
//!
//! A preserved tab advances to the first stop past the position where it starts; past the
//! last stop it advances by `tabSize`. Positions count from the start of the line box, as
//! the tab origin of CSS Text 3 §4.1.2 does. The text up to the next tab or line break starts
//! or ends at the stop, has its middle there, or its decimal point. Where there is no room for
//! that before the stop, the text starts where the tab does.

use super::inline::items::InlineToken;
use crate::{measure::TextMeasurer, style::ComputedStyle};
use dui_core::source_model::{self as sm, TabAlignment, TabStopSpec};

/// The stops the style sets, in increasing order.
pub(super) fn of(computed: &ComputedStyle) -> Vec<TabStopSpec> {
    let Some(sm::StyleValue::Keyword { value }) = computed.values.get(&sm::StyleProperty::TabStops)
    else {
        return Vec::new();
    };
    sm::parse_tab_stops(value).unwrap_or_default()
}

/// The text after a tab, up to the next tab or line break.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Following {
    width: f64,
    /// The width up to the middle of its first decimal point, or all of it without one
    /// (measured in GTK).
    whole_part: f64,
}

/// The advance from `x` that puts the text on the first stop past it, if there is one.
pub(super) fn advance_to_next(stops: &[TabStopSpec], x: f64, text: Following) -> Option<f64> {
    let stop = stops.iter().find(|stop| stop.position > x)?;
    let before = match stop.alignment {
        TabAlignment::Start => 0.0,
        TabAlignment::End => text.width,
        TabAlignment::Center => text.width / 2.0,
        TabAlignment::Decimal => text.whole_part,
    };
    Some((stop.position - x - before).max(0.0))
}

/// Tells every tab how wide the text after it is.
pub(super) fn measure_following(tokens: &mut [InlineToken], measurer: &mut dyn TextMeasurer) {
    let mut text = Following::default();
    for token in tokens.iter_mut().rev() {
        if token.hard_break {
            text = Following::default();
        } else if let Some(tab) = &mut token.tab {
            if tab.is_aligned() {
                std::sync::Arc::make_mut(tab).following = text;
            }
            text = Following::default();
        } else {
            text.whole_part = match before_point(token, measurer) {
                Some(width) => width,
                None => token.width + text.whole_part,
            };
            text.width += token.width;
        }
    }
}

/// The width of a token up to the middle of its first decimal point, if it has one.
fn before_point(token: &InlineToken, measurer: &mut dyn TextMeasurer) -> Option<f64> {
    let mut width = 0.0;
    for segment in &token.segments {
        if let Some((whole, _)) = segment.text.split_once('.') {
            let mut advance = |text: &str| measurer.measure(text, &segment.style, None).width;
            return Some(width + advance(whole) + advance(".") / 2.0);
        }
        width += segment.width;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_goes_to_the_first_stop_past_it() {
        let stops = sm::parse_tab_stops("start 28px, start 120px").unwrap_or_default();
        let next = |x| advance_to_next(&stops, x, Following::default());
        assert_eq!(next(0.0), Some(28.0));
        assert_eq!(next(28.0), Some(92.0));
        assert_eq!(next(119.5), Some(0.5));
        assert_eq!(next(120.0), None);
    }

    #[test]
    fn a_text_stands_on_its_stop_by_the_alignment() {
        let text = Following {
            width: 30.0,
            whole_part: 8.0,
        };
        let advance = |stop: &str, x| {
            let stops = sm::parse_tab_stops(stop).unwrap_or_default();
            advance_to_next(&stops, x, text)
        };
        assert_eq!(advance("end 100px", 10.0), Some(60.0));
        assert_eq!(advance("center 100px", 10.0), Some(75.0));
        assert_eq!(advance("decimal 100px", 10.0), Some(82.0));
        // Without the room for it the text starts where the tab does.
        assert_eq!(advance("end 100px", 80.0), Some(0.0));
    }
}
