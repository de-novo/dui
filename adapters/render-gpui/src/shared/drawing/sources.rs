//! The paint sources and pictures of a drawing made ready for the pixels of a sheet.

use super::{
    light,
    markup::NO_BOXES,
    mesh::Mesh,
    paths::{invert, multiply},
    picture::{Picture, Reader},
    shade::{self, Shade},
    sheet::{Sheet, Tools, draw},
    shrink,
};
use crate::raster::{Raster, premultiply};
use dui_core::source_model as sm;

/// How many device pixels one unit takes at most under `matrix`.
fn stretch([a, b, c, d, _, _]: [f64; 6]) -> f64 {
    a.hypot(b).max(c.hypot(d))
}

impl Sheet<'_> {
    /// `source` under the transform of the moment, or `None` when a picture in it has no
    /// pixels or the transform has no inverse.
    pub(super) fn shade(&self, source: &sm::DrawPaintSource) -> Option<Shade> {
        use sm::DrawPaintSource as P;
        let space = self.drawing.color_space;
        match source {
            P::Color { color } => Some(Shade::Flat(premultiply(light::color(color, space)))),
            P::LinearGradient { .. } | P::RadialGradient { .. } | P::ConicGradient { .. } => {
                shade::gradient(source, self.matrix(), space)
            }
            P::Mesh(mesh) => Some(Shade::Mesh {
                inverse: invert(self.matrix())?,
                mesh: Mesh::new(mesh, space),
            }),
            P::MeshGradient(paint) => {
                let area = [1.0, 0.0, 0.0, 1.0, paint.x, paint.y];
                let grid = serde_json::to_value(&paint.gradient).ok()?;
                let size = (paint.width as f32, paint.height as f32);
                let detail = stretch(self.matrix()) as f32;
                Some(Shade::Grid {
                    inverse: invert(multiply(self.matrix(), area))?,
                    mesh: crate::gradient::mesh::Mesh::whole(&grid, size, detail)?,
                    space,
                })
            }
            P::Image(paint) => self.picture_shade(paint, self.matrix()),
            P::Composite {
                destination,
                source,
                blend,
            } => Some(Shade::Mixed {
                destination: Box::new(self.shade(destination)?),
                source: Box::new(self.shade(source)?),
                blend: *blend,
            }),
            P::Backdrop => self.held().map(Shade::Held),
        }
    }

    /// The size a picture has of its own, or the size of the part of it that is drawn.
    pub(super) fn natural(
        &self,
        image: &sm::DrawImageSource,
        part: Option<[f64; 4]>,
    ) -> Option<(f64, f64)> {
        if let Some([_, _, width, height]) = part {
            return Some((width, height));
        }
        match image {
            sm::DrawImageSource::Drawing { drawing, .. } => Some((drawing.width, drawing.height)),
            sm::DrawImageSource::Asset { asset, .. } => {
                Some(self.tools.pictures.asset(asset, 1.0)?.natural)
            }
            sm::DrawImageSource::Element { element } => self.tools.pictures.element_size(element),
        }
    }

    /// An image paint under `matrix`.
    pub(super) fn picture_shade(
        &self,
        paint: &sm::DrawImagePaint,
        matrix: [f64; 6],
    ) -> Option<Shade> {
        let matrix = paint.matrix.map_or(matrix, |own| multiply(matrix, own));
        let part = self.natural(&paint.image, paint.source_rect)?;
        let width = paint.width.unwrap_or(part.0 / paint.pixels_per_unit);
        let height = paint.height.unwrap_or(part.1 / paint.pixels_per_unit);
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        let onto = [width / part.0, 0.0, 0.0, height / part.1, paint.x, paint.y];
        let scale = stretch(multiply(matrix, onto)) * self.density();
        let picture = self.picture(&paint.image, scale)?;
        let picture = match paint.source_rect {
            Some(rect) => picture.part(rect),
            None => picture,
        };
        let grows = f64::from(picture.width) / part.0 < scale;
        let shrink = f64::from(picture.width) / part.0 / scale;
        let picture = if paint.interpolation == sm::DrawInterpolation::Stepped {
            let [a, b, c, d, _, _] = matrix;
            let device = |length: f64, unit: f64| length * unit * self.density();
            shrink::to_size(
                picture,
                (device(width, a.hypot(b)), device(height, c.hypot(d))),
            )
        } else {
            picture.level(paint.interpolation, shrink)
        };
        let texels = [
            width / f64::from(picture.width),
            0.0,
            0.0,
            height / f64::from(picture.height),
            paint.x,
            paint.y,
        ];
        Some(Shade::Picture {
            inverse: invert(multiply(matrix, texels))?,
            picture,
            reader: Reader {
                tiles: [paint.tile_x, paint.tile_y],
                interpolation: paint.interpolation,
            },
            grows,
        })
    }

    /// The pixels of a picture, `scale` per unit of its own size where it can be drawn at
    /// any size.
    fn picture(&self, image: &sm::DrawImageSource, scale: f64) -> Option<Picture> {
        let space = self.drawing.color_space;
        match image {
            sm::DrawImageSource::Drawing {
                drawing,
                pixels_per_unit,
            } => {
                let density = pixels_per_unit.unwrap_or(match drawing.source {
                    // A canvas drawn into a canvas is its bitmap.
                    sm::DrawingSource::Canvas2d => 1.0,
                    sm::DrawingSource::ComposeDrawScope
                    | sm::DrawingSource::AndroidCanvas
                    | sm::DrawingSource::SwiftuiGraphicsContext
                    | sm::DrawingSource::CoreGraphics
                    | sm::DrawingSource::FlutterCanvas
                    | sm::DrawingSource::GtkSnapshot
                    | sm::DrawingSource::Win2d => scale,
                });
                let tools = Tools {
                    // Layout breaks only the text boxes of an element's own drawing.
                    boxes: &NO_BOXES,
                    ..self.tools
                };
                let raster = draw(drawing, density, tools)?;
                Some(self.of_raster(raster, (drawing.width, drawing.height)))
            }
            sm::DrawImageSource::Asset { asset, .. } => {
                let bitmap = self.tools.pictures.asset(asset, scale)?;
                Some(Picture::from_bgra(
                    &bitmap.bytes,
                    bitmap.size,
                    bitmap.natural,
                    space,
                ))
            }
            sm::DrawImageSource::Element { element } => {
                let pictures = self.tools.pictures;
                let natural = pictures.element_size(element)?;
                let raster = pictures.element(Some(element), scale, (0.0, 0.0))?;
                Some(self.of_raster(raster, natural))
            }
        }
    }

    fn of_raster(&self, raster: Raster, natural: (f64, f64)) -> Picture {
        let to = self.drawing.color_space;
        Picture {
            width: raster.width,
            height: raster.height,
            pixels: raster
                .pixels
                .into_iter()
                .map(|pixel| light::premultiplied(pixel, sm::DrawColorSpace::Srgb, to))
                .collect(),
            natural,
        }
    }

    /// `raster`, with `scale` pixels per unit from the origin, under `matrix`.
    pub(super) fn raster_shade(
        &self,
        raster: Raster,
        scale: f64,
        matrix: [f64; 6],
    ) -> Option<Shade> {
        let corner = (
            f64::from(raster.left) / scale,
            f64::from(raster.top) / scale,
        );
        let texels = [1.0 / scale, 0.0, 0.0, 1.0 / scale, corner.0, corner.1];
        Some(Shade::Picture {
            inverse: invert(multiply(matrix, texels))?,
            picture: self.of_raster(raster, (1.0, 1.0)),
            reader: Reader {
                tiles: [sm::DrawTile::Decal; 2],
                interpolation: sm::DrawInterpolation::Low,
            },
            grows: false,
        })
    }
}
