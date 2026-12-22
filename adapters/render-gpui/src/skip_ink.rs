//! Gaps in underlines and overlines where the stroke would cross glyph ink.
//!
//! CSS Text Decoration 4 §2.6 (`text-decoration-skip-ink`): `auto` and `all` interrupt
//! underlines and overlines where they would cross a glyph outline, and also skip a small
//! distance on either side of it. Line-throughs are never interrupted. `auto` lets the user
//! agent leave some scripts alone; this painter keeps the strokes continuous across Han,
//! Hiragana, Katakana, Hangul and Bopomofo, where the spec notes that skipping is usually not
//! wanted, and interrupts them for every other script. `all` interrupts them everywhere.
//!
//! The outline is read from the coverage of the rasterized glyph at device resolution, the
//! same coverage the glyph itself is painted with.

use gpui::{PlatformTextSystem, RenderGlyphParams, ShapedLine, point};
use std::{cell::RefCell, collections::HashMap, sync::Arc};
use unicode_script::{Script, UnicodeScript};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skip {
    None,
    Auto,
    All,
}

impl Skip {
    pub fn parse(keyword: &str) -> Option<Self> {
        Some(match keyword {
            "none" => Self::None,
            "auto" => Self::Auto,
            "all" => Self::All,
            _ => return None,
        })
    }
}

/// Whether `auto` leaves the decoration continuous across a character.
fn continuous_for_auto(ch: char) -> bool {
    matches!(
        ch.script(),
        Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul | Script::Bopomofo
    )
}

/// Coverage below this alpha is anti-aliasing fringe, not ink.
const INK: u8 = 0x10;
const MAX_GLYPHS: usize = 4096;
const MAX_CACHED: usize = 2048;

struct Coverage {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    channels: usize,
    bytes: Vec<u8>,
}

impl Coverage {
    fn alpha(&self, col: i32, row: i32) -> u8 {
        let at = (row * self.width + col) as usize;
        self.bytes
            .get((at + 1) * self.channels - 1)
            .copied()
            .unwrap_or(0)
    }
}

thread_local! {
    static CACHE: RefCell<HashMap<RenderGlyphParams, Option<Arc<Coverage>>>> =
        RefCell::default();
}

fn coverage(fonts: &dyn PlatformTextSystem, params: &RenderGlyphParams) -> Option<Arc<Coverage>> {
    if let Some(hit) = CACHE.with(|cache| cache.borrow().get(params).cloned()) {
        return hit;
    }
    let read = || {
        let bounds = fonts.glyph_raster_bounds(params).ok()?;
        let (width, height) = (bounds.size.width.0, bounds.size.height.0);
        if width <= 0 || height <= 0 || width > 4096 || height > 4096 {
            return None;
        }
        let (_, bytes) = fonts.rasterize_glyph(params, bounds).ok()?;
        let count = width as usize * height as usize;
        let channels = if bytes.len() == count {
            1
        } else if bytes.len() == count * 4 {
            4
        } else {
            return None;
        };
        Some(Arc::new(Coverage {
            left: bounds.origin.x.0,
            top: bounds.origin.y.0,
            width,
            height,
            channels,
            bytes,
        }))
    };
    let result = read();
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() >= MAX_CACHED {
            cache.clear();
        }
        cache.insert(params.clone(), result.clone());
    });
    result
}

