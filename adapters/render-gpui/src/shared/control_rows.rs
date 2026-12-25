//! Where the only line of a control is in its box, measured in Chrome 161 with Arial at three
//! sizes, seven line heights and sixteen heights of the box.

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
    /// The `line-height` of the control where the box has no room over it, else `normal`.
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

/// Whether a field with this `room` sets its line as `line-height: normal` does.
fn is_normal(room: f64, own: f64, normal: f64) -> bool {
    room > own || own < normal
}

/// How far under the top of the room a line of `height` starts. A line higher than the room
/// starts at its top in a menu and a button, and is in the middle of a field.
fn start(line: Line, web: bool, room: f64, height: f64) -> f64 {
    let half = (room - height) / 2.0;
    if !web {
        return half.floor();
    }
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
) -> (Setting, f64) {
    let plain = keyword(values, "appearance") == Some("none");
    let native = native_controls::native(entry, values);
    let line = Line::of(native_controls::kind(entry), web, plain, native);
    let style = super::text_font::style_of(values);
    let normal = || Setting::normal(window, web, style.clone());
    let own = || Setting::new(window, web, style.clone()).by_mode(values, window);
    let setting = match line {
        Line::Own => own(),
        Line::Normal => normal(),
        Line::Option => Setting::option(window, web, style),
        Line::Field => {
            let (own, normal) = (own(), normal());
            if is_normal(room, own.line_height, normal.line_height) {
                normal
            } else {
                own
            }
        }
    };
    let start = start(line, web, room, setting.line_height);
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
            Line::Field => is_normal(room, own, 17.0),
        };
        let height = if normal { 17.0 } else { own };
        let leading = ((height - 17.0) / 2.0).floor();
        (start(line, true, room, height) + leading + 14.0 + 0.5).floor()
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
