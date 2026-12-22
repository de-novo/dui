//! Emphasis marks beside each character (CSS Text Decoration 4 §3).
//!
//! The marks use the text's own font at half its size (§3.5), are centered over each
//! typographic character unit, and sit outside the text's ascent (`over`) or descent
//! (`under`). Separators, control and format characters and most punctuation get no mark
//! (§3.1). The extra line room that marks may need is a layout matter.

use crate::RValue;
use std::collections::BTreeMap;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_segmentation::UnicodeSegmentation;

type Values = BTreeMap<String, RValue>;

/// What a box's emphasis marks look like.
#[derive(Clone, Debug, PartialEq)]
pub struct Marks {
    /// The mark's text, one grapheme cluster.
    pub mark: String,
    /// `None` is the text color.
    pub color: Option<u32>,
    pub under: bool,
}

/// The mark character of a named shape, filled or open (§3.1).
fn shape(fill: &str, name: &str) -> Option<char> {
    let filled = match fill {
        "filled" => true,
        "open" => false,
        _ => return None,
    };
    Some(match (name, filled) {
        ("dot", true) => '\u{2022}',
        ("dot", false) => '\u{25E6}',
        ("circle", true) => '\u{25CF}',
        ("circle", false) => '\u{25CB}',
        ("double-circle", true) => '\u{25C9}',
        ("double-circle", false) => '\u{25CE}',
        ("triangle", true) => '\u{25B2}',
        ("triangle", false) => '\u{25B3}',
        ("sesame", true) => '\u{FE45}',
        ("sesame", false) => '\u{FE46}',
        _ => return None,
    })
}

fn keyword<'a>(values: &'a Values, name: &str) -> Option<&'a str> {
    match values.get(name) {
        Some(RValue::Keyword(value)) => Some(value),
        _ => None,
    }
}

/// The mark text of a `textEmphasisMark` value: a named shape or the first grapheme cluster
/// of a quoted string.
fn mark_text(value: &str) -> Option<String> {
    if let Some(text) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        return text.graphemes(true).next().map(str::to_owned);
    }
    let (fill, name) = value.split_once(' ')?;
    shape(fill, name).map(String::from)
}

impl Marks {
    pub fn new(values: &Values) -> Option<Self> {
        let mark = mark_text(keyword(values, "textEmphasisMark")?)?;
        let color = match values.get("textEmphasisColor") {
            Some(RValue::Color(color)) => Some(*color),
            _ => None,
        };
        let under = keyword(values, "textEmphasisPosition")
            .is_some_and(|position| position.split(' ').any(|word| word == "under"));
        Some(Self { mark, color, under })
    }
}

/// Whether the painter draws `property` with its value.
pub fn paints(values: &Values, property: &str) -> bool {
    match property {
        "textEmphasisMark" => keyword(values, property)
            .is_some_and(|value| value == "none" || mark_text(value).is_some()),
        "textEmphasisColor" => matches!(
            values.get(property),
            Some(RValue::Color(_)) | Some(RValue::Keyword(_))
        ),
        // `left` and `right` choose a side only in vertical lines.
        "textEmphasisPosition" => keyword(values, property).is_some(),
        _ => false,
    }
}

/// The characters of the Unicode punctuation categories that still get a mark (§3.1), as
/// Chrome draws them.
const MARKED_PUNCTUATION: &str = "#%&@\u{a7}\u{b6}\u{609}\u{60a}\u{66a}\u{2030}\u{2031}\
    \u{204a}\u{204b}\u{2053}\u{303d}\u{fe5f}\u{fe60}\u{fe6a}\u{fe6b}\u{ff03}\u{ff05}\u{ff06}\u{ff20}";

/// Whether a typographic character unit gets a mark (§3.1).
pub fn marked(cluster: &str) -> bool {
    cluster.chars().next().is_some_and(|ch| {
        MARKED_PUNCTUATION.contains(ch)
            || !matches!(
                ch.general_category_group(),
                GeneralCategoryGroup::Separator | GeneralCategoryGroup::Punctuation
            ) && !ch.is_control()
                && !matches!(
                    ch.general_category(),
                    unicode_properties::GeneralCategory::Format
                )
    })
}

