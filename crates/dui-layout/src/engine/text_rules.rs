//! Text rules applied while inline content is split into characters: secret-text masks,
//! soft hyphens, line-break strictness and leading distribution.

use super::{
    ComputedStyle, InlineLine, InlineLineEntry, InlineToken, LayoutEnvironment, keyword,
    specified_font_size_of, value_length_px,
};
use crate::measure::{TextMeasurer, TextStyle};
use dui_core::source_model as sm;
use std::sync::Arc;
use unicode_linebreak::{BreakClass, break_property};

/// The inline text rules one run of characters follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TextRules {
    pub strictness: Strictness,
    /// The content language is Chinese or Japanese, which some line-break rules require.
    pub chinese_or_japanese: bool,
    /// The share of extra line height placed above the glyphs. `None` splits it by the
    /// font's ascent and descent.
    pub leading_share: Option<f64>,
    /// CSS Text 3 §5.2 `word-break: keep-all`: no break between letters.
    pub keep_all: bool,
    /// Extra space between the line boxes of a block (`lineSpacing`).
    pub line_spacing: f64,
    /// Extra space between the paragraphs of a block (`paragraphSpacing`).
    pub paragraph_spacing: f64,
    /// The text has emphasis marks: `Some(true)` under it, `Some(false)` over it.
    pub emphasis: Option<bool>,
}

impl Default for TextRules {
    /// The rules of text without any of these styles: half the leading above the glyphs.
    fn default() -> Self {
        Self {
            strictness: Strictness::Auto,
            chinese_or_japanese: false,
            leading_share: Some(0.5),
            keep_all: false,
            line_spacing: 0.0,
            paragraph_spacing: 0.0,
            emphasis: None,
        }
    }
}

/// CSS Text 3 §5.2 `line-break`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Strictness {
    /// The default UAX #14 rules, which resolve class CJ as NS.
    #[default]
    Auto,
    Loose,
    Normal,
    Strict,
    Anywhere,
}

impl TextRules {
    pub fn of(style: &ComputedStyle, env: LayoutEnvironment) -> Self {
        let font_size = specified_font_size_of(style, env, env.root_font_size);
        let spacing = |property| {
            style
                .values
                .get(&property)
                .and_then(|value| value_length_px(value, env, font_size, 0.0))
                .filter(|value| value.is_finite() && *value >= 0.0)
                .unwrap_or(0.0)
        };
        let strictness = match keyword(&style.values, sm::StyleProperty::LineBreakStrictness) {
            Some("loose") => Strictness::Loose,
            Some("normal") => Strictness::Normal,
            Some("strict") => Strictness::Strict,
            Some("anywhere") => Strictness::Anywhere,
            Some(_) | None => Strictness::Auto,
        };
        let chinese_or_japanese = keyword(&style.values, sm::StyleProperty::ContentLanguage)
            .and_then(|tag| tag.strip_prefix('"'))
            .map(|tag| tag.trim_end_matches('"').to_ascii_lowercase())
            .is_some_and(|tag| {
                let primary = tag.split(['-', '_']).next().unwrap_or("");
                matches!(primary, "ja" | "zh")
            });
        let leading_share = match style.values.get(&sm::StyleProperty::LeadingDistribution) {
            Some(sm::StyleValue::Number { value }) if (0.0..=1.0).contains(value) => Some(*value),
            Some(sm::StyleValue::Keyword { value }) if value == "proportional" => None,
            Some(_) | None => Some(0.5),
        };
        Self {
            strictness,
            chinese_or_japanese,
            leading_share,
            keep_all: keyword(&style.values, sm::StyleProperty::WordBreak) == Some("keep-all"),
            line_spacing: spacing(sm::StyleProperty::LineSpacing),
            paragraph_spacing: spacing(sm::StyleProperty::ParagraphSpacing),
            emphasis: keyword(&style.values, sm::StyleProperty::TextEmphasisMark)
                .filter(|mark| *mark != "none")
                .map(|_| {
                    keyword(&style.values, sm::StyleProperty::TextEmphasisPosition)
                        .is_some_and(|position| position.starts_with("under"))
                }),
        }
    }
}

