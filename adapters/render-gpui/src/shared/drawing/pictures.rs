//! The archive files and children of the element that a drawing paints as pictures.

use super::sheet::{Bitmap, Pictures};
use crate::{
    raster::Raster,
    shared::{
        painter::SharedPainter,
        radii::{EllipticalRadii, inset},
        style_values::{edges, frame},
    },
    vector_image::Vector,
};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use gpui::{App, Bounds, Pixels, Window};

/// The largest side a vector file in a drawing is drawn at, in pixels.
const LARGEST: f64 = 4096.0;

pub(super) struct ElementPictures<'p, 'a> {
    pub(super) painter: &'p SharedPainter<'a>,
    /// The box of the element with the drawing.
    pub(super) node: &'p BoxNode,
    /// The painted length of one unit of the drawing.
    pub(super) unit: f64,
    pub(super) window: &'p Window,
    pub(super) cx: &'p App,
}

/// The box inside the padding.
pub(in crate::shared) fn content_box(node: &BoxNode) -> Bounds<Pixels> {
    let (padding, radii) = inset(frame(node), EllipticalRadii::default(), edges(node.border));
    inset(padding, radii, edges(node.padding)).0
}

impl ElementPictures<'_, '_> {
    fn child(&self, element: &str) -> Option<&BoxNode> {
        self.node.children.iter().find(|child| child.id == element)
    }

    /// The children the page would paint in the element, without the ones a drawing paints
    /// as pictures.
    fn content(&self) -> Vec<&BoxNode> {
        let drawing = self
            .painter
            .context
            .nodes
            .get(&self.node.id)
            .and_then(super::read);
        let drawn = drawing
            .as_ref()
            .map(sm::Drawing::elements)
            .unwrap_or_default();
        self.node
            .children
            .iter()
            .filter(|child| !drawn.contains(&child.id.as_str()))
            .collect()
    }
}

impl Pictures for ElementPictures<'_, '_> {
    fn asset(&self, asset: &str, scale: f64) -> Option<Bitmap> {
        let bytes = self.painter.context.asset_bytes(asset, self.painter.env)?;
        if let Some(vector) = Vector::read(&bytes) {
            // Without a size of its own a vector file is 300 by 150 (CSS Images 3 §4.4).
            let (width, height) = vector.natural().default_size((300.0, 150.0));
            let side = |length: f32| (f64::from(length) * scale).ceil().clamp(1.0, LARGEST) as u32;
            let size = (side(width), side(height));
            return Some(Bitmap {
                bytes: vector.pixels(size.0, size.1)?,
                size,
                natural: (f64::from(width), f64::from(height)),
            });
        }
        let pixels = crate::decode_raster(&bytes, true)?;
        let size = pixels.dimensions();
        Some(Bitmap {
            bytes: pixels.into_raw(),
            size,
            natural: (f64::from(size.0), f64::from(size.1)),
        })
    }

    fn element(&self, element: Option<&str>, scale: f64, at: (f64, f64)) -> Option<Raster> {
        let (boxes, lines, corner) = match element {
            Some(element) => {
                let child = self.child(element)?;
                (vec![child], None, frame(child).origin)
            }
            None => (
                self.content(),
                Some(self.node),
                content_box(self.node).origin,
            ),
        };
        let place = (scale / self.unit, corner, at);
        self.painter
            .subtree((&boxes, lines), place, (self.window, self.cx))
    }

    fn element_size(&self, element: &str) -> Option<(f64, f64)> {
        let size = frame(self.child(element)?).size;
        let units = |length: Pixels| f64::from(f32::from(length)) / self.unit;
        Some((units(size.width), units(size.height)))
    }
}
