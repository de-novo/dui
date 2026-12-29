//! Draws the glyphs of a shaped line, which may have been shaped at another size.

use gpui::{Bounds, Hsla, LineLayout, Pixels, Point, Window, point, px};

/// The steps between two glyph sizes of a line drawn at another size than it was shaped at,
/// to a doubling. Each size needs its own pictures of the glyphs, so a zoom takes few of them.
const STEPS: f32 = 8.0;

fn near_size(size: f32) -> f32 {
    ((size.log2() * STEPS).round() / STEPS).exp2()
}

/// Draws the glyphs of `line` at `scale` times their size from `baseline` on.
pub(super) fn paint(
    window: &mut Window,
    line: &LineLayout,
    baseline: Point<Pixels>,
    scale: f32,
    ink: Hsla,
) {
    let full = f32::from(line.font_size) * scale;
    let size = if scale == 1.0 {
        line.font_size
    } else {
        px(near_size(full))
    };
    // At a quarter-pixel tie Chrome takes the right sample for text.
    // Colour sprites instead use whole pixels with exact ties toward zero.
    let bias = if crate::transform::active() {
        px(0.)
    } else {
        px(crate::transform::TIE / window.scale_factor())
    };
    window.paint_layer(|window| {
        let shown = super::recording::shown(window);
        let top = baseline.y - line.ascent * scale;
        for run in &line.runs {
            let system = window.text_system();
            let largest = system.bounding_box(run.font_id, line.font_size).size;
            let largest = largest.map(|side| side * scale);
            for glyph in &run.glyphs {
                let place = point(
                    baseline.x + glyph.position.x * scale,
                    baseline.y + glyph.position.y * scale,
                );
                // As GPUI does, leave out a glyph whose room is out of sight.
                let room = Bounds::new(point(place.x, top), largest);
                if !room.intersects(&shown) {
                    continue;
                }
                // A glyph the atlas has no room for is left out, as GPUI leaves out its line.
                let _ = if glyph.is_emoji {
                    window.paint_emoji(place, run.font_id, glyph.id, size)
                } else {
                    window.paint_glyph(
                        point(place.x + bias, place.y),
                        run.font_id,
                        glyph.id,
                        size,
                        ink,
                    )
                };
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::near_size;

    #[test]
    fn a_zoom_takes_few_glyph_sizes_that_stay_near() {
        let mut sizes = Vec::new();
        for step in 0..1000 {
            let full = 2.0 + step as f32 * 0.03;
            let near = near_size(full);
            assert!((near / full - 1.0).abs() < 0.05, "{near} for {full}");
            if sizes.last() != Some(&near) {
                sizes.push(near);
            }
        }
        assert!(sizes.len() < 36, "{}", sizes.len());
    }
}