/// The line room text with emphasis marks needs (CSS Text Decoration 3 §3.4): the marks
/// are set at half the font size with their em box against the text's em box, and the
/// line grows when its leading does not hold them. The em box splits 1em in the ratio of
/// the font's ascent to its descent; Chrome rounds the room to whole pixels.
/// Returns the new ascent and descent of the text's contribution.
pub(super) fn emphasis_room(
    under: bool,
    size: f64,
    font: (f64, f64),
    contribution: (f64, f64),
) -> (f64, f64) {
    let content = font.0 + font.1;
    if !(content > 0.0 && size > 0.0) {
        return contribution;
    }
    let over_share = font.0 / content;
    let (ascent, descent) = contribution;
    if under {
        (
            ascent,
            descent.max((size * (1.0 - over_share) + size / 2.0).round()),
        )
    } else {
        (
            ascent.max((size * over_share + size / 2.0).round()),
            descent,
        )
    }
}

/// The mark that replaces every character of secret text, or `None` when the text shows.
/// The web and Android replace each UTF-16 code unit, so a character outside the Basic
/// Multilingual Plane shows two marks.
pub(super) fn text_mask(style: &ComputedStyle) -> Option<String> {
    mask_mark(keyword(&style.values, sm::StyleProperty::TextMask)?)
}

/// The mark of a `textMask` value, or `None` for `none` and values that are no mark.
fn mask_mark(value: &str) -> Option<String> {
    Some(match value {
        "none" => return None,
        "disc" => "\u{2022}".to_owned(),
        "circle" => "\u{25E6}".to_owned(),
        "square" => "\u{25A0}".to_owned(),
        quoted => quoted.strip_prefix('"')?.strip_suffix('"')?.to_owned(),
    })
}

pub(super) fn masked(text: &str, mask: &str) -> String {
    text.chars()
        .flat_map(|ch| std::iter::repeat_n(mask, ch.len_utf16()))
        .collect()
}

/// Secret text as shown under a `textMask` value: every UTF-16 code unit replaced by the
/// mark. Text is returned unchanged for `none` or an unknown value. Painters use it for
/// text the layout does not place itself, such as a form control's value.
pub fn mask_text(text: &str, text_mask: &str) -> String {
    match mask_mark(text_mask) {
        Some(mark) => masked(text, &mark),
        None => text.to_owned(),
    }
}

/// `text` masked by the style's `textMask`.
pub(super) fn masked_by(style: &ComputedStyle, text: String) -> String {
    match text_mask(style) {
        Some(mark) => masked(&text, &mark),
        None => text,
    }
}

pub(super) const SOFT_HYPHEN: char = '\u{ad}';

/// CSS Text 4 §6.1 `hyphens` and §6.2 `hyphenate-character`: the text shown at a break at
/// a soft hyphen, or `None` when soft hyphens give no break. `auto` uses U+2010 HYPHEN, the
/// character CSS recommends; automatic hyphenation of words without soft hyphens is not
/// applied because no hyphenation dictionary is available.
pub(super) fn soft_hyphen(style: &ComputedStyle) -> Option<Arc<str>> {
    if keyword(&style.values, sm::StyleProperty::Hyphenation) == Some("none") {
        return None;
    }
    let text = match keyword(&style.values, sm::StyleProperty::HyphenationCharacter) {
        Some(quoted) if quoted.starts_with('"') => {
            quoted.trim_start_matches('"').trim_end_matches('"')
        }
        Some(_) | None => "\u{2010}",
    };
    Some(Arc::from(text))
}

fn ideographic(class: BreakClass) -> bool {
    matches!(
        class,
        BreakClass::Ideographic
            | BreakClass::ConditionalJapaneseStarter
            | BreakClass::HangulLvSyllable
            | BreakClass::HangulLvtSyllable
            | BreakClass::HangulLJamo
            | BreakClass::HangulVJamo
            | BreakClass::HangulTJamo
    )
}

fn class(ch: char) -> BreakClass {
    break_property(u32::from(ch))
}

fn full_width(ch: char) -> bool {
    matches!(ch, '\u{ff01}'..='\u{ff60}' | '\u{ffe0}'..='\u{ffe6}' | '\u{3000}')
}

