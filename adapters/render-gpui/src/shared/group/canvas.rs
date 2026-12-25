//! Canvas elements inside a group, from the commands that a program of the page drew them with.

use super::{Drawer, Glyphs, box_paint::image_into};
use crate::{
    raster::Raster,
    shared::{
        drawing,
        painter::{SharedPainter, hidden},
        radii::{elliptical_radii, inset},
        style_values::{edges, frame},
    },
};
use dui_layout::BoxNode;
use serde_json::Value;

/// Whether the picture of the element with this model id is known by its drawing commands.
/// Its bitmap has the size the page gave it, whatever the resolution of the group is.
pub(super) fn is_drawn(painter: &SharedPainter<'_>, id: &str) -> bool {
    painter.context.nodes.get(id).is_some_and(|entry| {
        entry.get("tag").and_then(Value::as_str) == Some("canvas")
            && matches!(drawing::mode(entry), Some(drawing::Mode::Alone))
            && entry.pointer("/drawing/replacesElement").is_none()
            && drawing::issues(entry).is_empty()
    })
}

impl Drawer<'_, '_> {
    pub(super) fn canvas(
        &self,
        out: &mut Raster,
        node: &BoxNode,
        alpha: f32,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let values = self.painter.values(node);
        if hidden(&values) {
            return Some(());
        }
        let rect = self.at(frame(node));
        let (padding, radii) = inset(rect, elliptical_radii(&values, rect), edges(node.border));
        let (area, radii) = inset(padding, radii, edges(node.padding));
        if area.is_empty() {
            return Some(());
        }
        let picture = glyphs.canvas(self.painter, node, area)?;
        image_into(out, &picture, (area, radii), alpha)
    }
}
