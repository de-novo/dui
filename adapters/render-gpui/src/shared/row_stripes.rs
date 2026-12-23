//! `rowStripeColor`: a background behind every second row of a list or table.
//!
//! AppKit leaves the first row without one and goes on with stripes of the last row's height
//! to the end of the table (`NSTableView.usesAlternatingRowBackgroundColors`, measured on
//! macOS 26). `auto` is its second alternating color.
//!
//! A row with side margins has a stripe as wide as the row, with the corners of the row: the
//! inset table style leaves 10 points free on both sides and rounds every stripe.

use super::{
    background::quad,
    painter::SharedPainter,
    radii::{EllipticalRadii, elliptical_radii, inset},
    style_values::{Rect, Values, color_value, edges, keyword, length_px_value, with_opacity},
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

/// A stripe: its top, its height and the row it looks like.
type Stripe = (f64, f64, usize);

/// Every stripe between the first row and `bottom`, for rows with this top and height.
fn stripes(rows: &[(f64, f64)], bottom: f64) -> Vec<Stripe> {
    let Some(&(last_top, last_height)) = rows.last() else {
        return Vec::new();
    };
    let last = rows.len() - 1;
    let further = (1..MOST)
        .map(|index| (last_top + last_height * index as f64, last_height, last))
        .take_while(|(top, height, _)| *height > 0.0 && *top < bottom);
    let own = (rows.iter().enumerate()).map(|(index, (top, height))| (*top, *height, index));
    own.chain(further).skip(1).step_by(2).collect()
}

/// The place of a stripe in `area` and its corners, from the margins and corners of its row.
fn shape(area: Rect, (top, height, _): Stripe, row: Option<&Values>) -> (Rect, EllipticalRadii) {
    let margin = |name| {
        row.and_then(|row| length_px_value(row, name))
            .unwrap_or(0.0)
    };
    let rtl = row.is_some_and(|row| keyword(row, "writingDirection") == Some("rtl"));
    let (start, end) = (margin("marginStart"), margin("marginEnd"));
    let (left, right) = if rtl { (end, start) } else { (start, end) };
    let stripe = Bounds {
        origin: point(area.left() + px(left), px(top as f32)),
        size: size(
            (area.size.width - px(left + right)).max(px(0.0)),
            px(height as f32),
        ),
    };
    let radii = row.map_or_else(EllipticalRadii::default, |row| {
        elliptical_radii(row, stripe)
    });
    (stripe, radii)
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
    let rows = rows(node, &is_row);
    let places: Vec<(f64, f64)> = rows.iter().map(|row| (row.y, row.height)).collect();
    let (area, area_radii) = inset(rect, radii, edges(node.border));
    let ink = with_opacity(hsla(color), opacity);
    super::clips::with_clip(window, area, area_radii, |window| {
        for stripe in stripes(&places, f64::from(f32::from(area.bottom()))) {
            let row = (rows.get(stripe.2)).and_then(|row| painter.context.styles.get(&row.id));
            let (place, corners) = shape(area, stripe, row);
            super::clips::with_clip(window, place, corners, |window| {
                crate::transform::paint_quad(window, quad(place, Corners::default(), ink), None);
            });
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
        let expected =
            [(20.0, 1), (60.0, 2), (100.0, 2), (140.0, 2)].map(|(top, row)| (top, 20.0, row));
        assert_eq!(stripes(&rows, 160.0), expected);
        assert!(stripes(&[], 160.0).is_empty());
    }

    #[test]
    fn a_stripe_keeps_the_margins_and_corners_of_its_row() {
        // The inset style of `NSTableView`: a row of 24 in a table 220 wide.
        let area = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(220.0), px(200.0)),
        };
        let mut row: Values = ["marginStart", "marginEnd", "borderTopLeftRadius"]
            .into_iter()
            .zip([10.0, 14.0, 6.0])
            .map(|(name, value)| {
                let value = crate::RValue::Length(crate::values::LengthValue::Px(value));
                (name.to_owned(), value)
            })
            .collect();
        let (place, corners) = shape(area, (34.0, 24.0, 1), Some(&row));
        assert_eq!((place.left(), place.right()), (px(10.0), px(206.0)));
        assert_eq!(corners.top_left.horizontal, 6.0);
        row.insert(
            "writingDirection".to_owned(),
            crate::RValue::Keyword("rtl".to_owned()),
        );
        let (place, _) = shape(area, (34.0, 24.0, 1), Some(&row));
        assert_eq!((place.left(), place.right()), (px(14.0), px(210.0)));
        assert_eq!(shape(area, (34.0, 24.0, 1), None).0.size.width, px(220.0));
    }
}
