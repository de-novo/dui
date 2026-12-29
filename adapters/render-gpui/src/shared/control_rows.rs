//! Where the only line of a control is in its box, measured in Chrome 161 with Arial and Inter.

use super::{
    control_text::Setting,
    native_controls::{self, Kind},
    style_values::{Values, keyword},
};
use dui_layout::controls::InputKind;
use gpui::Window;
use serde_json::Value;

/// Which line a control sets its text in.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Line {
    /// The `line-height` of the control.
    Own,
    /// `line-height: normal`.
    Normal,
    /// The ascent and the descent of the font.
    Option,
    /// The line of a single-line text field, which depends on both font size and room.
    Field,
}

impl Line {
    fn of(kind: Option<Kind>, web: bool, plain: bool, native: bool) -> Self {
        match kind {
            // A menu with the look of the page is set as any other text.
            Some(Kind::Menu) if web && plain => Self::Own,
            Some(Kind::Menu) => Self::Option,
            Some(Kind::Input(InputKind::Button)) if web && !native => Self::Own,
            Some(Kind::Input(InputKind::Button)) => Self::Normal,
            Some(Kind::Input(InputKind::Text | InputKind::Search | InputKind::Number)) if web => {
                Self::Field
            }
            Some(Kind::Button | Kind::Field | Kind::List | Kind::Input(_)) | None => Self::Own,
        }
    }
}

/// Chrome compares whole layout pixels of the line with the rounded font size and
/// the available space. Undo the card scale before either comparison.
fn is_normal(room: f64, own: f64, size: f64, scale: f64) -> bool {
    // Restore the precision of the projected lengths before taking whole pixels.
    let css = |value: f64| (value / scale) as f32;
    let whole = css(own).floor();
    css(room) > whole || whole <= css(size).round()
}

/// Space above the font, shared with ordinary inline text on the web.
pub(super) fn leading(web: bool, ascent: f64, descent: f64, height: f64) -> f64 {
    if web {
        dui_layout::inline_leading_metrics(ascent, descent, height).0 - ascent
    } else {
        ((height - ascent - descent) / 2.0).floor()
    }
}

/// How far under the top of the room a line of `height` starts. A line higher than the room
/// starts at its top in a menu and a button, and is in the middle of a field.
fn start(line: Line, web: bool, room: f64, height: f64, scale: f64) -> f64 {
    if !web {
        return ((room - height) / 2.0).floor();
    }
    // Chrome takes whole layout units of the box but rounds the line to the nearest
    // unit. Halve the difference toward zero, then snap only the final baseline.
    let unit = scale / 64.0;
    let spare = f64::from(((room / unit) as f32).floor()) - (height / unit).round();
    let half = (spare / 2.0).trunc() * unit;
    match line {
        Line::Field => half,
        Line::Own | Line::Normal | Line::Option => half.max(0.0),
    }
}

