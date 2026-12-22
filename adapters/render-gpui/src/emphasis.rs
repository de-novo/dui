//! Emphasis marks beside each character (CSS Text Decoration 4 §3).
//!
//! The marks use the text's own font at half its size (§3.5), are centered over each
//! typographic character unit, and sit outside the text's ascent (`over`) or descent
//! (`under`). Separators, control and format characters and punctuation get no mark (§3.1).
//! The extra line room that marks may need is a layout matter: dui-layout does not reserve
//! it yet, so a mark can overlap the line above.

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

/// Whether a typographic character unit gets a mark (§3.1).
pub fn marked(cluster: &str) -> bool {
    cluster.chars().next().is_some_and(|ch| {
        !matches!(
            ch.general_category_group(),
            GeneralCategoryGroup::Separator | GeneralCategoryGroup::Punctuation
        ) && !ch.is_control()
            && !matches!(
                ch.general_category(),
                unicode_properties::GeneralCategory::Format
            )
    })
}

/// The byte ranges of the marked character units of `text`.
pub fn units(text: &str) -> Vec<(usize, usize)> {
    text.grapheme_indices(true)
        .filter(|(_, cluster)| marked(cluster))
        .map(|(start, cluster)| (start, start + cluster.len()))
        .collect()
}

/// The baseline of the marks of text with this baseline, font ascent, descent and size.
/// The marks sit outside the em box of the text, each mark's own em box against it: over
/// the text the mark's em-box bottom touches the text's em-box top, under the text the
/// mark's em-box top touches its em-box bottom. The em box splits 1em in the ratio of the
/// font's ascent to its descent (CSS Inline 3 §ascent and descent metrics), which is what
/// Chrome draws. The mark is set at half the text size in the same font.
pub fn mark_baseline(baseline: f32, ascent: f32, descent: f32, size: f32, under: bool) -> f32 {
    let content = ascent + descent;
    let over_share = if content > 0.0 { ascent / content } else { 0.8 };
    let mark = size / 2.0;
    if under {
        baseline + size * (1.0 - over_share) + mark * over_share
    } else {
        baseline - size * over_share - mark * (1.0 - over_share)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_sit_against_the_em_box_as_chrome_draws_them() {
        // Arial at 48px: ascent 43.45, descent 10.18. Chrome draws an "x" mark with its
        // baseline at 20px over and 293px under texts with baselines at 64px and 264px.
        let (ascent, descent) = (43.453125, 10.1796875);
        let over = mark_baseline(64.0, ascent, descent, 48.0, false);
        let under = mark_baseline(264.0, ascent, descent, 48.0, true);
        assert!((over - 20.0).abs() <= 1.0, "{over}");
        assert!((under - 293.0).abs() <= 1.0, "{under}");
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

    #[test]
    fn separators_and_punctuation_get_no_mark() {
        assert_eq!(units("a b, c\u{3002}"), vec![(0, 1), (2, 3), (5, 6)]);
        assert_eq!(units("漢字"), vec![(0, 3), (3, 6)]);
        assert!(!marked("\u{3000}"));
        assert!(!marked("\u{200d}"));
        assert!(marked("1"));
        assert!(marked("$"));
    }
}
