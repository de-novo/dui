//! Boxes drawn on their own, as a picture inside a drawing.

use super::{Drawer, WindowGlyphs, check, effect, extent, refusal};
use crate::{
    paint_order::{Painted, Styles, order_inside},
    raster::{self, Raster},
    shared::painter::SharedPainter,
};
use dui_layout::BoxNode;
use gpui::{App, Pixels, Point, Window};

impl SharedPainter<'_> {
    /// `boxes` and the lines of text of `lines` at `scale` pixels per layout pixel, with the
    /// layout point `corner` at the pixel position `at`. `None` when there is nothing to
    /// draw, and with a report when something in them is not drawn on the CPU.
    pub(in crate::shared) fn subtree(
        &self,
        (boxes, lines): (&[&BoxNode], Option<&BoxNode>),
        (scale, corner, at): (f64, Point<Pixels>, (f64, f64)),
        (window, cx): (&Window, &App),
    ) -> Option<Raster> {
        let groups: Vec<_> = boxes
            .iter()
            .map(|&node| {
                let of = Painted {
                    node,
                    opacity: self.opacity(node).unwrap_or(1.0),
                };
                (of, order_inside(self, of))
            })
            .collect();
        for (of, steps) in &groups {
            let reason = if effect(self, of.node).is_some() || of.node.transform.is_some() {
                refusal(self, of, steps)
            } else {
                check(self, steps, 0, None)
            };
            if let Some(reason) = reason {
                raster::report("drawing", reason);
                return None;
            }
        }
        let area = groups
            .iter()
            .map(|(of, steps)| extent(self, of.node, steps))
            .chain(lines.map(crate::shared::style_values::frame))
            .reduce(|one, other| one.union(&other))?;
        let place = raster::Place {
            x: at.0 - f64::from(f32::from(corner.x)) * scale,
            y: at.1 - f64::from(f32::from(corner.y)) * scale,
            zoom: scale / f64::from(window.scale_factor()),
        };
        let mut out = Raster::placed(area, scale as f32, place)?;
        let drawer = Drawer {
            painter: self,
            shift: Point::default(),
            page: None,
            cull: None,
            resampled: false,
        };
        let (web, zoom) = (self.context.web, self.scale);
        let glyphs = &mut WindowGlyphs {
            window,
            cx,
            web,
            zoom,
        };
        let base = boxes
            .first()
            .and_then(|node| self.context.parents.get(&node.id))
            .and_then(|parent| self.context.opacities.get(parent))
            .copied()
            .unwrap_or(1.0);
        for (of, steps) in &groups {
            let of = Painted {
                node: of.node,
                opacity: of.opacity,
            };
            drawer.nested(&mut out, &of, steps, base, glyphs)?;
        }
        if let Some(node) = lines
            && !node.text_lines.is_empty()
        {
            let opacity = self.opacity(node).unwrap_or(1.0);
            drawer.lines(&mut out, node, None, opacity, glyphs)?;
        }
        Some(out)
    }
}
