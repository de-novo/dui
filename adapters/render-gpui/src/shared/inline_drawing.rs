//! Inline SVG drawings as pixels. A drawing wider or taller than a texture is made of tiles,
//! so it stays as sharp and as large as a small one.

use super::{
    context::SharedPaintContext,
    font_families::svg_text,
    images::Image,
    painter::SharedPainter,
    radii::{EllipticalRadii, circular_radii, snap},
    style_values::{Rect, Values, color_value},
};
use crate::{
    RenderEnv,
    inline_svg::RootText,
    raster::MAX_SIDE,
    serialized_inline_svg_in_box,
    vector_image::{Sheet, Vector},
};
use gpui::{Bounds, Window, point, px, size};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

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
/// The inline SVG drawings of a page.
#[derive(Default)]
pub(super) struct InlineSvgDrawings {
    /// By node id, at the last zoom level each was drawn at.
    ready: BTreeMap<String, (Drawn, Vec<(Image, Share)>)>,
    /// Those that are drawn under a transform, by node id, with the content box each was read
    /// for.
    read: BTreeMap<String, ([u32; 2], Arc<Vector>)>,
    /// The one that is not ready yet.
    begun: Option<(String, Drawn, Begun)>,
}

/// A drawing in the making. A large one takes longer than a frame has, so a card can wait for
/// the next frame between two of its elements.
struct Begun {
    vector: Vector,
    grid: Grid,
    opacity: f32,
    ready: Vec<(Image, Share)>,
    /// The next tile so far.
    sheet: Option<Sheet>,
}

impl Begun {
    fn new(vector: Vector, grid: Grid, opacity: f32) -> Self {
        Self {
            vector,
            grid,
            opacity,
            ready: Vec::new(),
            sheet: None,
        }
    }