/// Merge spans that overlap or touch, after sorting them.
pub fn merge(mut spans: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f32, f32)> = Vec::new();
    for (start, end) in spans {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

/// Column runs, in device pixels from the coverage's left edge, that hold ink in rows
/// `first..last`.
fn inked_columns(coverage: &Coverage, first: i32, last: i32) -> Vec<(i32, i32)> {
    let (first, last) = (first.max(0), last.min(coverage.height));
    let mut runs = Vec::new();
    let mut open = None;
    for col in 0..coverage.width {
        let inked = (first..last).any(|row| coverage.alpha(col, row) >= INK);
        match (inked, open) {
            (true, None) => open = Some(col),
            (false, Some(start)) => {
                runs.push((start, col));
                open = None;
            }
            (true, Some(_)) | (false, None) => {}
        }
    }
    if let Some(start) = open {
        runs.push((start, coverage.width));
    }
    runs
}

/// The spans, in painted pixels from the start of the line, where a stroke covering `top` to
/// `bottom` below the line top would cross glyph ink, widened by `clearance` on each side.
#[allow(clippy::too_many_arguments)]
pub fn gaps(
    line: &ShapedLine,
    text: &str,
    fonts: &dyn PlatformTextSystem,
    device: f32,
    top: f32,
    bottom: f32,
    skip: Skip,
    clearance: f32,
) -> Vec<(f32, f32)> {
    if skip == Skip::None || device.is_nan() || device <= 0.0 || bottom <= top {
        return Vec::new();
    }
    let mut spans = Vec::new();
    let mut glyphs = 0;
    for run in &line.runs {
        for glyph in &run.glyphs {
            glyphs += 1;
            if glyphs > MAX_GLYPHS {
                return merge(spans);
            }
            let ch = text.get(glyph.index..).and_then(|rest| rest.chars().next());
            if skip == Skip::Auto && ch.is_some_and(continuous_for_auto) {
                continue;
            }
            let params = RenderGlyphParams {
                font_id: run.font_id,
                glyph_id: glyph.id,
                font_size: line.font_size,
                subpixel_variant: point(0, 0),
                scale_factor: device,
                is_emoji: glyph.is_emoji,
                subpixel_rendering: false,
                dilation: 0,
            };
            let Some(coverage) = coverage(fonts, &params) else {
                continue;
            };
            let x = f32::from(glyph.position.x) * device;
            let baseline = f32::from(line.ascent + glyph.position.y) * device;
            let origin_top = baseline + coverage.top as f32;
            let first = (top * device - origin_top).floor() as i32;
            let last = (bottom * device - origin_top).ceil() as i32;
            if last <= 0 || first >= coverage.height {
                continue;
            }
            let left = x + coverage.left as f32;
            for (start, end) in inked_columns(&coverage, first, last) {
                spans.push((
                    (left + start as f32) / device - clearance,
                    (left + end as f32) / device + clearance,
                ));
            }
        }
    }
    merge(spans)
}

/// The parts of `start..end` outside every gap.
pub fn kept(start: f32, end: f32, gaps: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut kept = Vec::new();
    let mut from = start;
    for &(gap_start, gap_end) in gaps {
        if gap_end <= from || gap_start >= end {
            continue;
        }
        if gap_start > from {
            kept.push((from, gap_start));
        }
        from = from.max(gap_end);
    }
    if from < end {
        kept.push((from, end));
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keywords_parse() {
        assert_eq!(Skip::parse("auto"), Some(Skip::Auto));
        assert_eq!(Skip::parse("all"), Some(Skip::All));
        assert_eq!(Skip::parse("none"), Some(Skip::None));
        assert_eq!(Skip::parse("ink"), None);
    }

    #[test]
    fn auto_keeps_ideographic_scripts_continuous() {
        for ch in ['漢', 'か', 'カ', '한', 'ㄅ'] {
            assert!(continuous_for_auto(ch), "{ch}");
        }
        for ch in ['g', 'ж', 'ي', '1'] {
            assert!(!continuous_for_auto(ch), "{ch}");
        }
    }

    #[test]
    fn spans_merge_and_cut_the_stroke() {
        assert_eq!(
            merge(vec![(5.0, 7.0), (1.0, 2.0), (1.5, 3.0), (7.0, 8.0)]),
            vec![(1.0, 3.0), (5.0, 8.0)]
        );
        assert_eq!(
            kept(0.0, 10.0, &[(-1.0, 1.0), (4.0, 5.0), (9.0, 12.0)]),
            vec![(1.0, 4.0), (5.0, 9.0)]
        );
        assert_eq!(kept(0.0, 10.0, &[]), vec![(0.0, 10.0)]);
        assert!(kept(0.0, 10.0, &[(-1.0, 11.0)]).is_empty());
    }

    #[test]
    fn inked_columns_read_only_the_band_rows() {
        // Two rows: the top row is inked at columns 0 and 2, the bottom row at 1 only.
        let coverage = Coverage {
            left: 0,
            top: 0,
            width: 3,
            height: 2,
            channels: 1,
            bytes: vec![255, 0, 255, 0, 255, 0],
        };
        assert_eq!(inked_columns(&coverage, 0, 1), vec![(0, 1), (2, 3)]);
        assert_eq!(inked_columns(&coverage, 1, 2), vec![(1, 2)]);
        assert_eq!(inked_columns(&coverage, 0, 2), vec![(0, 3)]);
        assert!(inked_columns(&coverage, 2, 5).is_empty());
        // Four channels keep the alpha last; faint fringe is not ink.
        let color = Coverage {
            left: 0,
            top: 0,
            width: 2,
            height: 1,
            channels: 4,
            bytes: vec![9, 9, 9, 255, 9, 9, 9, 4],
        };
        assert_eq!(inked_columns(&color, 0, 1), vec![(0, 1)]);
    }
}