/// The character the UAX #14 table sees for `ch`: under `line-break: normal` and `loose`
/// a conditional Japanese starter (class CJ) resolves to ID (CSS Text 3 §5.2), so an
/// ideograph of the same UTF-8 length stands in for it.
pub(super) fn table_char(ch: char, rules: TextRules) -> char {
    let relaxed = matches!(rules.strictness, Strictness::Normal | Strictness::Loose);
    if !relaxed || class(ch) != BreakClass::ConditionalJapaneseStarter {
        return ch;
    }
    match ch.len_utf8() {
        4 => '\u{20000}',
        _ => '\u{4e00}',
    }
}

/// Whether CSS Text 3 §5.2 allows a break between `before` and `after` that the default
/// UAX #14 rules forbid. `anywhere` is decided from the grapheme clusters of the whole
/// text by the caller.
pub(super) fn tailored_break(before: char, after: char, rules: TextRules) -> bool {
    let (loose, normal) = match rules.strictness {
        Strictness::Loose => (true, true),
        Strictness::Normal => (false, true),
        Strictness::Auto | Strictness::Strict | Strictness::Anywhere => (false, false),
    };
    let after_class = class(after);
    let before_class = class(before);
    // `line-break` never relaxes UAX #14 LB8a, LB9, LB11, LB12, LB13 and LB14: no break
    // after opening punctuation, a glue or a joiner, and none before closing punctuation,
    // a combining mark, a joiner or a glue.
    if matches!(
        before_class,
        BreakClass::OpenPunctuation
            | BreakClass::WordJoiner
            | BreakClass::NonBreakingGlue
            | BreakClass::ZeroWidthJoiner
    ) || matches!(
        after_class,
        BreakClass::ClosePunctuation
            | BreakClass::CloseParenthesis
            | BreakClass::CombiningMark
            | BreakClass::ZeroWidthJoiner
            | BreakClass::WordJoiner
            | BreakClass::NonBreakingGlue
    ) {
        return false;
    }
    let cj = rules.chinese_or_japanese;
    // Breaks before CJK hyphen-like characters, in Chinese and Japanese.
    if normal && cj && matches!(after, '\u{301c}' | '\u{30a0}') {
        return true;
    }
    if !loose {
        return false;
    }
    // Breaks before hyphens after an ideograph.
    if matches!(after, '\u{2010}' | '\u{2013}') && before_class == BreakClass::Ideographic {
        return true;
    }
    // Breaks before iteration marks and between inseparable characters.
    if matches!(
        after,
        '\u{3005}' | '\u{303b}' | '\u{309d}' | '\u{309e}' | '\u{30fd}' | '\u{30fe}'
    ) || before_class == BreakClass::Inseparable && after_class == BreakClass::Inseparable
    {
        return true;
    }
    if !cj {
        return false;
    }
    // Breaks before centered punctuation, before suffixes and after prefixes.
    matches!(
        after,
        '\u{30fb}'
            | '\u{ff1a}'
            | '\u{ff1b}'
            | '\u{ff65}'
            | '\u{203c}'
            | '\u{2047}'
            | '\u{2048}'
            | '\u{2049}'
            | '\u{ff01}'
            | '\u{ff1f}'
    ) || (after_class == BreakClass::Postfix
        && (full_width(after)
            || matches!(
                after,
                '\u{b0}' | '\u{2030}' | '\u{2032}' | '\u{2033}' | '\u{2103}'
            )))
        || (after_prefix(after_class)
            && (before_class == BreakClass::Prefix && full_width(before) || before == '\u{2116}'))
}

/// A break after a prefix opens only before a character that may start a line after it:
/// never before an exclamation, an infix or symbol separator, or a non-starter.
fn after_prefix(after: BreakClass) -> bool {
    !matches!(
        after,
        BreakClass::Exclamation
            | BreakClass::InfixSeparator
            | BreakClass::Symbol
            | BreakClass::NonStarter
    )
}

