//! `lineHeightMode` of a text whose toolkit measures its lines by the font (Compose
//! `LineHeightStyle.Mode`, developer.android.com/reference/kotlin/androidx/compose/ui/text/
//! style/LineHeightStyle.Mode; measured with layoutlib, Compose 1.14):
//!
//! - `fixed`: every line has the line height, by the metrics of the first line only. Where the
//!   font is taller, the first line keeps its whole ascent and the last its whole descent;
//! - `tight`: the same, but `textBoxTrim` takes that room away as well;
//! - `minimum`: a line height under the font's own does nothing. Taller text of a later line
//!   does not make its line taller;
//! - `per-line`: every line is as tall as its own content, and at least the line height.
//!
//! The height, the ascent, the descent and what the baseline moves by are whole pixels of the
//! screen, rounded up.

use super::{
    inline::line_box::InlineStrut,
    style_values::keyword,
    text_rules::{BoxTrim, Share},
};
use crate::{
    measure::{TextMeasurer, TextStyle},
    style::ComputedStyle,
};
use dui_core::source_model as sm;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Fixed,
    Tight,
    Minimum,
}

impl Mode {
    fn of(word: Option<&str>) -> Option<Self> {
        match word? {
            "fixed" => Some(Self::Fixed),
            "tight" => Some(Self::Tight),
            "minimum" => Some(Self::Minimum),
            _ => None,
        }
    }
}

fn word(style: &ComputedStyle) -> Option<&str> {
    keyword(&style.values, sm::StyleProperty::LineHeightMode)
}

/// The room above and below the baseline of the one line of a text field, for a font with these
/// metrics on a screen with `device` pixels to a unit. `mode` is a `lineHeightMode`, and
/// `share` the part of the extra height above the glyphs, `None` by their ascent. `None` when
/// the mode leaves the line to CSS.
pub fn field_line(
    mode: &str,
    share: Option<f64>,
    font: (f64, f64),
    height: f64,
    device: f64,
) -> Option<(f64, f64)> {
    let mode = Mode::of(Some(mode))?;
    let share = share.map_or(Share::Proportional, Share::Part);
    let font = ((font.0 * device).round(), (font.1 * device).round());
    let lines = lines(font, (height * device).ceil(), mode, share);
    Some((lines.ascent / device, lines.descent / device))
}

/// Notes the line height `normal` of an element's own font, in CSS pixels before zoom, where its
/// lines are never lower.
pub(super) fn record(style: &mut ComputedStyle, normal: Option<f64>) {
    style.font_state.least_line_height = normal.filter(|_| word(style) == Some("per-line"));
}

/// The line height of a text that keeps its font's own at least.
pub(super) fn at_least_normal(style: &ComputedStyle, height: f64, zoom: f64) -> f64 {
    style
        .font_state
        .least_line_height
        .map_or(height, |least| height.max(least * zoom))
}

/// The lines of a block: how far they reach above and below the baseline, and the edges of the
/// first and the last one that differ from that.
struct Lines {
    ascent: f64,
    descent: f64,
    /// The font's own edges, where the lines are lower than the font.
    whole: bool,
}

fn lines((ascent, descent): (f64, f64), height: f64, mode: Mode, share: Share) -> Lines {
    let extra = height - ascent - descent;
    if mode == Mode::Minimum && extra <= 0.0 {
        return Lines {
            ascent,
            descent,
            whole: false,
        };
    }
    let above = match share {
        Share::Half => 0.5,
        Share::Part(part) | Share::Whole(Some(part)) | Share::FromBottom(Some(part)) => part,
        Share::Proportional | Share::Whole(None) | Share::FromBottom(None) => {
            ascent / (ascent + descent)
        }
    };
    let under = extra * if extra > 0.0 { 1.0 - above } else { above };
    let descent = descent + under.ceil();
    Lines {
        ascent: height - descent,
        descent,
        whole: extra < 0.0,
    }
}

/// Gives the strut of a block the lines of its mode.
pub(super) fn apply(
    strut: &mut InlineStrut,
    style: &ComputedStyle,
    text: &TextStyle,
    share: Share,
    measurer: &mut dyn TextMeasurer,
) {
    let Some(mode) = Mode::of(word(style)) else {
        return;
    };
    let Some(height) = text.line_height else {
        return;
    };
    let natural = TextStyle {
        line_height: None,
        ..text.clone()
    };
    let Some(font) = measurer.first_available_font_metrics(&natural) else {
        return;
    };
    if font.0 + font.1 <= 0.0 {
        return;
    }
    let device = Some(measurer.device_scale())
        .filter(|device| device.is_finite() && *device > 0.0)
        .unwrap_or(1.0);
    let font = ((font.0 * device).round(), (font.1 * device).round());
    let lines = lines(font, (height * device).ceil(), mode, share);
    strut.exact = true;
    strut.ascent = lines.ascent / device;
    strut.descent = lines.descent / device;
    let trim = &mut strut.trim;
    let edge = |trimmed: Option<f64>, own: f64| {
        let own = own / device;
        match trimmed {
            Some(_) if lines.whole && mode == Mode::Tight => None,
            Some(_) => Some(own),
            None => lines.whole.then_some(own),
        }
    };
    *trim = BoxTrim {
        start: edge(trim.start, font.0),
        end: edge(trim.end, font.1),
        ..*trim
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    const FONT: (f64, f64) = (30.0, 8.0);

    fn split(height: f64, mode: Mode, share: Share) -> (f64, f64, bool) {
        let lines = lines(FONT, height, mode, share);
        (lines.ascent, lines.descent, lines.whole)
    }

    #[test]
    fn room_over_the_font_is_shared_and_rounded_towards_the_descent() {
        assert_eq!(
            split(45.0, Mode::Fixed, Share::Part(0.5)),
            (33.0, 12.0, false)
        );
        assert_eq!(
            split(45.0, Mode::Tight, Share::Part(0.0)),
            (30.0, 15.0, false)
        );
        assert_eq!(
            split(48.0, Mode::Fixed, Share::Proportional),
            (37.0, 11.0, false)
        );
    }

    #[test]
    fn the_line_of_a_field_counts_in_pixels_of_the_screen() {
        // 20 dp of Roboto in a line of 26 dp, at two pixels to a dp.
        let line = field_line("fixed", Some(0.5), (18.55, 4.88), 26.0, 2.0);
        assert_eq!(line, Some((19.5, 6.5)));
        assert_eq!(
            field_line("auto", Some(0.5), (18.55, 4.88), 26.0, 2.0),
            None
        );
    }

    #[test]
    fn a_line_lower_than_its_font_is_cut_on_both_sides() {
        assert_eq!(
            split(28.0, Mode::Fixed, Share::Part(0.5)),
            (25.0, 3.0, true)
        );
    }

    #[test]
    fn a_minimum_under_the_font_does_nothing() {
        assert_eq!(
            split(28.0, Mode::Minimum, Share::Part(0.5)),
            (30.0, 8.0, false)
        );
        assert_eq!(
            split(48.0, Mode::Minimum, Share::Part(0.5)),
            (35.0, 13.0, false)
        );
    }
}
