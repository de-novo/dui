//! Replace advances only at proven font boundaries. A line with a page face
//! and a system face must break like the very same spans on separate lines.

use gpui::{FontId, GlyphId, LineLayout, ShapedGlyphs, ShapedLine, px};
use std::ops::Range;

pub(super) fn measured(
    line: &ShapedLine,
    selected: &[Range<usize>],
    id: FontId,
    mut measure: impl FnMut(&str) -> Option<f32>,
) -> Option<LineLayout> {
    let mut width_of = |text: &str| measure(text).filter(|w| w.is_finite() && *w > 0.0);
    let own = |run: &gpui::ShapedRun| {
        run.font_id == id && run.glyphs.iter().all(|g| g.id != GlyphId(0) && !g.is_emoji)
    };
    // Do not change GPUI's cache. Other family lists use the same font file.
    let mut runs = line.runs.clone();
    let width = if matches!(selected, [range] if *range == (0..line.text.len())) {
        if !runs.iter().all(own) {
            return None;
        }
        width_of(&line.text)?
    } else {
        let glyphs = line
            .runs
            .iter()
            .flat_map(|run| {
                run.glyphs
                    .iter()
                    .map(move |g| (g.index, g.position.x, run.font_id, g.id, g.is_emoji))
            })
            .collect::<Vec<_>>();
        // A logical byte boundary must also be a visual boundary. Do not
        // approximate bidirectional reordering or split a shaped cluster.
        if !glyphs.is_sorted_by_key(|g| g.0) {
            return None;
        }
        let mut changes = Vec::with_capacity(selected.len());
        for range in selected {
            let first = glyphs.partition_point(|g| g.0 < range.start);
            let next = glyphs.partition_point(|g| g.0 < range.end);
            let start = glyphs.get(first)?;
            if start.0 != range.start
                || first == next
                || glyphs[first..next]
                    .iter()
                    .any(|g| g.2 != id || g.3 == GlyphId(0) || g.4)
            {
                return None;
            }
            let end = if range.end == line.text.len() {
                line.width
            } else {
                let following = glyphs.get(next)?;
                if following.0 != range.end {
                    return None;
                }
                following.1
            };
            let original = f32::from(end - start.1);
            if !original.is_finite() || original <= 0.0 {
                return None;
            }
            let measured = width_of(line.text.get(range.clone())?)?;
            changes.push((range.end, measured - original));
        }
        let width = f32::from(line.width) + changes.iter().map(|(_, delta)| delta).sum::<f32>();
        if !width.is_finite() || width <= 0.0 {
            return None;
        }
        let mut changes = changes.into_iter().peekable();
        let mut offset = 0.0;
        for run in &mut runs {
            let mut glyphs = std::mem::take(&mut run.glyphs).into_vec();
            for glyph in &mut glyphs {
                while let Some((_, delta)) = changes.next_if(|(end, _)| *end <= glyph.index) {
                    offset += delta;
                }
                glyph.position.x += px(offset);
            }
            run.glyphs = ShapedGlyphs::from_vec(glyphs);
        }
        width
    };
    Some(LineLayout {
        width: px(width),
        runs,
        font_size: line.font_size,
        ascent: line.ascent,
        descent: line.descent,
        len: line.len,
    })
}