/// The setting of the only line of a control in `room`, and where the line starts in it.
pub(super) fn only_line(
    entry: &Value,
    values: &Values,
    (window, web): (&Window, bool),
    room: f64,
    scale: f64,
) -> (Setting, f64) {
    let plain = keyword(values, "appearance") == Some("none");
    let native = native_controls::native(entry, values);
    let line = Line::of(native_controls::kind(entry), web, plain, native);
    let style = super::text_font::style_of(values);
    let normal = || Setting::normal(window, web, style.clone(), scale);
    let own = || Setting::new(window, web, style.clone(), scale).by_mode(values, window);
    let setting = match line {
        Line::Own => own(),
        Line::Normal => normal(),
        Line::Option => Setting::option(window, web, style, scale),
        Line::Field => {
            let own = own();
            if is_normal(room, own.line_height, style.font.size, scale) {
                normal()
            } else {
                own
            }
        }
    };
    let start = start(line, web, room, setting.line_height, scale);
    (setting, start)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The row of the baseline under the top of a box of `room`, for Arial of 15px: 14 above
    /// the baseline and 3 under it, with no gap.
    fn row(line: Line, room: f64, own: f64) -> f64 {
        let normal = match line {
            Line::Own => false,
            Line::Normal | Line::Option => true,
            Line::Field => is_normal(room, own, 15.0, 1.0),
        };
        let height = if normal { 17.0 } else { own };
        let leading = leading(true, 14.0, 3.0, height);
        let baseline = start(line, true, room, height, 1.0) + leading + 14.0;
        f64::from(super::super::glyph_baseline::row(baseline))
    }

    #[test]
    fn a_field_with_room_sets_its_line_as_a_normal_one() {
        let rows = |own, rooms: [f64; 5]| rooms.map(|room| row(Line::Field, room, own) - 14.0);
        assert_eq!(
            rows(20.0, [18.0, 20.0, 22.0, 36.0, 37.0]),
            [0.0, 1.0, 3.0, 10.0, 10.0]
        );
        assert_eq!(
            rows(22.5, [18.0, 22.0, 23.0, 36.0, 45.0]),
            [0.0, 2.0, 3.0, 10.0, 14.0]
        );
        assert_eq!(
            rows(40.0, [18.0, 36.0, 40.0, 41.0, 44.0]),
            [0.0, 9.0, 11.0, 12.0, 14.0]
        );
        assert_eq!(row(Line::Field, 36.0, 10.0), 24.0);
    }

    #[test]
    fn a_field_compares_whole_line_pixels_with_room_and_rounded_font_size() {
        // 15px Arial has a 17px normal line. In a 16px box it keeps a 16px line.
        assert_eq!(row(Line::Field, 16.0, 16.0), 13.0);
        assert_eq!(row(Line::Field, 20.0, 20.5), 15.0);
        assert_eq!(row(Line::Field, 20.001, 20.5), 16.0);
        assert_eq!(row(Line::Field, 20.5, 20.5), 16.0);
        for pixel in [0.5, 1.0, 1.25] {
            let normal = |size| is_normal(15.0 * pixel, 15.5 * pixel, size * pixel, pixel);
            assert!(!normal(14.25));
            assert!(normal(14.5));
        }
    }

    #[test]
    fn web_controls_divide_in_layout_units_before_snapping_the_baseline() {
        assert_eq!(row(Line::Own, 19.0, 18.98), 14.0);
        assert_eq!(row(Line::Own, 19.0, 18.999), 15.0);
        assert_eq!(row(Line::Own, 17.0, 16.98), 14.0);
        assert_eq!(row(Line::Own, 19.999, 19.0), 15.0);
        assert_eq!(row(Line::Own, 20.0, 19.0), 16.0);
        assert_eq!(start(Line::Field, true, 16.984375, 18.0, 1.0), -0.5);
        assert_eq!(start(Line::Own, true, 19.0, 18.01, 1.0), 31.0 / 64.0);
        assert_eq!(leading(false, 14.0, 3.0, 18.999), 0.0);
        assert_eq!(start(Line::Own, false, 19.0, 18.0, 1.0), 0.0);
    }

    #[test]
    fn a_menu_and_a_button_of_the_page_keep_their_line_height() {
        let rows = |own, rooms: [f64; 4]| rooms.map(|room| row(Line::Own, room, own));
        assert_eq!(
            rows(20.0, [16.0, 24.0, 36.0, 37.0]),
            [15.0, 17.0, 23.0, 24.0]
        );
        assert_eq!(
            rows(40.0, [24.0, 36.0, 37.0, 44.0]),
            [25.0, 25.0, 25.0, 27.0]
        );
        // A menu with its own look does not read it.
        let native = [22.0, 34.0, 35.0, 42.0].map(|room| 1.0 + row(Line::Option, room, 40.0));
        assert_eq!(native, [18.0, 24.0, 24.0, 28.0]);
    }

    #[test]
    fn which_line_a_control_sets_its_text_in() {
        let button = Some(Kind::Input(InputKind::Button));
        assert_eq!(Line::of(Some(Kind::Menu), true, true, false), Line::Own);
        assert_eq!(Line::of(Some(Kind::Menu), true, false, false), Line::Option);
        assert_eq!(Line::of(button, true, false, true), Line::Normal);
        assert_eq!(Line::of(button, true, true, false), Line::Own);
        let text = Some(Kind::Input(InputKind::Text));
        assert_eq!(Line::of(text, true, false, false), Line::Field);
        assert_eq!(Line::of(text, false, false, false), Line::Own);
    }
}