/// End a soft-wrapped line. A line that ends at a soft hyphen shows the hyphen, which must
/// fit too: while it does not, the line ends at the break before instead. Returns the
/// tokens that move to the next line, in order.
pub(super) fn end_line_at_hyphen(
    entries: &mut Vec<InlineLineEntry>,
    line_width: &mut f64,
    line_height: &mut f64,
    tokens: &[InlineToken],
    limit: f64,
    fallback_line_height: f64,
) -> Vec<usize> {
    let mut carried = Vec::new();
    while let Some(last) = entries.last() {
        let Some(index) = last.token else { break };
        let token = &tokens[index];
        if token.space && !token.preserved_space {
            // A collapsible space before a moved word does not end the line.
            if carried.is_empty() {
                break;
            }
            *line_width -= last.width;
            entries.pop();
            continue;
        }
        let Some((_, hyphen)) = &token.hyphen else {
            break;
        };
        if *line_width + hyphen <= limit + 0.01 || entries.len() == 1 {
            if let Some(last) = entries.last_mut() {
                last.hyphen = *hyphen;
                last.width += hyphen;
            }
            *line_width += hyphen;
            break;
        }
        carried.insert(0, index);
        *line_width -= last.width;
        entries.pop();
    }
    if !carried.is_empty() {
        *line_height = entries
            .iter()
            .filter_map(|entry| entry.token)
            .map(|index| tokens[index].line_height)
            .fold(fallback_line_height, f64::max);
    }
    carried
}

/// CSS Inline 3 §3 `text-box-trim` of a block container: how far above and below the
/// baseline its first and last lines keep their box. `None` keeps that side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct BoxTrim {
    /// The over edge above the first baseline.
    pub start: Option<f64>,
    /// The under edge below the last baseline.
    pub end: Option<f64>,
    /// A distance from the top edge to the first baseline that replaces the top padding,
    /// with that padding.
    pub first_baseline: Option<(f64, f64)>,
    /// A distance from the last baseline to the bottom edge that replaces the bottom
    /// padding, with that padding.
    pub last_baseline: Option<(f64, f64)>,
}

/// Why a baseline-to-edge distance is not laid out.
pub(super) const BASELINE_OFFSET_PADDING: &str =
    "firstBaselineOffset: a baseline distance over a percentage padding is not laid out";
pub(super) const BASELINE_OFFSET_BLOCK_CHILDREN: &str =
    "firstBaselineOffset: the first and last lines inside block children are not moved";

impl BoxTrim {
    /// The trim of a block from its first available font. `text` is that font's ascent and
    /// descent as line layout rounds them, `cap` its cap height, `ex` its x-height and
    /// `alphabetic` the baseline itself. Ideographic edges need the font's ideographic
    /// baselines, which the measurer does not give, so they stay untrimmed.
    pub fn of(style: &ComputedStyle, text: &TextStyle, measurer: &mut dyn TextMeasurer) -> Self {
        let sides = keyword(&style.values, sm::StyleProperty::TextBoxTrim).unwrap_or("none");
        let (start, end) = match sides {
            "start" => (true, false),
            "end" => (false, true),
            "both" => (true, true),
            _ => return Self::default(),
        };
        let edge = keyword(&style.values, sm::StyleProperty::TextBoxEdge).unwrap_or("auto");
        let (over, under) = match edge {
            "auto" => ("text", "text"),
            pair => pair.split_once(' ').unwrap_or((pair, pair)),
        };
        let natural = TextStyle {
            line_height: None,
            ..text.clone()
        };
        let text_metrics = measurer
            .first_available_font_metrics(&natural)
            .map(|(ascent, descent)| (ascent.round(), descent.round()));
        let font = measurer.font_metrics(&natural);
        let over = match over {
            "text" => text_metrics.map(|(ascent, _)| ascent),
            "cap" => font.cap_height,
            "ex" => font.x_height,
            _ => None,
        };
        let under = match under {
            "text" => text_metrics.map(|(_, descent)| descent),
            "alphabetic" => Some(0.0),
            _ => None,
        };
        Self {
            start: over.filter(|_| start),
            end: under.filter(|_| end),
            ..Self::default()
        }
    }

