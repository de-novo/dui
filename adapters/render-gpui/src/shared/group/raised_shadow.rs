//! The shadow of a raised box in a group. A shadow that is apart is no part of the picture that
//! the box and its content fade as: it lies below that picture and fades by itself, so it shows
//! through the box. Android draws a view with an `alpha` that way.

use super::{Drawer, plan, plan::own};
use crate::{
    raster::Raster,
    shared::{
        decorated_box::decorated_box,
        elevation, light_shadow,
        painter::{SharedPainter, hidden},
        radii::elliptical_radii,
        style_values::{Values, frame, keyword},
    },
};
use dui_layout::BoxNode;

/// Whether the group of `node` draws its elevation shadow before its picture: the style says so
/// (`opacityCompositing`), or it leaves that open and the shadow goes on under the box.
pub(super) fn is_apart(painter: &SharedPainter<'_>, node: &BoxNode) -> bool {
    let Some(values) = own(painter, node) else {
        return false;
    };
    let apart = match keyword(values, "opacityCompositing") {
        Some(how) => how == "shadow-apart",
        None => light_shadow::goes_under(values),
    };
    apart && plan::layered(painter, node)
}

impl Drawer<'_, '_> {
    /// The shadow of a group below its picture, when it is apart from it.
    pub(super) fn shadow_apart(&self, out: &mut Raster, node: &BoxNode, alpha: f32) -> Option<()> {
        if !is_apart(self.painter, node) {
            return Some(());
        }
        let node = &*decorated_box(node);
        let values = self.painter.values(node);
        if hidden(&values) {
            return Some(());
        }
        self.elevation_shadow(out, node, &values, alpha)
    }

    /// The shadow that a box casts by its elevation.
    pub(super) fn elevation_shadow(
        &self,
        out: &mut Raster,
        node: &BoxNode,
        values: &Values,
        alpha: f32,
    ) -> Option<()> {
        let shapes = self.painter.shapes(node, values);
        let rounded = light_shadow::Outline::Rounded(
            frame(node),
            elliptical_radii(values, self.at(frame(node))),
        );
        let outline = match &shapes {
            Some(shapes) => shapes.outline(),
            None => Some(rounded),
        };
        if let Some(outline) = outline {
            let scene = self.painter.scene(&node.id, 1.0);
            light_shadow::draw_into(out, values, (&outline, self.shift), (scene, alpha))?;
        }
        for shadow in elevation::layers(values, self.painter.css_pixel(&node.id), 1.0) {
            match &shapes {
                Some(shapes) => self.shaped_shadow(out, shapes, &shadow, alpha),
                None => {
                    let rect = self.at(frame(node));
                    self.outer_shadow(out, rect, elliptical_radii(values, rect), &shadow, alpha);
                }
            }
        }
        Some(())
    }
}
