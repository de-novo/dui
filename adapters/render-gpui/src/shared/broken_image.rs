//! The picture that stands for an image whose address leads to nothing (HTML §15.4.2 leaves
//! it to the user agent): a sheet with a landscape, torn from corner to corner.
//!
//! The size and the place are Chrome's: 16 CSS pixels on each side, and in a box of a given
//! size a silver line around the box with the picture two pixels inside it. The drawing is
//! our own.

use super::{
    borders::fill_polygons,
    painter::SharedPainter,
    style_values::{Rect, Values, frame, keyword, with_opacity},
};
use crate::hsla;
use dui_layout::BoxNode;
use gpui::{Bounds, Edges, Pixels, Point, Window, point, px, size};
use serde_json::Value;

const SIDE: f32 = 16.0;
const LINE: u32 = 0xc0c0c0ff;
const SHEET: u32 = 0x969696ff;
const SKY: u32 = 0xc8d8f2ff;
const LIGHT: u32 = 0xf1f6feff;
const HILL: u32 = 0x5aad3aff;
const PAPER: u32 = 0xffffffff;

const OUTLINE: [(f32, f32); 5] = [(0., 0.), (11., 0.), (16., 5.), (16., 16.), (0., 16.)];
const INSIDE: [(f32, f32); 6] = [
    (1., 1.),
    (10., 1.),
    (10., 5.),
    (15., 5.),
    (15., 15.),
    (1., 15.),
];
/// The light on the upper edges of the sheet.
const SHINE: [(f32, f32); 4] = [(1., 1.), (10., 1.), (10., 2.), (1., 2.)];
const SHINE_UNDER_FOLD: [(f32, f32); 4] = [(10., 5.), (15., 5.), (15., 6.), (10., 6.)];
const FOLD: [(f32, f32); 3] = [(11., 1.5), (14.5, 4.), (11., 4.)];
const CLOUD: [(f32, f32); 6] = [
    (2., 6.),
    (3.5, 4.5),
    (5., 3.),
    (6.5, 3.),
    (8., 4.5),
    (8., 6.),
];
const MOUND: [(f32, f32); 7] = [
    (1.5, 15.),
    (4., 11.5),
    (6.5, 10.),
    (9., 10.),
    (11.5, 11.5),
    (14., 14.),
    (14.5, 15.),
];
const TEAR: [(f32, f32); 4] = [(16., 8.), (16., 11.5), (10.5, 16.), (7., 16.)];

/// Whether a box shows the picture: the one before an alternative text, or the image itself.
pub(super) fn shows(painter: &SharedPainter, node: &BoxNode) -> bool {
    node.tag.as_deref() == Some("img")
        && match painter.context.nodes.get(&node.id) {
            Some(entry) => {
                crate::literal_prop(entry, "imageBroken").is_some() && node.children.is_empty()
            }
            None => node.id.ends_with(&dui_layout::broken_image_id("")),
        }
}

/// The words of an image without a picture stay inside a box that is not part of a line, as in
/// the layout.
pub(super) fn cut_words(node: &Value, values: &mut Values) {
    let broken = node.get("tag").and_then(Value::as_str) == Some("img")
        && crate::literal_prop(node, "imageBroken").is_some();
    if broken && keyword(values, "display").is_some_and(|display| display != "inline") {
        for axis in ["overflowX", "overflowY"] {
            values.insert(axis.to_owned(), crate::RValue::Keyword("hidden".to_owned()));
        }
    }
}

fn polygon(corner: Point<Pixels>, unit: f32, shape: &[(f32, f32)]) -> Vec<Point<Pixels>> {
    shape
        .iter()
        .map(|(x, y)| corner + point(px(x * unit), px(y * unit)))
        .collect()
}

impl SharedPainter<'_> {
    pub(super) fn paint_broken_image(&self, node: &BoxNode, opacity: f32, window: &mut Window) {
        if !shows(self, node) {
            return;
        }
        let unit = self.css_pixel(&node.id);
        let mut area: Rect = frame(node);
        let ink = |color: u32| with_opacity(hsla(color), opacity);
        let side = px(SIDE * unit);
        if area.size.width > side || area.size.height > side {
            let mut line =
                super::background::quad(area, Default::default(), gpui::Hsla::transparent_black());
            line.border_widths = Edges::all(px(unit));
            line.border_color = ink(LINE);
            crate::transform::paint_quad(window, line, None);
            let edge = px(2.0 * unit);
            area = Bounds {
                origin: area.origin + point(edge, edge),
                size: size(area.size.width - edge * 2.0, area.size.height - edge * 2.0),
            };
        }
        super::clips::with_clip(window, area, Default::default(), |window| {
            for (shape, color) in [
                (OUTLINE.as_slice(), SHEET),
                (INSIDE.as_slice(), SKY),
                (SHINE.as_slice(), LIGHT),
                (SHINE_UNDER_FOLD.as_slice(), LIGHT),
                (FOLD.as_slice(), PAPER),
                (CLOUD.as_slice(), PAPER),
                (MOUND.as_slice(), HILL),
                (TEAR.as_slice(), PAPER),
            ] {
                fill_polygons(&[polygon(area.origin, unit, shape)], ink(color), window);
            }
        });
    }
}
