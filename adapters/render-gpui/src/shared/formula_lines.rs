//! The lines that belong to a formula, such as the bar of a fraction. dui-layout places them;
//! they have the text color of their box and are only drawn when it is visible (MathML Core
//! §3.3.2).

use super::{
    painter::{SharedPainter, hidden},
    style_values::{color_value, with_opacity},
};
use crate::hsla;
use dui_layout::BoxNode;
use gpui::{Bounds, Corners, Window, point, px, size};

const BLACK: u32 = 0x000000ff;

impl SharedPainter<'_> {
    pub(super) fn paint_formula_lines(&self, node: &BoxNode, opacity: f32, window: &mut Window) {
        if node.formula_lines.is_empty() {
            return;
        }
        let values = self.values(node);
        if hidden(&values) {
            return;
        }
        let color = color_value(&values, "color").unwrap_or(BLACK);
        let ink = with_opacity(hsla(color), opacity);
        for line in &node.formula_lines {
            let area = Bounds::new(
                point(px((node.x + line.x) as f32), px((node.y + line.y) as f32)),
                size(px(line.width as f32), px(line.height as f32)),
            );
            crate::transform::fill_rect(window, area, Corners::default(), ink);
        }
    }
}
