//! `glyphPlacement: pixel`: glyphs that advance by whole device pixels and stand on them.
//!
//! Measured on Android 17 (layoutlib, Roboto at 11 to 21 sp, 1x and 2x): with hinting on
//! (Compose `TextMotion.Static`) every glyph advances by its own advance rounded to a device
//! pixel, while kerning keeps its fraction. Without `SUBPIXEL_TEXT_FLAG` each glyph is then
//! drawn at the nearest pixel. The pictures of the glyphs stay the same.

use dui_layout::WholeUnit;
use gpui::{LineLayout, Pixels, ShapedGlyphs, WindowTextSystem, px};

fn value(length: Pixels) -> f32 {
    f32::from(length)
}

fn rounded(length: f32, step: f32) -> f32 {
    if step > 0.0 && step.is_finite() {
        (length / step + 0.5).floor() * step
    } else {
        length
    }
}

fn copy(line: &LineLayout) -> LineLayout {
    LineLayout {
        runs: line.runs.clone(),
        ..*line
    }
}

/// The line with every advance a whole number of `unit`s, `pixel` being a device pixel and
/// `point` a CSS pixel in the units of the line. What the shaper added to the advance of a
/// character, such as kerning, stays beside whole device pixels. Whole points are counted
/// after it (measured in GTK with hinted font metrics).
pub(super) fn advances(
    line: &LineLayout,
    text: &str,
    system: &WindowTextSystem,
    unit: WholeUnit,
    (pixel, point): (f32, f32),
) -> LineLayout {
    let step = match unit {
        WholeUnit::DevicePixel => pixel,
        WholeUnit::Whole => point,
    };
    let own = |font, index: usize| {
        let ch = text.get(index..)?.chars().next()?;
        let advance = system.advance(font, line.font_size, ch).ok()?;
        Some(value(advance.width))
    };
    let mut places: Vec<(f32, Option<f32>)> = line
        .runs
        .iter()
        .flat_map(|run| {
            run.glyphs
                .iter()
                .map(|glyph| (value(glyph.position.x), own(run.font_id, glyph.index)))
        })
        .collect();
    places.push((value(line.width), None));
    if unit == WholeUnit::Whole {
        for at in 1..places.len() {
            places[at - 1].1 = Some(places[at].0 - places[at - 1].0);
        }
    }
    let changes = changes(&places, step);
    let mut glyph_changes = changes.iter().copied();
    let mut out = copy(line);
    for run in &mut out.runs {
        let mut glyphs = std::mem::take(&mut run.glyphs).into_vec();
        for (glyph, change) in glyphs.iter_mut().zip(&mut glyph_changes) {
            glyph.position.x += px(change);
        }
        run.glyphs = ShapedGlyphs::from_vec(glyphs);
    }
    out.width += px(changes.last().copied().unwrap_or(0.0));
    out
}

/// How far each place moves. A place is where a glyph starts, with the advance the font gives
/// its character; the last one is the end of the line.
fn changes(places: &[(f32, Option<f32>)], step: f32) -> Vec<f32> {
    let mut moved = 0.0;
    let mut out = vec![0.0];
    for pair in places.windows(2) {
        let shaped = pair[1].0 - pair[0].0;
        // A mark over the glyph before it, or part of a ligature, has no advance.
        if shaped > 0.0 {
            // A ligature, or a character in another form, has an advance of its own.
            let own = pair[0]
                .1
                .filter(|own| (own - shaped).abs() < own * 0.35)
                .unwrap_or(shaped);
            moved += rounded(own, step) - own;
        }
        out.push(moved);
    }
    out
}

/// The line with its glyphs on the device pixels when it starts at `origin`.
pub(super) fn placed(line: &LineLayout, origin: Pixels, device: f32) -> LineLayout {
    let step = device.recip();
    let mut out = copy(line);
    for run in &mut out.runs {
        let mut glyphs = std::mem::take(&mut run.glyphs).into_vec();
        for glyph in &mut glyphs {
            glyph.position.x = px(rounded(value(origin + glyph.position.x), step)) - origin;
        }
        run.glyphs = ShapedGlyphs::from_vec(glyphs);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Roboto at 14 px: `T` 8.35, `h` 7.71, `W` 12.43 before `A` 9.13 with a kerning of -0.3.
    #[test]
    fn advances_are_whole_and_kerning_is_not() {
        let at = |x: f32, own: f32| (x, Some(own));
        let places = [
            at(0.0, 8.35),
            at(8.35, 7.71),
            at(16.06, 12.43),
            at(28.19, 9.13),
            (37.32, None),
        ];
        let moved: Vec<f32> = places
            .iter()
            .zip(changes(&places, 1.0))
            .map(|(place, change)| place.0 + change)
            .collect();
        for (is, should) in moved.iter().zip([0.0, 8.0, 16.0, 27.7, 36.7]) {
            assert!((is - should).abs() < 1e-3, "{moved:?}");
        }
        // Half a pixel is a whole one of a screen with two for each.
        assert_eq!(rounded(8.35, 0.5), 8.5);
        assert_eq!(rounded(2.5, 1.0), 3.0);
    }
}