/// The middle of each marked character unit, from the start of the line. `plain` is the
/// line without letter and word spacing and `shown` the same line with it: spacing goes
/// after a character and does not move its mark.
pub fn centers(
    plain: &gpui::LineLayout,
    shown: &gpui::LineLayout,
    text: &str,
    right_to_left: bool,
) -> Vec<f32> {
    let units: Vec<_> = text.grapheme_indices(true).collect();
    // The left edge of each unit that has a glyph: without and with spacing.
    let mut edges: Vec<(usize, f32, f32)> = Vec::new();
    let glyphs = plain.runs.iter().flat_map(|run| &run.glyphs);
    let moved = shown.runs.iter().flat_map(|run| &run.glyphs);
    for (glyph, moved) in glyphs.zip(moved) {
        let Some(unit) = units
            .partition_point(|&(start, _)| start <= glyph.index)
            .checked_sub(1)
        else {
            continue;
        };
        let (x, shown) = (f32::from(glyph.position.x), f32::from(moved.position.x));
        match edges.iter_mut().find(|edge| edge.0 == unit) {
            Some(edge) => (edge.1, edge.2) = (edge.1.min(x), edge.2.min(shown)),
            None => edges.push((unit, x, shown)),
        }
    }
    edges.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut centers = Vec::new();
    for (at, &(unit, x, shown)) in edges.iter().enumerate() {
        let end = edges
            .get(at + 1)
            .map_or(f32::from(plain.width), |next| next.1);
        // The units after this one without a glyph of their own are in its ligature.
        let joined = 1
            + (unit + 1..units.len())
                .take_while(|next| edges.iter().all(|edge| edge.0 != *next))
                .count();
        let part = (end - x).max(0.0) / joined as f32;
        for index in 0..joined {
            let place = if right_to_left {
                joined - 1 - index
            } else {
                index
            };
            if marked(units[unit + index].1) {
                centers.push(shown + part * (place as f32 + 0.5));
            }
        }
    }
    centers
}