    /// Android `firstBaselineToTopHeight` and `lastBaselineToBottomHeight`: the distance
    /// between an edge of the view and its first or last baseline. The view's padding on
    /// that side becomes whatever keeps that distance, and never less than zero.
    pub fn with_baseline_offsets(
        mut self,
        style: &ComputedStyle,
        env: LayoutEnvironment,
        font_size: f64,
    ) -> Result<Self, &'static str> {
        let length = |property| {
            style
                .values
                .get(&property)
                .and_then(|value| value_length_px(value, env, font_size, f64::NAN))
        };
        let side = |offset, padding| -> Result<Option<(f64, f64)>, &'static str> {
            let Some(offset) = length(offset) else {
                return Ok(None);
            };
            let padding = match style.values.get(&padding) {
                None => 0.0,
                Some(_) => length(padding)
                    .filter(|padding| padding.is_finite())
                    .ok_or(BASELINE_OFFSET_PADDING)?,
            };
            Ok(Some((offset, padding)))
        };
        self.first_baseline = side(
            sm::StyleProperty::FirstBaselineOffset,
            sm::StyleProperty::PaddingTop,
        )?;
        self.last_baseline = side(
            sm::StyleProperty::LastBaselineOffset,
            sm::StyleProperty::PaddingBottom,
        )?;
        Ok(self)
    }

    /// Remove the space above the first line's over edge and below the last line's under
    /// edge.
    pub fn apply(self, lines: &mut [InlineLine]) {
        if let (Some(over), Some(first)) = (self.start, lines.first()) {
            let trimmed = first.y + first.baseline - over;
            for line in lines.iter_mut() {
                line.y -= trimmed;
            }
        }
        if let (Some(under), Some(last)) = (self.end, lines.last_mut()) {
            last.trim_end = last.line_height - (last.baseline + under).max(0.0);
        }
        if let (Some((offset, padding)), Some(first)) = (self.first_baseline, lines.first()) {
            let shift = (offset - (first.y + first.baseline)).max(0.0) - padding;
            for line in lines.iter_mut() {
                line.y += shift;
            }
        }
        if let (Some((offset, padding)), Some(last)) = (self.last_baseline, lines.last_mut()) {
            let below = last.line_height - last.trim_end - last.baseline;
            last.trim_end -= (offset - below).max(0.0) - padding;
        }
    }
}

/// Whether a box of this `display` is a block container whose own lines `textBoxTrim`
/// trims (CSS Inline 3 §text-box-trim). Flex and grid containers are not.
pub(super) fn trims_its_lines(display: &str) -> bool {
    matches!(
        display,
        "block" | "flow-root" | "inline-block" | "list-item" | "table-cell" | "table-caption"
    )
}

/// Move the line boxes apart: `line` between every two lines and `paragraph` more after a
/// line that ends at a forced break. Nothing is added after the last line.
pub(super) fn space_lines(lines: &mut [InlineLine], line: f64, paragraph: f64) {
    if line == 0.0 && paragraph == 0.0 {
        return;
    }
    let mut offset = 0.0;
    for index in 1..lines.len() {
        offset += line;
        if lines[index - 1].last {
            offset += paragraph;
        }
        lines[index].y += offset;
    }
}

/// Whether `word-break: keep-all` suppresses the default break between two characters: it
/// keeps typographic letter units together, those of classes NU, AL, AI and ID, including
/// Hangul syllables and small kana.
pub(super) fn kept_together(before: char, after: char, rules: TextRules) -> bool {
    // Letters are any letter or number, such as the iteration mark 々 (Lm), and the
    // alphabetic, numeric, ideographic and Hangul classes.
    let letter = |ch: char| {
        let class = class(ch);
        ch.is_alphanumeric()
            || ideographic(class)
            || matches!(
                class,
                BreakClass::Numeric | BreakClass::Alphabetic | BreakClass::Ambiguous
            )
    };
    rules.keep_all && letter(before) && letter(after)
}

/// The base character of the last cluster of `chars`: combining marks, variation
/// selectors and joiners belong to the character before them (UAX #14 LB9).
pub(super) fn cluster_base(chars: impl DoubleEndedIterator<Item = char>) -> Option<char> {
    let mut last = None;
    for ch in chars.rev() {
        last = Some(ch);
        if !matches!(
            class(ch),
            BreakClass::CombiningMark | BreakClass::ZeroWidthJoiner
        ) {
            return Some(ch);
        }
    }
    last
}

