//! The marks at both ends of selected text by which a finger moves them (`selectionHandles`).
//!
//! `drops` are those of Flutter's Material library: a disc of 22 points below the line whose
//! corner at the end of the text is square. `pins` are those of its Cupertino library: a line of
//! 2 points as high as the text line, with a disc of 12 points above it at the start and below it
//! at the end (`buildHandle` and `getHandleAnchor` of
//! <https://api.flutter.dev/flutter/widgets/TextSelectionControls-class.html>, Flutter 3.50.4).
//! Flutter draws them in its overlay, over everything else on the screen and past the edges of
//! the field.

use super::{
    controls::control_part_color,
    painter::SharedPainter,
    style_values::{Values, color_value, keyword, with_opacity},
};
use crate::hsla;
use dui_layout::{BoxNode, SelectionEnd};
use gpui::{Bounds, Corners, Window, point, px, size};

const DROP: f64 = 22.0;
const PIN: f64 = 12.0;
const STEM: f64 = 2.0;
/// How far the disc of a pin reaches past the line of text, and into it.
const PIN_OUTSIDE: f64 = 10.5;

/// A filled box with a corner radius for each corner, from the top left one clockwise.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mark {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    radii: [f64; 4],
}

/// The marks of a handle at `x` on the line from `top` to `bottom`, from the lowest one.
fn marks(shape: &str, is_start: bool, (x, top, bottom): (f64, f64, f64)) -> Vec<Mark> {
    match shape {
        "drops" => {
            let round = DROP / 2.0;
            let (left, radii) = if is_start {
                (x - DROP, [round, 0.0, round, round])
            } else {
                (x, [0.0, round, round, round])
            };
            vec![Mark {
                x: left,
                y: bottom,
                width: DROP,
                height: DROP,
                radii,
            }]
        }
        "pins" => {
            let disc = if is_start {
                top - PIN_OUTSIDE
            } else {
                bottom + PIN_OUTSIDE - PIN
            };
            vec![
                Mark {
                    x: x - STEM / 2.0,
                    y: top,
                    width: STEM,
                    height: bottom - top,
                    radii: [0.0; 4],
                },
                Mark {
                    x: x - PIN / 2.0,
                    y: disc,
                    width: PIN,
                    height: PIN,
                    radii: [PIN / 2.0; 4],
                },
            ]
        }
        _ => Vec::new(),
    }
}

/// The box with this id in the tree.
fn find<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, id))
}

impl SharedPainter<'_> {
    /// Paints the handles of the selected text over the page.
    pub(super) fn paint_selection_handles(&self, root: &BoxNode, window: &mut Window) {
        let Some((start, end)) = self.context.selection.ends() else {
            return;
        };
        for (at, is_start) in [(start, true), (end, false)] {
            self.paint_selection_handle(root, at, is_start, window);
        }
    }

    fn paint_selection_handle(
        &self,
        root: &BoxNode,
        at: &SelectionEnd,
        is_start: bool,
        window: &mut Window,
    ) {
        let context = self.context;
        let values: Option<&Values> = context
            .parents
            .get(&at.text)
            .and_then(|element| context.styles.get(element));
        let (Some(values), Some(owner)) = (values, find(root, &at.owner)) else {
            return;
        };
        let Some(shape) = keyword(values, "selectionHandles") else {
            return;
        };
        let color = control_part_color(values, "selectionHandleColor")
            .or_else(|| color_value(values, "color"))
            .unwrap_or(0x000000ff);
        let ink = with_opacity(hsla(color), 1.0);
        let line = (owner.x + at.x, owner.y + at.top, owner.y + at.bottom);
        for mark in marks(shape, is_start, line) {
            let area = Bounds {
                origin: point(px(mark.x as f32), px(mark.y as f32)),
                size: size(px(mark.width as f32), px(mark.height as f32)),
            };
            let [top_left, top_right, bottom_right, bottom_left] =
                mark.radii.map(|radius| px(radius as f32));
            let radii = Corners {
                top_left,
                top_right,
                bottom_right,
                bottom_left,
            };
            crate::transform::fill_rect(window, area, radii, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: (f64, f64, f64) = (50.0, 10.0, 30.0);

    fn boxes(shape: &str, is_start: bool) -> Vec<(f64, f64, f64, f64)> {
        marks(shape, is_start, LINE)
            .iter()
            .map(|mark| (mark.x, mark.y, mark.width, mark.height))
            .collect()
    }

    #[test]
    fn a_drop_hangs_below_the_line_with_its_square_corner_at_the_end_of_the_text() {
        assert_eq!(boxes("drops", true), [(28.0, 30.0, 22.0, 22.0)]);
        assert_eq!(boxes("drops", false), [(50.0, 30.0, 22.0, 22.0)]);
        assert_eq!(marks("drops", true, LINE)[0].radii, [11.0, 0.0, 11.0, 11.0]);
        assert_eq!(
            marks("drops", false, LINE)[0].radii,
            [0.0, 11.0, 11.0, 11.0]
        );
    }

    #[test]
    fn a_pin_has_its_disc_above_the_start_and_below_the_end() {
        let stem = (49.0, 10.0, 2.0, 20.0);
        assert_eq!(boxes("pins", true), [stem, (44.0, -0.5, 12.0, 12.0)]);
        assert_eq!(boxes("pins", false), [stem, (44.0, 28.5, 12.0, 12.0)]);
    }

    #[test]
    fn nothing_is_drawn_without_handles() {
        assert!(marks("none", true, LINE).is_empty());
    }
}