/// The baseline of the marks of text with this baseline and this extent over and under it.
/// `mark` is the em box of the mark, in the font that draws it. Chrome keeps whole pixels
/// for it.
pub fn mark_baseline(baseline: f32, text: (f32, f32), mark: (f32, f32), under: bool) -> f32 {
    if under {
        baseline + text.1 + mark.0.ceil()
    } else {
        baseline - text.0 - mark.1.ceil()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_sit_against_the_em_box_as_chrome_draws_them() {
        // How far Chrome draws the marks over and under the baseline of the text. Arial splits
        // the em box in 1491 to 431, Hiragino Sans in 880 to 120. An open sesame of Arial
        // text comes from Hiragino Sans.
        let arial = |size: f32| (size * 0.775755, size * 0.224245);
        let hiragino = |size: f32| (size * 0.88, size * 0.12);
        for (text, mark, over, under) in [
            ((38.0, 10.0), arial(24.0), 44.0, 29.0),
            ((22.0, 6.0), arial(14.0), 26.0, 17.0),
            ((22.0, 6.0), hiragino(14.0), 24.0, 19.0),
            ((38.0, 10.0), hiragino(24.0), 41.0, 32.0),
            ((42.0, 6.0), hiragino(24.0), 45.0, 28.0),
            ((18.0, 2.0), hiragino(10.0), 20.0, 11.0),
        ] {
            assert_eq!(mark_baseline(100.0, text, mark, false), 100.0 - over);
            assert_eq!(mark_baseline(100.0, text, mark, true), 100.0 + under);
        }
    }

    fn values(styles: &[(&str, RValue)]) -> Values {
        styles
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect()
    }

    fn word(value: &str) -> RValue {
        RValue::Keyword(value.to_owned())
    }

    #[test]
    fn named_shapes_and_strings_give_one_mark() {
        assert_eq!(mark_text("filled dot").as_deref(), Some("\u{2022}"));
        assert_eq!(mark_text("open sesame").as_deref(), Some("\u{FE46}"));
        assert_eq!(
            mark_text("filled double-circle").as_deref(),
            Some("\u{25C9}")
        );
        assert_eq!(mark_text("\"*x\"").as_deref(), Some("*"));
        assert_eq!(mark_text("\"e\u{301}\"").as_deref(), Some("e\u{301}"));
        assert_eq!(mark_text("none"), None);
        assert_eq!(mark_text("filled star"), None);
    }

    #[test]
    fn marks_read_color_and_side() {
        let marks = Marks::new(&values(&[
            ("textEmphasisMark", word("open circle")),
            ("textEmphasisColor", RValue::Color(0xff0000ff)),
            ("textEmphasisPosition", word("under right")),
        ]))
        .unwrap();
        assert_eq!(marks.mark, "\u{25CB}");
        assert_eq!(marks.color, Some(0xff0000ff));
        assert!(marks.under);
        let current = Marks::new(&values(&[
            ("textEmphasisMark", word("filled circle")),
            ("textEmphasisColor", word("currentcolor")),
        ]))
        .unwrap();
        assert_eq!((current.color, current.under), (None, false));
        assert_eq!(
            Marks::new(&values(&[("textEmphasisMark", word("none"))])),
            None
        );
    }

    fn line(width: f32, glyphs: &[(usize, f32)]) -> gpui::LineLayout {
        gpui::LineLayout {
            width: gpui::px(width),
            runs: vec![gpui::ShapedRun {
                font_id: gpui::FontId(0),
                glyphs: glyphs
                    .iter()
                    .map(|&(index, x)| gpui::ShapedGlyph {
                        id: gpui::GlyphId(1),
                        index,
                        position: gpui::point(gpui::px(x), gpui::px(0.0)),
                        is_emoji: false,
                    })
                    .collect(),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn marks_are_over_the_middle_of_their_character() {
        // Arial 40px `שלום`: Chrome's dots are at 12, 28.5, 43 and 66.5.
        let hebrew = line(80.8, &[(6, 0.0), (4, 23.9), (2, 33.8), (0, 52.3)]);
        let at = centers(&hebrew, &hebrew, "שלום", true);
        for (center, chrome) in at.iter().zip([12.0, 28.5, 43.0, 66.5]) {
            assert!((center - chrome).abs() <= 0.6, "{at:?}");
        }
        assert_eq!(at.len(), 4);
        // Letter spacing of 20px: Chrome's marks over `ab` are at 11 and 53.5.
        let plain = line(44.5, &[(0, 0.0), (1, 22.25)]);
        let spaced = line(84.5, &[(0, 0.0), (1, 42.25)]);
        let at = centers(&plain, &spaced, "ab", false);
        assert!((at[0] - 11.0).abs() < 0.6 && (at[1] - 53.5).abs() < 0.6);
        // The two characters of a ligature share its advance.
        let ligature = line(20.0, &[(0, 0.0)]);
        assert_eq!(centers(&ligature, &ligature, "fi", false), [5.0, 15.0]);
    }

    #[test]
    fn separators_and_punctuation_get_no_mark() {
        assert!(marked("a") && marked("漢"));
        for unmarked in [" ", ",", "\u{3002}", "*", "(", "\u{2020}"] {
            assert!(!marked(unmarked), "{unmarked}");
        }
        // Chrome marks these although they are punctuation characters.
        for symbol in [
            "#", "%", "@", "&", "\u{a7}", "\u{b6}", "\u{2030}", "\u{ff05}",
        ] {
            assert!(marked(symbol), "{symbol}");
        }
        assert!(!marked("\u{3000}"));
        assert!(!marked("\u{200d}"));
        assert!(marked("1"));
        assert!(marked("$"));
    }
}
