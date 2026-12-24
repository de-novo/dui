//! Inline SVG drawings as pixels. A drawing wider or taller than a texture is made of tiles,
//! so it stays as sharp and as large as a small one.

use super::{
    context::SharedPaintContext,
    font_families::svg_text,
    images::Image,
    painter::SharedPainter,
    radii::snap,
    style_values::{Rect, Values, color_value},
};
use crate::{
    RenderEnv, inline_svg::RootText, raster::MAX_SIDE, serialized_inline_svg_in_box,
    vector_image::Vector,
};
use gpui::{Bounds, Window, point, px, size};
use serde_json::Value;
use std::collections::BTreeMap;

/// The pixels of a drawing: its columns, its rows and the pixels of one CSS px.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Grid {
    columns: u32,
    rows: u32,
    unit: f32,
}

/// A part of a drawing: its first column and row, and its columns and rows.
type Tile = [u32; 4];
/// The part of the whole drawing that a tile covers: its left, top, width and height.
type Share = [f32; 4];

/// What a drawing was drawn for: the bits of its sizes, its opacity and the content box it
/// was laid out in.
type Drawn = [u32; 6];
/// Inline SVG drawings by node id, at the last zoom level each was drawn at.
pub(super) type InlineSvgDrawings = BTreeMap<String, (Drawn, Vec<(Image, Share)>)>;

impl Grid {
    /// The pixels for `area` at `scale` pixels to one of its units. A drawing with more
    /// pixels than the largest texture is drawn smaller, by the same share on both sides.
    fn of(area: Rect, scale: f32, unit: f32) -> Self {
        let (width, height) = (
            f32::from(area.size.width) * scale,
            f32::from(area.size.height) * scale,
        );
        let most = MAX_SIDE as f32;
        let shrink = (most / (width * height).sqrt()).min(1.0);
        let side = |length: f32| (length * shrink).round().max(1.0) as u32;
        Self {
            columns: side(width),
            rows: side(height),
            unit: unit * shrink,
        }
    }

    fn tiles(self) -> Vec<Tile> {
        let most = MAX_SIDE.unsigned_abs();
        let pieces = |side: u32| {
            (0..side)
                .step_by(most as usize)
                .map(move |start| (start, (side - start).min(most)))
        };
        pieces(self.rows)
            .flat_map(|(top, rows)| {
                pieces(self.columns).map(move |(left, columns)| [left, top, columns, rows])
            })
            .collect()
    }

    fn share(self, [left, top, columns, rows]: Tile) -> Share {
        let (width, height) = (self.columns as f32, self.rows as f32);
        [
            left as f32 / width,
            top as f32 / height,
            columns as f32 / width,
            rows as f32 / height,
        ]
    }
}

/// Where a tile of a drawing in `area` goes.
fn place(area: Rect, [left, top, width, height]: Share) -> Rect {
    let (full_width, full_height) = (f32::from(area.size.width), f32::from(area.size.height));
    Bounds {
        origin: area.origin + point(px(left * full_width), px(top * full_height)),
        size: size(px(width * full_width), px(height * full_height)),
    }
}

impl SharedPaintContext {
    /// The tiles of the drawing for a content box of `content` CSS pixels.
    fn drawing_tiles(
        &self,
        (node, env): (&Value, &RenderEnv),
        grid: Grid,
        content: (f32, f32),
        (color, text): (Option<u32>, RootText),
        opacity: f32,
    ) -> Option<Vec<(Image, Share)>> {
        // Inline drawings are this model's own, so they stay out of the shared store.
        let mut drawings = self.inline_svg.borrow_mut();
        let id = node.get("id")?.as_str()?;
        let drawn = [
            grid.columns,
            grid.rows,
            grid.unit.to_bits(),
            opacity.to_bits(),
            content.0.to_bits(),
            content.1.to_bits(),
        ];
        if let Some((known, tiles)) = drawings.get(id)
            && *known == drawn
        {
            return Some(tiles.clone());
        }
        if std::env::var_os("COUNT").is_some() {
            eprintln!(
                "DRAW {id} {}x{} unit {} content {content:?} opacity {opacity} known {:?}",
                grid.columns,
                grid.rows,
                grid.unit,
                drawings.get(id).map(|k| k.0)
            );
        }
        let _all = crate::pen::span::span("svg.all");
        let root_box = Some((f64::from(content.0), f64::from(content.1)));
        let written = {
            let _s = crate::pen::span::span("svg.write");
            serialized_inline_svg_in_box(node, color, env, (root_box, text)).ok()
        };
        if std::env::var_os("COUNT").is_some() {
            eprintln!("DRAW length {:?}", written.as_ref().map(|s| s.len()));
        }
        let vector = {
            let _s = crate::pen::span::span("svg.read");
            written.and_then(|svg| Vector::read(svg.as_bytes()))
        };
        let tiles: Vec<_> = vector
            .iter()
            .flat_map(|vector| {
                grid.tiles().into_iter().filter_map(|tile| {
                    let image = vector.drawing((grid.columns, grid.rows), tile, grid.unit)?;
                    let image = crate::image_with_opacity(image, opacity)?;
                    Some((image, grid.share(tile)))
                })
            })
            .collect();
        if let Some((_, old)) = drawings.insert(id.into(), (drawn, tiles.clone())) {
            old.into_iter()
                .for_each(|(image, _)| crate::raster::discard(image));
        }
        Some(tiles)
    }
}