/// Distribute the leading of one inline font contribution over its ascent and descent.
pub(super) fn leading(
    ascent: f64,
    descent: f64,
    line_height: f64,
    share: Option<f64>,
) -> (f64, f64) {
    let leading = line_height - ascent - descent;
    let above = match share {
        // CSS half-leading; the floor matches the fixed-point line layout verified elsewhere.
        Some(0.5) => {
            return crate::inline_leading_metrics(ascent, descent, line_height);
        }
        Some(share) => leading * share,
        None => {
            let content = ascent + descent;
            if content > 0.0 {
                leading * ascent / content
            } else {
                leading / 2.0
            }
        }
    };
    (ascent + above, descent + leading - above)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::FontUnitMetrics;

    fn of(style: &ComputedStyle) -> TextRules {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        TextRules::of(style, env)
    }

    fn style(values: &[(sm::StyleProperty, sm::StyleValue)]) -> ComputedStyle {
        let mut style = ComputedStyle::default();
        for (property, value) in values {
            style.values.insert(*property, value.clone());
        }
        style
    }

    fn word(value: &str) -> sm::StyleValue {
        sm::StyleValue::Keyword {
            value: value.to_owned(),
        }
    }

    #[test]
    fn masks_replace_every_utf16_unit() {
        let disc = style(&[(sm::StyleProperty::TextMask, word("disc"))]);
        let mask = text_mask(&disc).unwrap();
        assert_eq!(masked("ab c", &mask), "\u{2022}\u{2022}\u{2022}\u{2022}");
        assert_eq!(masked("😀", &mask).chars().count(), 2);
        let star = style(&[(sm::StyleProperty::TextMask, word("\"*\""))]);
        assert_eq!(masked("abc", &text_mask(&star).unwrap()), "***");
        assert_eq!(
            text_mask(&style(&[(sm::StyleProperty::TextMask, word("square"))])).as_deref(),
            Some("\u{25a0}")
        );
        assert_eq!(text_mask(&style(&[])), None);
        assert_eq!(
            text_mask(&style(&[(sm::StyleProperty::TextMask, word("none"))])),
            None
        );
    }

    #[test]
    fn soft_hyphens_follow_hyphens_and_the_hyphen_character() {
        assert_eq!(soft_hyphen(&style(&[])).as_deref(), Some("\u{2010}"));
        let none = style(&[(sm::StyleProperty::Hyphenation, word("none"))]);
        assert_eq!(soft_hyphen(&none), None);
        let custom = style(&[
            (sm::StyleProperty::Hyphenation, word("auto")),
            (sm::StyleProperty::HyphenationCharacter, word("\"=\"")),
        ]);
        assert_eq!(soft_hyphen(&custom).as_deref(), Some("="));
    }

    fn rules(strictness: Strictness, cj: bool) -> TextRules {
        TextRules {
            strictness,
            chinese_or_japanese: cj,
            ..TextRules::default()
        }
    }

    #[test]
    fn keep_all_keeps_letters_but_not_punctuation_together() {
        let keep = TextRules {
            keep_all: true,
            ..TextRules::default()
        };
        assert!(kept_together('漢', '字', keep));
        assert!(kept_together('한', '국', keep));
        assert!(!kept_together('。', '漢', keep));
        assert!(!kept_together('漢', '字', TextRules::default()));
    }

    #[test]
    fn strictness_opens_breaks_by_level() {
        // Small kana and the prolonged sound mark are ideographs for the table under
        // normal and loose.
        for (strictness, relaxed) in [
            (Strictness::Auto, false),
            (Strictness::Strict, false),
            (Strictness::Normal, true),
            (Strictness::Loose, true),
            (Strictness::Anywhere, false),
        ] {
            let rules = rules(strictness, false);
            assert_eq!(table_char('ぁ', rules) != 'ぁ', relaxed, "{strictness:?}");
            assert_eq!(table_char('ー', rules) != 'ー', relaxed);
            assert_eq!(table_char('ぁ', rules).len_utf8(), 'ぁ'.len_utf8());
            assert_eq!(table_char('あ', rules), 'あ');
        }
        assert_eq!(
            table_char('\u{1b150}', rules(Strictness::Normal, false)).len_utf8(),
            4
        );
        // Iteration marks and inseparables only in loose.
        assert!(!tailored_break('人', '々', rules(Strictness::Normal, true)));
        assert!(tailored_break('人', '々', rules(Strictness::Loose, false)));
        assert!(tailored_break('…', '…', rules(Strictness::Loose, false)));
        // Hyphens after an ideograph only in loose.
        assert!(tailored_break(
            '漢',
            '\u{2010}',
            rules(Strictness::Loose, false)
        ));
        assert!(!tailored_break(
            'a',
            '\u{2010}',
            rules(Strictness::Loose, false)
        ));
        // Language-dependent breaks need Chinese or Japanese.
        assert!(!tailored_break(
            '漢',
            '〜',
            rules(Strictness::Normal, false)
        ));
        assert!(tailored_break('漢', '〜', rules(Strictness::Normal, true)));
        assert!(!tailored_break('漢', '・', rules(Strictness::Loose, false)));
        assert!(tailored_break('漢', '・', rules(Strictness::Loose, true)));
        assert!(tailored_break('1', '％', rules(Strictness::Loose, true)));
        assert!(tailored_break('№', '1', rules(Strictness::Loose, true)));
        assert!(!tailored_break('1', '％', rules(Strictness::Normal, true)));
    }

    #[test]
    fn tailoring_never_breaks_after_an_opening_or_before_a_closing_bracket() {
        let ja = |strictness| rules(strictness, true);
        assert!(tailored_break('あ', '〜', ja(Strictness::Normal)));
        assert!(!tailored_break('「', '〜', ja(Strictness::Normal)));
        for (before, after) in [('（', '・'), ('（', '％'), ('「', '！'), ('漢', '」')] {
            assert!(
                !tailored_break(before, after, ja(Strictness::Loose)),
                "{before}{after}"
            );
        }
        // After a prefix, but never before a closing bracket or a non-starter.
        assert!(tailored_break('￥', '1', ja(Strictness::Loose)));
        assert!(!tailored_break('￥', '）', ja(Strictness::Loose)));
        assert!(!tailored_break('№', '）', ja(Strictness::Loose)));
        assert!(!tailored_break('№', '、', ja(Strictness::Loose)));
    }

    #[test]
    fn the_cluster_base_skips_combining_marks_and_joiners() {
        assert_eq!(cluster_base("か\u{3099}".chars()), Some('か'));
        assert_eq!(cluster_base("葛\u{e0100}".chars()), Some('葛'));
        assert_eq!(cluster_base("a".chars()), Some('a'));
        assert_eq!(cluster_base("".chars()), None);
        // An iteration mark is a letter.
        assert!(kept_together(
            '々',
            '木',
            TextRules {
                keep_all: true,
                ..TextRules::default()
            }
        ));
    }

    #[test]
    fn content_language_selects_chinese_or_japanese_rules() {
        for (tag, cj) in [("\"ja-JP\"", true), ("\"zh\"", true), ("\"ko\"", false)] {
            let rules = of(&style(&[(sm::StyleProperty::ContentLanguage, word(tag))]));
            assert_eq!(rules.chinese_or_japanese, cj, "{tag}");
        }
        assert!(!of(&style(&[])).chinese_or_japanese);
    }

    #[test]
    fn default_rules_split_the_leading_evenly() {
        // Regression: generated characters, such as replaced boxes, use the default rules.
        assert_eq!(TextRules::default(), of(&style(&[])));
        assert_eq!(TextRules::default().leading_share, Some(0.5));
    }

    #[test]
    fn spacing_moves_lines_apart_but_not_after_the_last() {
        let spaced = of(&style(&[
            (
                sm::StyleProperty::LineSpacing,
                sm::StyleValue::Length {
                    value: 4.0,
                    unit: sm::LengthUnit::Px,
                },
            ),
            (
                sm::StyleProperty::ParagraphSpacing,
                sm::StyleValue::Length {
                    value: 0.5,
                    unit: sm::LengthUnit::Em,
                },
            ),
        ]));
        assert_eq!((spaced.line_spacing, spaced.paragraph_spacing), (4.0, 8.0));
    }

    #[test]
    fn leading_goes_where_the_share_says() {
        assert_eq!(leading(10.0, 4.0, 20.0, Some(0.5)), (13.0, 7.0));
        assert_eq!(leading(10.0, 4.0, 20.0, Some(0.0)), (10.0, 10.0));
        assert_eq!(leading(10.0, 4.0, 20.0, Some(1.0)), (16.0, 4.0));
        let (above, below) = leading(12.0, 4.0, 24.0, None);
        assert_eq!((above, below), (18.0, 6.0));
        let proportional = of(&style(&[(
            sm::StyleProperty::LeadingDistribution,
            word("proportional"),
        )]));
        assert_eq!(proportional.leading_share, None);
        let top = of(&style(&[(
            sm::StyleProperty::LeadingDistribution,
            sm::StyleValue::Number { value: 0.0 },
        )]));
        assert_eq!(top.leading_share, Some(0.0));
    }
}
