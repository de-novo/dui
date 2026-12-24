//! Gaps in underlines and overlines where the stroke would cross glyph ink.
//!
//! CSS Text Decoration 4 §2.6 (`text-decoration-skip-ink`): `auto` and `all` interrupt
//! underlines and overlines where they would cross a glyph outline, and also skip a small
//! distance on either side of it. Line-throughs are never interrupted. `auto` lets the user
//! agent leave some scripts alone; this painter keeps the strokes continuous across Han,
//! Hiragana, Katakana, Hangul and Bopomofo, where the spec notes that skipping is usually not
//! wanted, across the symbols used with them and across slashes and low lines, and interrupts
//! them for everything else. `all` interrupts them everywhere.
//!
//! The outline is read from the coverage of the glyph, rasterized several times larger than it
//! is painted, so its edges are known to a fraction of a device pixel. At the painted size the
//! antialiased fringe would widen every gap and touch strokes the outline stays clear of.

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

/// Symbols and punctuation of no script that `auto` leaves alone in Chrome: those that stand
/// among ideographs, and pictures. Found with a line through each character.
#[rustfmt::skip]
const CONTINUOUS_SYMBOLS: &[(char, char)] = &[
    ('\u{2020}', '\u{2021}'), ('\u{2030}', '\u{2030}'), ('\u{203b}', '\u{203c}'), ('\u{2042}', '\u{2042}'),
    ('\u{2047}', '\u{2049}'), ('\u{2051}', '\u{2051}'), ('\u{2100}', '\u{2100}'), ('\u{2103}', '\u{2103}'),
    ('\u{2105}', '\u{2105}'), ('\u{2109}', '\u{210a}'), ('\u{2113}', '\u{2113}'), ('\u{2116}', '\u{2116}'),
    ('\u{2121}', '\u{2121}'), ('\u{212b}', '\u{212b}'), ('\u{213b}', '\u{213b}'), ('\u{2150}', '\u{2152}'),
    ('\u{2156}', '\u{215a}'), ('\u{2160}', '\u{216b}'), ('\u{2170}', '\u{217b}'), ('\u{217f}', '\u{217f}'),
    ('\u{2189}', '\u{2189}'), ('\u{2194}', '\u{2195}'), ('\u{2307}', '\u{2307}'), ('\u{2312}', '\u{2312}'),
    ('\u{231a}', '\u{231b}'), ('\u{23be}', '\u{23cc}'), ('\u{23ce}', '\u{23ce}'), ('\u{23e9}', '\u{23ec}'),
    ('\u{23f0}', '\u{23f0}'), ('\u{23f3}', '\u{23f3}'), ('\u{2423}', '\u{2423}'), ('\u{2460}', '\u{2492}'),
    ('\u{249c}', '\u{24ff}'), ('\u{2594}', '\u{2594}'), ('\u{25a0}', '\u{25a2}'), ('\u{25aa}', '\u{25ab}'),
    ('\u{25b1}', '\u{25b3}'), ('\u{25b6}', '\u{25b7}'), ('\u{25bc}', '\u{25bd}'), ('\u{25c0}', '\u{25c1}'),
    ('\u{25c6}', '\u{25c7}'), ('\u{25c9}', '\u{25c9}'), ('\u{25cb}', '\u{25cc}'), ('\u{25ce}', '\u{25d3}'),
    ('\u{25e2}', '\u{25e6}'), ('\u{25ef}', '\u{25ef}'), ('\u{25fd}', '\u{25fe}'), ('\u{2600}', '\u{2603}'),
    ('\u{2605}', '\u{2606}'), ('\u{260e}', '\u{260e}'), ('\u{2614}', '\u{2617}'), ('\u{261d}', '\u{261d}'),
    ('\u{2620}', '\u{2620}'), ('\u{2640}', '\u{2640}'), ('\u{2642}', '\u{2642}'), ('\u{2648}', '\u{2653}'),
    ('\u{2660}', '\u{266f}'), ('\u{2672}', '\u{267d}'), ('\u{267f}', '\u{267f}'), ('\u{2693}', '\u{2693}'),
    ('\u{2695}', '\u{2696}'), ('\u{26a0}', '\u{26a1}'), ('\u{26a7}', '\u{26a7}'), ('\u{26aa}', '\u{26ab}'),
    ('\u{26bd}', '\u{26be}'), ('\u{26c4}', '\u{26c5}'), ('\u{26ce}', '\u{26ce}'), ('\u{26d3}', '\u{26d4}'),
    ('\u{26ea}', '\u{26ea}'), ('\u{26f2}', '\u{26f3}'), ('\u{26f5}', '\u{26f5}'), ('\u{26f9}', '\u{26fa}'),
    ('\u{26fd}', '\u{26fd}'), ('\u{2705}', '\u{2705}'), ('\u{2708}', '\u{2708}'), ('\u{270a}', '\u{270d}'),
    ('\u{2713}', '\u{2713}'), ('\u{271a}', '\u{271a}'), ('\u{2728}', '\u{2728}'), ('\u{273f}', '\u{2740}'),
    ('\u{2744}', '\u{2744}'), ('\u{274c}', '\u{274c}'), ('\u{274e}', '\u{274e}'), ('\u{2753}', '\u{2757}'),
    ('\u{2763}', '\u{2764}'), ('\u{2776}', '\u{277f}'), ('\u{2795}', '\u{2797}'), ('\u{27a1}', '\u{27a1}'),
    ('\u{27b0}', '\u{27b0}'), ('\u{27bf}', '\u{27bf}'), ('\u{2b1a}', '\u{2b1c}'), ('\u{2b50}', '\u{2b50}'),
    ('\u{2b55}', '\u{2b55}'), ('\u{2e80}', '\u{3029}'), ('\u{3031}', '\u{31ef}'), ('\u{3200}', '\u{33ff}'),
    ('\u{fe10}', '\u{fe12}'), ('\u{fe19}', '\u{fe6b}'), ('\u{ff01}', '\u{ff0c}'), ('\u{ff0e}', '\u{ff1a}'),
    ('\u{ff1d}', '\u{ff1d}'), ('\u{ff1f}', '\u{ffee}'), ('\u{1f004}', '\u{1f004}'), ('\u{1f0cf}', '\u{1f0cf}'),
    ('\u{1f100}', '\u{1f100}'), ('\u{1f110}', '\u{1f129}'), ('\u{1f130}', '\u{1f149}'), ('\u{1f150}', '\u{1f169}'),
    ('\u{1f170}', '\u{1f189}'), ('\u{1f18e}', '\u{1f18e}'), ('\u{1f191}', '\u{1f19a}'), ('\u{1f1e6}', '\u{1f6fc}'),
];

