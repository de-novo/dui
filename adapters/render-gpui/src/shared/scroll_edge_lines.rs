//! The lines on the edges a scroll container's content goes on past. dui-layout decides which
//! are shown and places them; Android tints them with `colorForeground`, black on a light
//! background and white on a dark one, and draws 31/255 of it
//! (https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/res/res/drawable/scroll_indicator_material.xml).

use super::{painter::SharedPainter, style_values::with_opacity};
use crate::hsla;
use dui_layout::BoxNode;
use gpui::{Bounds, Corners, Window, point, px, size};

const LIGHT: u32 = 0x0000001f;
const DARK: u32 = 0xffffff1f;

impl SharedPainter<'_> {
    pub(super) fn paint_scroll_edge_lines(
        &self,
        node: &BoxNode,
        opacity: f32,
        window: &mut Window,
    ) {
        let color = if self.dark(&node.id) { DARK } else { LIGHT };
        let ink = with_opacity(hsla(color), opacity);
        for line in &node.scroll_edge_lines {
            let area = Bounds::new(
                point(px((node.x + line.x) as f32), px((node.y + line.y) as f32)),
                size(px(line.width as f32), px(line.height as f32)),
            );
            crate::transform::fill_rect(window, area, Corners::default(), ink);
        }
    }
}
