//! The text cursor of the field that has the focus.
//!
//! `caretColor` and `caretShape` are CSS UI 4 §5.3 and §5.4. A field that got the focus with the
//! page has its cursor before its text. Its height is the ascent and the descent of the font in
//! whole pixels, and `zoom` does not make it wider (measured in Chrome).

use super::{
    controls::control_part_color,
    painter::SharedPainter,
    style_values::{Values, keyword, length_px_value, number, with_opacity},
};
use crate::{hsla, literal_prop};
use dui_layout::controls::{InputKind, input_kind};
use gpui::{Bounds, Corners, Window, point, px, size};
use serde_json::Value;

/// The line the cursor stands in, in painted pixels.
#[derive(Clone, Copy, Debug)]
pub(super) struct CaretLine {
    /// Where the text starts: its left end, or its right end when it runs to the left.
    pub start: f64,
    /// The field starts here: a cursor around its place is cut off before it.
    pub from: f64,
    /// The place of the cursor in a field ends here.
    pub limit: f64,
    pub top: f64,
    pub height: f64,
    /// The advance of the character after the cursor.
    pub character: f64,
    /// The middle of the line, where a cursor of its own height stands.
    pub middle: f64,
}

struct Caret {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Whether the element is a text field that has the focus when the page is shown.
pub(super) fn shows(entry: &Value) -> bool {
    let kind = literal_prop(entry, "type");
    let field = match entry.get("tag").and_then(Value::as_str) {
        Some("textarea") => true,
        Some("input") => matches!(
            input_kind(kind.as_ref().and_then(Value::as_str)),
            InputKind::Text | InputKind::Search | InputKind::Number
        ),
        Some(_) | None => false,
    };
    field && literal_prop(entry, "data-dui-control-focused").is_some()
}

/// Whether the cursor is painted before the text. One as large as a character stands under it
/// unless `caretLayer` says otherwise (Flutter `paintCursorAboveText`).
pub(super) fn is_under_text(values: &Values) -> bool {
    match keyword(values, "caretLayer") {
        Some("above-text") => false,
        Some("below-text") => true,
        _ => keyword(values, "caretShape") == Some("block"),
    }
}

/// Whether a style moves the cursor away from its place before the text.
pub(super) fn is_moved(values: &Values) -> bool {
    ["caretOffsetX", "caretOffsetY"]
        .iter()
        .any(|name| length_px_value(values, name).is_some_and(|by| by != 0.0))
}

/// What a style says about the size of the cursor.
#[derive(Clone, Copy, Debug, Default)]
struct OwnSize {
    width: Option<f64>,
    height: Option<f64>,
    /// The width as a part of the height (GTK `gtk-cursor-aspect-ratio`).
    ratio: Option<f64>,
}

impl OwnSize {
    /// Center first, then snap only the top of an explicitly sized bar.
    /// Use the physical paint surface, as for text baselines. The density
    /// used for measuring advances can differ from the output resolution.
    fn paint_top(self, shape: Option<&str>, top: f64, device: f32) -> f64 {
        if self.height.is_some() && self.ratio.is_none() && matches!(shape, None | Some("bar")) {
            f64::from(super::glyph_baseline::on_device_row(top as f32, device))
        } else {
            top
        }
    }
}

fn caret(line: CaretLine, shape: Option<&str>, own: OwnSize, pixel: f64) -> Caret {
    let wide = matches!(shape, Some("block" | "underscore"));
    let bottom = line.top + line.height;
    let height = own.height.unwrap_or(match shape {
        Some("underscore") => pixel,
        _ => line.height,
    });
    if let (Some(ratio), None, false) = (own.ratio, own.width, wide) {
        return in_proportion(line, height, own.height.is_some(), ratio, pixel);
    }
    let width = own
        .width
        .unwrap_or(if wide { line.character } else { pixel });
    Caret {
        x: line.start.min(line.limit - width),
        y: match shape {
            Some("underscore") => bottom - height,
            _ if own.height.is_some() => line.middle - height / 2.0,
            _ => line.top,
        },
        width,
        height,
    }
}

/// A cursor whose width is a part of its height: both are whole points, rounded up,
/// and half of the width, rounded down, stands before the place of the cursor (measured in GTK).
fn in_proportion(line: CaretLine, height: f64, own_height: bool, ratio: f64, pixel: f64) -> Caret {
    let points = (height / pixel - 1e-6).ceil();
    let width = (points * ratio - 1e-6).ceil().max(1.0);
    let left = line.start - (width / 2.0).floor() * pixel;
    let x = left.max(line.from).min(line.limit - pixel);
    let height = points * pixel;
    Caret {
        x,
        y: if own_height {
            line.middle - height / 2.0
        } else {
            line.top
        },
        width: left + width * pixel - x,
        height,
    }
}

impl SharedPainter<'_> {
    pub(super) fn paint_caret(
        &self,
        opacity: f32,
        values: &Values,
        line: CaretLine,
        window: &mut Window,
    ) {
        let own = |name| length_px_value(values, name).map(f64::from);
        let shape = keyword(values, "caretShape");
        let size_of_bar = OwnSize {
            width: own("caretWidth"),
            height: own("caretHeight"),
            ratio: number(values, "caretAspectRatio"),
        };
        let caret = caret(line, shape, size_of_bar, f64::from(self.scale));
        let top = size_of_bar.paint_top(shape, caret.y, window.scale_factor());
        // Without a color of its own a block has half the color of the text, which stays
        // readable on it.
        let (color, strength) = match control_part_color(values, "caretColor") {
            Some(color) => (color, 1.0),
            None => (
                super::style_values::color_value(values, "color").unwrap_or(0x000000ff),
                if is_under_text(values) { 0.5 } else { 1.0 },
            ),
        };
        let area = Bounds {
            origin: point(
                px((caret.x + own("caretOffsetX").unwrap_or(0.0)) as f32),
                px((top + own("caretOffsetY").unwrap_or(0.0)) as f32),
            ),
            size: size(px(caret.width as f32), px(caret.height as f32)),
        };
        let radius = own("caretCornerRadius")
            .unwrap_or(0.0)
            .min(caret.width / 2.0);
        let ink = with_opacity(hsla(color), opacity * strength);
        crate::transform::fill_rect(window, area, Corners::all(px(radius as f32)), ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_has_the_shape_and_place_of_chrome() {
        // `<input autofocus>` in 13.33px Arial at 8,8, and with `caret-shape` before a `w`.
        let line = CaretLine {
            start: 12.0,
            from: 12.0,
            limit: 157.0,
            top: 11.0,
            height: 15.0,
            character: 9.63,
            middle: 19.0,
        };
        let shape = |shape| {
            let caret = caret(line, shape, OwnSize::default(), 1.0);
            (caret.x, caret.y, caret.width, caret.height)
        };
        assert_eq!(shape(None), (12.0, 11.0, 1.0, 15.0));
        assert_eq!(shape(Some("bar")), (12.0, 11.0, 1.0, 15.0));
        assert_eq!(shape(Some("block")), (12.0, 11.0, 9.63, 15.0));
        assert_eq!(shape(Some("underscore")), (12.0, 25.0, 9.63, 1.0));
        // At the end of an empty field the cursor stays inside.
        let end = CaretLine {
            start: 157.0,
            ..line
        };
        assert_eq!(caret(end, None, OwnSize::default(), 1.0).x, 156.0);
        // Flutter `cursorWidth` and `cursorHeight`.
        let size = |width, height, ratio| OwnSize {
            width,
            height,
            ratio,
        };
        let own = caret(line, None, size(Some(2.0), Some(11.0), None), 1.0);
        assert_eq!((own.y, own.width, own.height), (13.5, 2.0, 11.0));
        // GTK `gtk-cursor-aspect-ratio`.
        let inside = CaretLine { from: 4.0, ..line };
        let across = |line, ratio| {
            let caret = caret(line, None, size(None, None, Some(ratio)), 1.0);
            (caret.x, caret.width)
        };
        assert_eq!(across(inside, 0.04), (12.0, 1.0));
        assert_eq!(across(inside, 0.2), (11.0, 3.0));
        // At the start of the field the part before the text is cut off.
        assert_eq!(across(line, 0.2), (12.0, 2.0));
        // The pictures of GTK 4.24.1 for a line of 17.75px.
        let line = CaretLine {
            height: 17.75,
            ..inside
        };
        assert_eq!(
            [0.04, 0.2, 0.5].map(|ratio| across(line, ratio)),
            [(12.0, 1.0), (10.0, 4.0), (8.0, 9.0)]
        );
    }

    #[test]
    fn a_centered_bar_starts_on_a_row_of_the_target_screen() {
        // EditableText 3.50.4, 30 dp line and a 13 dp bar. Its upper edge
        // is halfway between two rows only at 1x. Keep the chosen height.
        let own = OwnSize {
            width: Some(7.0),
            height: Some(13.0),
            ratio: None,
        };
        assert_eq!(own.paint_top(None, 8.5, 1.0), 9.0);
        assert_eq!(own.paint_top(None, 8.5, 2.0), 8.5);
        assert_eq!(own.paint_top(None, 9.0, 1.0), 9.0);
        assert_eq!(own.paint_top(None, 8.25, 1.0), 8.0);
        assert_eq!(own.paint_top(None, 8.25, 2.0), 8.5);
        assert_eq!(own.paint_top(None, 8.5, 0.0), 8.5);
        assert_eq!(own.paint_top(Some("underscore"), 8.5, 1.0), 8.5);
        let normal = OwnSize::default();
        assert_eq!(normal.paint_top(None, 8.5, 1.0), 8.5);
        let ratio = OwnSize {
            ratio: Some(0.2),
            ..own
        };
        assert_eq!(ratio.paint_top(None, 8.5, 1.0), 8.5);
    }

    #[test]
    fn a_style_puts_the_cursor_over_or_under_the_text() {
        let under = |words: &[(&str, &str)]| {
            let word = |(name, value): &(&str, &str)| {
                let value = crate::RValue::Keyword((*value).to_owned());
                ((*name).to_owned(), value)
            };
            is_under_text(&words.iter().map(word).collect())
        };
        assert!(!under(&[]) && under(&[("caretShape", "block")]));
        assert!(under(&[("caretLayer", "below-text")]));
        assert!(!under(&[
            ("caretShape", "block"),
            ("caretLayer", "above-text")
        ]));
    }
}
