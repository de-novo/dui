//! The shadow of a raised box that is itself an effect group. A shadow that goes on under the
//! box (`elevationUnderBox`) is drawn by what is around the box: it lies behind the whole
//! group, and it shows through the group as much as the group's opacity lets it.

use super::{
    super::light_shadow::{self, Outline},
    Drawer,
    plan::{effect, layered, own},
};
use crate::{
    paint_order::Painted,
    raster::Raster,
    shared::{
        decorated_box::decorated_box,
        painter::{SharedPainter, hidden},
        radii::elliptical_radii,
        style_values::{Values, frame},
    },
};
use dui_layout::BoxNode;
use gpui::Window;

/// Whether the shadow of `node` is drawn behind its group instead of in it.
pub(super) fn behind(painter: &SharedPainter<'_>, node: &BoxNode) -> bool {
    own(painter, node).is_some_and(light_shadow::goes_under)
        && (effect(painter, node).is_some() || layered(painter, node))
}

/// The style and the outline of the shadow that `node` has behind its group.
fn shadow(painter: &SharedPainter<'_>, node: &BoxNode) -> Option<(std::rc::Rc<Values>, Outline)> {
    if !behind(painter, node) {
        return None;
    }
    let values = painter.values(node);
    if hidden(&values) {
        return None;
    }
    let outline = match painter.shapes(node, &values) {
        Some(shapes) => shapes.outline()?,
        None => {
            let rect = frame(&decorated_box(node));
            Outline::Rounded(rect, elliptical_radii(&values, rect))
        }
    };
    Some((values, outline))
}

impl SharedPainter<'_> {
    /// Paints the shadow of a group's own box, below the group.
    pub(super) fn shadow_behind(&self, of: &Painted<'_>, window: &mut Window) {
        if let Some((values, outline)) = shadow(self, of.node) {
            let scene = self.scene(&of.node.id, of.opacity);
            light_shadow::paint(window, &values, &outline, scene);
        }
    }
}

impl Drawer<'_, '_> {
    /// Draws the shadow of a nested group's own box into the group around it.
    pub(super) fn shadow_behind(
        &self,
        out: &mut Raster,
        of: &Painted<'_>,
        base: f32,
    ) -> Option<()> {
        let Some((values, outline)) = shadow(self.painter, of.node) else {
            return Some(());
        };
        let scene = self.painter.scene(&of.node.id, 1.0);
        let alpha = self.alpha(of.opacity, base);
        light_shadow::draw_into(out, &values, (&outline, self.shift), (scene, alpha))
    }
}