    /// Draws on, one element at least, until all is ready or `late`. Returns whether it is
    /// ready.
    fn go_on(&mut self, late: impl Fn() -> bool) -> bool {
        let grid = self.grid;
        for tile in grid.tiles().into_iter().skip(self.ready.len()) {
            let whole = (grid.columns, grid.rows);
            let begun = self.sheet.take();
            let Some(mut sheet) = begun.or_else(|| self.vector.begin(whole, tile, grid.unit))
            else {
                // Nothing can be drawn at this size.
                self.ready.clear();
                return true;
            };
            if !self.vector.go_on(&mut sheet, &late) {
                self.sheet = Some(sheet);
                return false;
            }
            let image = sheet.sprite();
            let image = image.and_then(|image| crate::image_with_opacity(image, self.opacity));
            self.ready
                .extend(image.map(|image| (image, grid.share(tile))));
        }
        true
    }
}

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
    fn vector(
        &self,
        (node, env): (&Value, &RenderEnv),
        id: &str,
        (width, height): (f32, f32),
        (color, text): (Option<u32>, RootText),
    ) -> Option<Vector> {
        let root_box = Some((f64::from(width), f64::from(height)));
        let whole = self.whole_drawing(id, node);
        let svg = serialized_inline_svg_in_box(&whole, color, env, (root_box, text)).ok()?;
        Vector::read(svg.as_bytes())
    }

    /// The drawing for a content box of `content` CSS pixels, read once.
    fn read_drawing(
        &self,
        (node, env): (&Value, &RenderEnv),
        content: (f32, f32),
        ink: (Option<u32>, RootText),
    ) -> Option<Arc<Vector>> {
        let id = node.get("id")?.as_str()?;
        let known = [content.0.to_bits(), content.1.to_bits()];
        if let Some((of, vector)) = self.inline_svg.borrow().read.get(id)
            && *of == known
        {
            return Some(vector.clone());
        }
        let vector = Arc::new(self.vector((node, env), id, content, ink)?);
        let mut drawings = self.inline_svg.borrow_mut();
        drawings.read.insert(id.into(), (known, vector.clone()));
        Some(vector)
    }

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
        if let Some((known, tiles)) = drawings.ready.get(id)
            && *known == drawn
        {
            return Some(tiles.clone());
        }
        let begun = drawings
            .begun
            .take()
            .filter(|(of, known, _)| of == id && *known == drawn)
            .map(|(_, _, begun)| begun);
        let begun = begun.or_else(|| {
            let vector = self.vector((node, env), id, content, (color, text))?;
            Some(Begun::new(vector, grid, opacity))
        });
        let mut tiles = Vec::new();
        if let Some(mut begun) = begun {
            if !begun.go_on(crate::turns::late) {
                drawings.begun = Some((id.into(), drawn, begun));
                crate::turns::again();
                return None;
            }
            tiles = begun.ready;
        }
        if let Some((_, old)) = drawings.ready.insert(id.into(), (drawn, tiles.clone())) {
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

/// Paints an inline drawing at the pixels of the window onto which a transform puts it, so that
/// no edge of it is resampled. `false` when it has to be drawn by itself first: without a
/// transform, under a perspective, and when it takes longer than a frame has.
pub(super) fn through_transform(
    painter: &SharedPainter<'_>,
    model_node: &Value,
    values: &Values,
    (area, radii, opacity): (Rect, EllipticalRadii, f32),
    window: &mut Window,
) -> bool {
    if !crate::transform::active() || crate::color_filter::filtering() {
        return false;
    }
    let Some(corners) = circular_radii(area, radii) else {
        return false;
    };
    let unit = painter.scale;
    let content = (
        f32::from(area.size.width) / unit,
        f32::from(area.size.height) / unit,
    );
    let ink = (color_value(values, "color"), svg_text(values));
    let of = (model_node, painter.env);
    let Some(vector) = painter.context.read_drawing(of, content, ink) else {
        return false;
    };
    let device = window.scale_factor();
    let scale = crate::transform::raster_stretch(area) * device * unit;
    if !vector.is_quick(content, scale) {
        return false;
    }
    let key = vec![
        Arc::as_ptr(&vector) as usize as u64,
        u64::from(opacity.to_bits()),
    ];
    let area = if painter.context.web {
        crate::transform::onto_pixels_inside(area, device)
    } else {
        area
    };
    let drawn = vector.clone();
    crate::transform::drawing(
        window,
        (area, corners),
        area,
        (key, vector),
        |onto, size| {
            let mut pixels = drawn.through(content, onto.pre_scale(unit, unit), size)?;
            crate::paint_images::fade(&mut pixels, opacity);
            Some(pixels)
        },
    )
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
            let pixels = vector.at_once((4800, 20), tile, 2.0);
            let pixels = pixels.as_chunks::<4>().0;
            pixels.iter().filter(|pixel| pixel[3] == 255).count()
        };
        let counts: Vec<_> = tiles.into_iter().map(inked).collect();
        assert_eq!(counts, [0, 20 * 20]);
    }

    #[test]
    fn a_drawing_made_in_parts_is_the_whole_one() {
        let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='300' height='200' \
                   viewBox='7 3 300 200'><circle cx='140' cy='99' r='90' fill='#c08'/>\
                   <g transform='rotate(9) scale(1.1)'><path d='M3 8 C80 190 220 -30 290 187' \
                   stroke='#07a9' stroke-width='7' fill='none'/><g opacity='.4'>\
                   <rect x='33.3' y='20' width='90' height='61' rx='9'/></g></g>\
                   <mask id='m' maskUnits='userSpaceOnUse' x='-90' y='9' width='500' height='150'>\
                   <circle cx='150' cy='80' r='77' fill='#fff'/></mask><g mask='url(#m)'>\
                   <path d='M-60 30 L310 60 L90 190 Z' fill='#0a6'/></g>\
                   <path d='M9 50 H200' fill='red'/>\
                   <path d='M0 200 L300 0' stroke='black' stroke-width='.3'/></svg>";
        let read = || Vector::read(svg.as_bytes()).expect("svg");
        let grid = Grid::of(area(300.0, 200.0), 3.7, 3.7);
        let tile = grid.tiles()[0];
        let mut begun = Begun::new(read(), grid, 1.0);
        let mut runs = 1;
        while !begun.go_on(|| true) {
            runs += 1;
        }
        assert_eq!(runs, 5, "one for each element");
        // All at once, as the library draws it.
        let size = (grid.columns, grid.rows);
        let whole = read().at_once(size, tile, grid.unit);
        let made = begun.ready[0].0.as_bytes(0).expect("pixels");
        let apart = made.iter().zip(&whole).filter(|(a, b)| a != b).count();
        let most = made.iter().zip(&whole).map(|(a, b)| a.abs_diff(*b)).max();
        assert_eq!((apart, most), (0, Some(0)), "of {}", whole.len());
    }

    #[test]
    fn a_very_large_drawing_is_smaller_on_both_sides() {
        let grid = Grid::of(area(8192.0, 8192.0), 1.0, 1.0);
        assert_eq!((grid.columns, grid.rows, grid.unit), (4096, 4096, 0.5));
    }
}
