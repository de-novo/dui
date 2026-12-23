//! `rowStripeColor`: a background behind every second row of a list or table.
//!
//! AppKit leaves the first row without one and goes on with stripes of the last row's height
//! to the end of the table (`NSTableView.usesAlternatingRowBackgroundColors`, measured on
//! macOS 26). `auto` is its second alternating color.

use super::{
    background::quad,
    painter::SharedPainter,
    radii::{EllipticalRadii, inset},
    style_values::{Rect, Values, color_value, edges, keyword, with_opacity},
};
use crate::hsla;
use dui_layout::BoxNode;
use gpui::{Bounds, Corners, Window, point, px, size};

/// `NSColor.alternatingContentBackgroundColors[1]` in the light and the dark appearance.
const LIGHT: u32 = 0xf4f5_f5ff;
const DARK: u32 = 0xffff_ff0c;
/// More stripes than a screen has rows of pixels.
const MOST: usize = 10_000;

/// The boxes of the rows: those of a table wherever they are in it, or the children.
fn rows<'n>(node: &'n BoxNode, is_row: &dyn Fn(&str) -> bool) -> Vec<&'n BoxNode> {
    fn collect<'n>(node: &'n BoxNode, is_row: &dyn Fn(&str) -> bool, out: &mut Vec<&'n BoxNode>) {
        for child in &node.children {
            if is_row(&child.id) {
                out.push(child);
            } else {
                collect(child, is_row, out);
            }
        }
    }
    let mut found = Vec::new();
    collect(node, is_row, &mut found);
    if found.is_empty() {
        let shown = |child: &&BoxNode| child.kind != "list-marker" && child.height > 0.0;
        found.extend(node.children.iter().filter(shown));
    }
    found
}

/// The top and height of every stripe between the first row and `bottom`.
fn stripes(rows: &[(f64, f64)], bottom: f64) -> Vec<(f64, f64)> {
    let Some(&(last_top, last_height)) = rows.last() else {
        return Vec::new();
    };
    let further = (1..MOST)
        .map(|index| (last_top + last_height * index as f64, last_height))
        .take_while(|(top, height)| *height > 0.0 && *top < bottom);
    rows.iter()
        .copied()
        .chain(further)
        .skip(1)
        .step_by(2)
        .collect()
}

pub(super) fn paint(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    values: &Values,
    (rect, radii): (Rect, EllipticalRadii),
    opacity: f32,
    window: &mut Window,
) {
    let color = match keyword(values, "rowStripeColor") {
        Some("auto") if painter.dark(&node.id) => DARK,
        Some("auto") => LIGHT,
        Some(_) => return,
        None => match color_value(values, "rowStripeColor") {
            Some(color) => color,
            None => return,
        },
    };
    let is_row = |id: &str| {
        let own = painter.context.styles.get(id);
        own.is_some_and(|own| keyword(own, "display") == Some("table-row"))
    };
    let places: Vec<(f64, f64)> = rows(node, &is_row)
        .iter()
        .map(|row| (row.y, row.height))
        .collect();
    let (area, area_radii) = inset(rect, radii, edges(node.border));
    let ink = with_opacity(hsla(color), opacity);
    super::clips::with_clip(window, area, area_radii, |window| {
        for (top, height) in stripes(&places, f64::from(f32::from(area.bottom()))) {
            let stripe = Bounds {
                origin: point(area.left(), px(top as f32)),
                size: size(area.size.width, px(height as f32)),
            };
            crate::transform::paint_quad(window, quad(stripe, Corners::default(), ink), None);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stripes_go_on_below_the_last_row() {
        // Three rows of 20 in a table 160 high, as AppKit draws it.
        let rows = [(0.0, 20.0), (20.0, 20.0), (40.0, 20.0)];
        let expected = [20.0, 60.0, 100.0, 140.0].map(|top| (top, 20.0));
        assert_eq!(stripes(&rows, 160.0), expected);
        assert!(stripes(&[], 160.0).is_empty());
    }
}
