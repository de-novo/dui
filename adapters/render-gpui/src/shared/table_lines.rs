//! Paints the borders that the cells of a table share, and keeps the backgrounds that are
//! painted after them off them.

use super::{
    border_sides::{Stroke, border_sides},
    borders::paint_ring,
    clips::overflow_clip,
    line_style,
    painter::SharedPainter,
    radii::snap,
    style_values::{Rect, Values, edges, frame, keyword, with_opacity},
};
use crate::{
    hsla,
    paint_order::{Painted, stacking_context},
};
use dui_layout::{BorderSide, BoxNode, CollapsedBorder};
use gpui::{Bounds, Edges, Window, point, px, size};

/// Where a shared line of `table` is drawn. It lies half in each of two cells, so half of a
/// line of an odd width is no whole pixel: Chrome moves its edges to the nearest ones.
fn line_area(table: &BoxNode, line: &CollapsedBorder, device: f32) -> Rect {
    let exact = Bounds::new(
        point(px((table.x + line.x) as f32), px((table.y + line.y) as f32)),
        size(px(line.width as f32), px(line.height as f32)),
    );
    let snapped = snap(exact, device);
    // A line that is thinner than a pixel stays as thin as it is.
    if snapped.is_empty() { exact } else { snapped }
}

/// The side of a line that carries its style, and the widths of a box that is only that side.
fn only_side(side: BorderSide, area: Rect) -> (usize, Edges<gpui::Pixels>) {
    let mut widths = Edges::default();
    let index = match side {
        BorderSide::Top => {
            widths.top = area.size.height;
            0
        }
        BorderSide::Right => {
            widths.right = area.size.width;
            1
        }
        BorderSide::Bottom => {
            widths.bottom = area.size.height;
            2
        }
        BorderSide::Left => {
            widths.left = area.size.width;
            3
        }
    };
    (index, widths)
}

/// The part of a cell inside its halves of the shared lines.
fn inside(cell: &BoxNode) -> Rect {
    let (area, widths) = (frame(cell), edges(cell.border));
    Bounds::from_corners(
        point(area.left() + widths.left, area.top() + widths.top),
        point(
            (area.right() - widths.right).max(area.left() + widths.left),
            (area.bottom() - widths.bottom).max(area.top() + widths.top),
        ),
    )
}

impl<'a> SharedPainter<'a> {
    /// The borders that the cells of a table share. Each line looks like the side of the
    /// element it belongs to.
    pub(super) fn paint_table_lines(&self, of: &Painted<'a>, window: &mut Window) {
        for line in of.node.collapsed_borders.iter().flatten() {
            let Some(values) = self.context.styles.get(&line.node_id) else {
                continue;
            };
            let rect = line_area(of.node, line, window.scale_factor());
            let (side, widths) = only_side(line.side, rect);
            let sides = border_sides(values, widths);
            let Stroke { style, color, .. } = sides[side];
            let Some(halves) = line_style::shared_halves(style, color) else {
                paint_ring(rect, Default::default(), sides, of.opacity, window);
                continue;
            };
            let upright = matches!(line.side, BorderSide::Left | BorderSide::Right);
            for (index, color) in halves.into_iter().enumerate() {
                let mut half = rect;
                if upright {
                    half.size.width *= 0.5;
                    half.origin.x += half.size.width * index as f32;
                } else {
                    half.size.height *= 0.5;
                    half.origin.y += half.size.height * index as f32;
                }
                crate::transform::fill_rect(
                    window,
                    half,
                    Default::default(),
                    with_opacity(hsla(color), of.opacity),
                );
            }
        }
    }

    /// Where the background of a cell is seen that is painted after the lines it shares, such
    /// as a cell that sticks to a side: inside the lines, which would be hidden otherwise.
    /// `None` for every other box. Chrome asks the cell, its row and its group of rows.
    pub(super) fn inside_shared_lines(&self, cell: &BoxNode) -> Option<Rect> {
        cell.collapsed_borders.as_ref()?;
        let is_cell = |values: &Values| keyword(values, "display") == Some("table-cell");
        self.context.styles.get(&cell.id).filter(|v| is_cell(v))?;
        let mut id = cell.id.as_str();
        // The cell, its row and its group of rows.
        for _ in 0..3 {
            let values = self.context.styles.get(id)?;
            if keyword(values, "display") == Some("table") {
                return None;
            }
            if self.has_layer(id, values, cell) {
                return Some(inside(cell));
            }
            id = self.context.parents.get(id)?;
        }
        None
    }

    /// Whether the box is painted apart from the boxes around it.
    fn has_layer(&self, id: &str, values: &Values, cell: &BoxNode) -> bool {
        keyword(values, "position").is_some_and(|position| position != "static")
            || stacking_context(values, false, crate::effects::effect(values, self.env))
            || crate::transform::forms_stacking_context(values)
            || self.context.clips.contains_key(id)
            // Only whether there is a clip counts, not where it is.
            || overflow_clip(cell, values, frame(cell)).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(value: serde_json::Value) -> BoxNode {
        serde_json::from_value(value).expect("box")
    }

    fn sides(rect: Rect) -> [f32; 4] {
        [rect.left(), rect.top(), rect.right(), rect.bottom()].map(f32::from)
    }

    #[test]
    fn a_shared_line_is_on_the_nearest_pixels() {
        // Regression: the line under a row stood one pixel too high. Chrome paints a line of
        // 1px between rows that meet at 333px, from 332.5px to 333.5px, at 333px.
        let table = node(json!({"id": "t", "kind": "element", "x": 10.0, "y": 300.0,
            "width": 100.0, "height": 80.0}));
        let line = |y: f64, height: f64| CollapsedBorder {
            node_id: "r".into(),
            side: BorderSide::Bottom,
            x: 0.0,
            y,
            width: 100.0,
            height,
        };
        let drawn = |y, height, device| sides(line_area(&table, &line(y, height), device));
        assert_eq!(drawn(32.5, 1.0, 1.0), [10.0, 333.0, 110.0, 334.0]);
        assert_eq!(drawn(32.5, 1.0, 2.0), [10.0, 332.5, 110.0, 333.5]);
        assert_eq!(drawn(32.0, 2.0, 1.0), [10.0, 332.0, 110.0, 334.0]);
        assert_eq!(drawn(32.0, 0.25, 1.0), [10.0, 332.0, 110.0, 332.25]);
    }

    #[test]
    fn a_raised_cell_leaves_its_halves_of_the_lines_free() {
        let cell = |border| {
            node(
                json!({"id": "c", "kind": "element", "x": 10.0, "y": 300.0, "width": 60.0,
                "height": 33.0, "border": border}),
            )
        };
        let all = json!({"left": 1.0, "top": 0.0, "right": 2.0, "bottom": 0.5});
        assert_eq!(sides(inside(&cell(all))), [11.0, 300.0, 68.0, 332.5]);
        let wide = json!({"left": 40.0, "top": 0.0, "right": 40.0, "bottom": 0.0});
        assert_eq!(sides(inside(&cell(wide))), [50.0, 300.0, 50.0, 333.0]);
    }
}
