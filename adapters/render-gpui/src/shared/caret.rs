//! The text cursor of the field that has the focus.
//!
//! `caretColor` and `caretShape` are CSS UI 4 §5.3 and §5.4. A field that got the focus with the
//! page has its cursor before its text. Its height is the ascent and the descent of the font in
//! whole pixels, and `zoom` does not make it wider (measured in Chrome).

use super::{
    controls::control_part_color,
    painter::SharedPainter,
    style_values::{Values, keyword, length_px_value, with_opacity},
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
    /// The place of the cursor in a field ends here.
    pub limit: f64,
    pub top: f64,
    pub height: f64,
    /// The advance of the character after the cursor.
    pub character: f64,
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

/// A cursor as large as a character stands under it.
pub(super) fn is_under_text(values: &Values) -> bool {
    keyword(values, "caretShape") == Some("block")
}

fn caret(
    line: CaretLine,
    shape: Option<&str>,
    own: (Option<f64>, Option<f64>),
    pixel: f64,
) -> Caret {
    let (width, height) = own;
    let wide = matches!(shape, Some("block" | "underscore"));
    let width = width.unwrap_or(if wide { line.character } else { pixel });
    let bottom = line.top + line.height;
    let height = height.unwrap_or(match shape {
        Some("underscore") => pixel,
        _ => line.height,
    });
    Caret {
        x: line.start.min(line.limit - width),
        y: match shape {
            Some("underscore") => bottom - height,
            _ => line.top + (line.height - height) / 2.0,
        },
        width,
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
        let caret = caret(
            line,
            keyword(values, "caretShape"),
            (own("caretWidth"), own("caretHeight")),
            f64::from(self.scale),
        );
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
            origin: point(px(caret.x as f32), px(caret.y as f32)),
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
            limit: 157.0,
            top: 11.0,
            height: 15.0,
            character: 9.63,
        };
        let shape = |shape| {
            let caret = caret(line, shape, (None, None), 1.0);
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
        assert_eq!(caret(end, None, (None, None), 1.0).x, 156.0);
        // Flutter `cursorWidth` and `cursorHeight`.
        let own = caret(line, None, (Some(2.0), Some(11.0)), 1.0);
        assert_eq!((own.y, own.width, own.height), (13.0, 2.0, 11.0));
    }
}
