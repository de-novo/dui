//! GPUI can give a missing glyph to each scalar of an emoji sequence.
//! Reserve one cell and keep one missing glyph for coverage and paint.
use dui_layout::shaped_text::{emoji_clusters, emoji_em};
use gpui::{GlyphId, LineLayout, ShapedGlyphs, ShapedLine, px};
use std::sync::Arc;

pub(super) fn reserve(line: &mut ShapedLine) {
    if !crate::installed_fonts::web_fonts()
        || line.text.is_ascii()
        || !line
            .runs
            .iter()
            .flat_map(|r| &r.glyphs)
            .any(|g| g.id == GlyphId(0))
    {
        return;
    }
    let clusters: Vec<_> = emoji_clusters(&line.text).collect();
    if clusters.is_empty() {
        return;
    }
    let glyphs: Vec<_> = line.runs.iter().flat_map(|r| &r.glyphs).collect();
    let mut cells = Vec::new();
    let mut i = 0;
    while i < glyphs.len() {
        let at = glyphs[i].index;
        let cluster = clusters.partition_point(|r| r.end <= at);
        let Some(range) = clusters.get(cluster).filter(|r| r.contains(&at)) else {
            i += 1;
            continue;
        };
        let first = i;
        while i < glyphs.len() && range.contains(&glyphs[i].index) {
            i += 1;
        }
        // A page font or a late system fallback may actually draw it.
        if glyphs[first..i].iter().any(|g| g.id == GlyphId(0)) {
            let end = glyphs.get(i).map_or(line.width, |g| g.position.x);
            cells.push((first..i, end - glyphs[first].position.x));
        }
    }
    if cells.is_empty() {
        return;
    }
    let advance = px(emoji_em(f32::from(line.font_size).into()).round() as f32);
    let mut cells = cells.into_iter().peekable();
    let mut runs = line.runs.clone();
    let mut offset = px(0.);
    let mut index = 0;
    let mut skip_to = 0;
    for run in &mut runs {
        let mut glyphs = std::mem::take(&mut run.glyphs).into_vec();
        glyphs.retain_mut(|glyph| {
            let at = index;
            index += 1;
            if at < skip_to {
                return false;
            }
            glyph.position.x += offset;
            if let Some((range, old)) = cells.next_if(|(r, _)| r.start == at) {
                glyph.id = GlyphId(0);
                offset += advance - old;
                skip_to = range.end;
            }
            true
        });
        run.glyphs = ShapedGlyphs::from_vec(glyphs);
    }
    runs.retain(|run| !run.glyphs.is_empty());
    **line = Arc::new(LineLayout {
        width: line.width + offset,
        runs,
        font_size: line.font_size,
        ascent: line.ascent,
        descent: line.descent,
        len: line.len,
    });
}