/// Whether `auto` leaves the decoration continuous across a character: East Asian text, and
/// the strokes that nearly every line would cross on their whole length.
fn continuous_for_auto(ch: char) -> bool {
    matches!(ch, '/' | '\\' | '_')
        || matches!(
            ch.script(),
            Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul | Script::Bopomofo
        )
        || CONTINUOUS_SYMBOLS
            .iter()
            .any(|&(first, last)| (first..=last).contains(&ch))
}

/// Pixels at least half covered are inside the outline.
const INK: u8 = 0x80;
/// Pixels with at least this coverage are inside on all sides.
const FULL: u8 = 0xf8;
/// How much larger than painted a glyph is rasterized, and the em size at which that stops.
const FINE: f32 = 8.0;
const FINE_EM: f32 = 768.0;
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

/// The columns, in device pixels from the coverage's left edge, from the first to the last
/// that holds ink between `top` and `bottom`, in pixels below the coverage's top edge. Chrome
/// opens one gap for a glyph, also between its two legs.
///
/// A stroke that only covers part of a row crosses an outline that ends in this row when the
/// outline reaches into that part. The coverage tells how far it reaches.
fn inked_columns(coverage: &Coverage, top: f32, bottom: f32) -> Option<(i32, i32)> {
    let last_row = coverage.height - 1;
    let (first, last) = (top.floor() as i32, bottom.ceil() as i32 - 1);
    let (before, after) = (top - first as f32, (last + 1) as f32 - bottom);
    let full = |col, row| (0..=last_row).contains(&row) && coverage.alpha(col, row) >= FULL;
    let crossed = |col: i32, row: i32| {
        let alpha = coverage.alpha(col, row);
        let reach = f32::from(alpha) / 255.0;
        if row == first && full(col, row - 1) && alpha < FULL {
            reach > before
        } else if row == last && full(col, row + 1) && alpha < FULL {
            reach > after
        } else {
            alpha >= INK
        }
    };
    let mut inked = (0..coverage.width)
        .filter(|&col| (first.max(0)..=last.min(last_row)).any(|row| crossed(col, row)));
    let start = inked.next()?;
    Some((start, inked.next_back().unwrap_or(start) + 1))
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
    let em = f32::from(line.font_size) * device;
    let fine = device * (FINE_EM / em.max(1.0)).floor().clamp(1.0, FINE);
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
                scale_factor: fine,
                is_emoji: glyph.is_emoji,
                subpixel_rendering: false,
                dilation: 0,
            };
            let Some(coverage) = coverage(fonts, &params) else {
                continue;
            };
            let x = f32::from(glyph.position.x) * fine;
            let baseline = f32::from(line.ascent + glyph.position.y) * fine;
            let origin_top = baseline + coverage.top as f32;
            let (top, bottom) = (top * fine - origin_top, bottom * fine - origin_top);
            if bottom <= 0.0 || top >= coverage.height as f32 {
                continue;
            }
            let left = x + coverage.left as f32;
            if let Some((start, end)) = inked_columns(&coverage, top, bottom) {
                spans.push((
                    (left + start as f32) / fine - clearance,
                    (left + end as f32) / fine + clearance,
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
        for ch in [
            '漢', 'か', 'カ', '한', 'ㄅ', '。', 'ー', 'Ａ', '①', '★', '/', '\\', '_',
        ] {
            assert!(continuous_for_auto(ch), "{ch}");
        }
        for ch in ['g', 'ж', 'ي', '1', '-', '—', '|', '→', '…'] {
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
        assert_eq!(inked_columns(&coverage, 0.0, 1.0), Some((0, 3)));
        assert_eq!(inked_columns(&coverage, 1.0, 2.0), Some((1, 2)));
        assert_eq!(inked_columns(&coverage, 0.0, 2.0), Some((0, 3)));
        assert_eq!(inked_columns(&coverage, 2.0, 5.0), None);
        // Chrome keeps the line of Arial 20px with an offset of 4.22px whole: a descender ends
        // 4.21px below the baseline. The coverage of its last row tells the same.
        let descender = Coverage {
            left: 0,
            top: 0,
            width: 1,
            height: 2,
            channels: 1,
            bytes: vec![255, 171],
        };
        assert_eq!(inked_columns(&descender, 1.76, 9.0), None);
        assert_eq!(inked_columns(&descender, 1.6, 9.0), Some((0, 1)));
        // Four channels keep the alpha last; faint fringe is not ink.
        let color = Coverage {
            left: 0,
            top: 0,
            width: 2,
            height: 1,
            channels: 4,
            bytes: vec![9, 9, 9, 255, 9, 9, 9, 4],
        };
        assert_eq!(inked_columns(&color, 0.0, 1.0), Some((0, 1)));
    }
}
