//! Fit only spans with established face and cluster boundaries. Keep the
//! packaged outlines intact and translate marks together with their base.

use gpui::{FontId, GlyphId, LineLayout, ShapedGlyph, ShapedGlyphs, ShapedLine, px};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

struct Glyph<'a> {
    shaped: &'a ShapedGlyph,
    face: FontId,
    cluster: usize,
}

impl Glyph<'_> {
    fn x(&self) -> f32 {
        self.shaped.position.x.into()
    }
}

/// Distribute a span's change across its cluster origins. Moving just the
/// following face can put it before the last glyph of a shrinking span.
/// Preserve the final cell when shrinking against another face.
fn place(
    glyphs: &[Glyph<'_>],
    end: f32,
    width: f32,
    following: bool,
    offsets: &mut [f32],
) -> Option<f32> {
    let x = glyphs.first()?.x();
    let original = end - x;
    if !original.is_finite() || original <= 0.0 || !width.is_finite() || width <= 0.0 {
        return None;
    }
    let delta = width - original;
    let last = glyphs.last()?.cluster;
    let last_x = glyphs[glyphs.partition_point(|g| g.cluster < last)].x();
    if !(x..end).contains(&last_x) {
        return None;
    }
    let extent = if following && delta < 0.0 {
        last_x - x
    } else {
        original
    };
    if extent + delta <= 0.0 {
        return None;
    }
    let mut index = 0;
    let mut previous = x;
    for group in glyphs.chunk_by(|a, b| a.cluster == b.cluster) {
        let origin = group[0].x();
        if !(previous..end).contains(&origin) {
            return None;
        }
        previous = origin;
        let shift = (origin - x) / extent * delta;
        offsets[index..index + group.len()].fill(shift);
        index += group.len();
    }
    Some(delta)
}

pub(super) fn measured(
    line: &ShapedLine,
    selected: &[Range<usize>],
    id: FontId,
    mut measure: impl FnMut(&str) -> Option<f32>,
) -> Option<LineLayout> {
    // A logical span must also be a visual span. Never split a grapheme or
    // a ligature, and leave reordered runs to the packaged shaper.
    let mut glyphs = Vec::new();
    let mut starts = line.text.grapheme_indices(true).map(|(i, _)| i).peekable();
    let mut cluster = 0;
    for run in &line.runs {
        for shaped in &run.glyphs {
            while let Some(start) = starts.next_if(|&i| i <= shaped.index) {
                cluster = start;
            }
            glyphs.push(Glyph {
                shaped,
                face: run.font_id,
                cluster,
            });
        }
    }
    if !glyphs.is_sorted_by_key(|g| g.shaped.index) {
        return None;
    }
    let boundary = |byte: usize| {
        if byte == line.text.len() {
            return Some(glyphs.len());
        }
        let index = glyphs.partition_point(|g| g.shaped.index < byte);
        let item = glyphs.get(index)?;
        (item.shaped.index == byte && item.cluster == byte).then_some(index)
    };
    let mut offsets = vec![0.0; glyphs.len()];
    let mut prior = 0;
    let mut total = 0.0;
    for range in selected {
        let first = boundary(range.start)?;
        let next = boundary(range.end)?;
        let span = glyphs.get(first..next)?;
        if span.is_empty()
            || span
                .iter()
                .any(|g| g.face != id || g.shaped.id == GlyphId(0) || g.shaped.is_emoji)
        {
            return None;
        }
        let following = glyphs.get(next);
        let end = following.map_or_else(|| f32::from(line.width), Glyph::x);
        let width = measure(line.text.get(range.clone())?)?;
        let delta = place(
            span,
            end,
            width,
            following.is_some(),
            &mut offsets[first..next],
        )?;
        for value in &mut offsets[prior..next] {
            *value += total;
        }
        total += delta;
        prior = next;
    }
    offsets[prior..].fill(total);
    let width = f32::from(line.width) + total;
    if !width.is_finite() || width <= 0.0 {
        return None;
    }
    // GPUI can share a cached layout between different CSS family lists.
    let mut runs = line.runs.clone();
    let mut shifts = offsets.into_iter();
    for run in &mut runs {
        let mut glyphs = std::mem::take(&mut run.glyphs).into_vec();
        for glyph in &mut glyphs {
            glyph.position.x += px(shifts.next()?);
        }
        run.glyphs = ShapedGlyphs::from_vec(glyphs);
    }
    Some(LineLayout {
        width: px(width),
        runs,
        font_size: line.font_size,
        ascent: line.ascent,
        descent: line.descent,
        len: line.len,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::point;

    #[test]
    fn an_offset_mark_moves_with_its_base() {
        let shaped = [(0, 0.0), (1, 10.0), (2, 8.0), (4, 20.0)].map(|(index, x)| ShapedGlyph {
            index,
            position: point(px(x), px(0.0)),
            id: GlyphId(1),
            is_emoji: false,
        });
        let items = shaped
            .iter()
            .zip([0, 1, 1, 4])
            .map(|(shaped, cluster)| Glyph {
                shaped,
                face: FontId(0),
                cluster,
            })
            .collect::<Vec<_>>();
        let mut shifts = [0.0; 4];
        assert_eq!(place(&items, 30.0, 36.0, true, &mut shifts), Some(6.0));
        assert_eq!(shifts, [0.0, 2.0, 2.0, 4.0]);
        assert_eq!(place(&items, 30.0, 24.0, true, &mut shifts), Some(-6.0));
        assert_eq!(shifts, [0.0, -3.0, -3.0, -6.0]);
    }
}