/// The tiles of an inline drawing in `area`, which has `scale` pixels to one of its units,
/// and where they go.
pub(super) fn tiles(
    painter: &SharedPainter<'_>,
    model_node: &Value,
    values: &Values,
    (area, content, scale): (Rect, (f32, f32), f32),
    opacity: f32,
) -> Vec<(Image, Rect)> {
    let grid = Grid::of(area, scale, scale * painter.scale);
    let ink = (color_value(values, "color"), svg_text(values));
    painter
        .context
        .drawing_tiles((model_node, painter.env), grid, content, ink, opacity)
        .unwrap_or_default()
        .into_iter()
        .map(|(image, share)| (image, place(area, share)))
        .collect()
}

/// The same for the pixels of a window. A browser puts the drawing on whole device pixels
/// and scales it to them.
pub(super) fn picture(
    painter: &SharedPainter<'_>,
    model_node: &Value,
    values: &Values,
    (area, opacity): (Rect, f32),
    window: &Window,
) -> Vec<(Image, Rect)> {
    let device = window.scale_factor();
    let snapped = if crate::transform::active() {
        area
    } else {
        snap(area, device)
    };
    if snapped.is_empty() {
        return Vec::new();
    }
    let content = (
        f32::from(area.size.width) / painter.scale,
        f32::from(area.size.height) / painter.scale,
    );
    let scale = device * crate::transform::raster_stretch(area);
    tiles(
        painter,
        model_node,
        values,
        (snapped, content, scale),
        opacity,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(width: f32, height: f32) -> Rect {
        Bounds {
            origin: point(px(10.0), px(20.0)),
            size: size(px(width), px(height)),
        }
    }

    /// A wave of 2400px keeps its height and its last columns on a 2x screen.
    #[test]
    fn a_drawing_wider_than_a_texture_is_made_of_tiles() {
        let grid = Grid::of(area(2400.0, 10.0), 2.0, 2.0);
        assert_eq!((grid.columns, grid.rows, grid.unit), (4800, 20, 2.0));
        let tiles = grid.tiles();
        assert_eq!(tiles, [[0, 0, 4096, 20], [4096, 0, 704, 20]]);
        let last = place(area(2400.0, 10.0), grid.share(tiles[1]));
        assert_eq!(f32::from(last.origin.x), 10.0 + 2048.0);
        assert_eq!(f32::from(last.right()), 2410.0);

        let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='2400' height='10' \
                   viewBox='0 0 2400 10'><rect x='2390' width='10' height='10'/></svg>";
        let vector = Vector::read(svg.as_bytes()).expect("svg");
        let inked = |tile: Tile| {
            let image = vector.drawing((4800, 20), tile, 2.0).expect("tile");
            let pixels = image.as_bytes(0).expect("pixels").as_chunks::<4>().0;
            pixels.iter().filter(|pixel| pixel[3] == 255).count()
        };
        let counts: Vec<_> = tiles.into_iter().map(inked).collect();
        assert_eq!(counts, [0, 20 * 20]);
    }

    #[test]
    fn a_very_large_drawing_is_smaller_on_both_sides() {
        let grid = Grid::of(area(8192.0, 8192.0), 1.0, 1.0);
        assert_eq!((grid.columns, grid.rows, grid.unit), (4096, 4096, 0.5));
    }
}
