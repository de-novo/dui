//! Text rules applied while inline content is split into characters: secret-text masks,
//! soft hyphens, line-break strictness and leading distribution.

use super::{
    glyph_space,
    inline::{
        items::{
            INLINE_EDGE_OPEN, InlineChar, InlineItem, InlineLineEntry, InlineSegment, InlineToken,
        },
        line_box::InlineLine,
        white_space::wrapping_space,
    },
    phrases, ruby,
    shared_style::SharedStyle,
    style_values::keyword,
    text_style::specified_font_size_of,
    words,
};
use crate::{
    measure::{TextMeasurer, TextStyle},
    style::{ComputedStyle, LayoutEnvironment, value_length_px},
};
use dui_core::source_model as sm;
use std::{collections::BTreeSet, sync::Arc};
use unicode_linebreak::{BreakClass, break_property};
use unicode_segmentation::UnicodeSegmentation;

/// The inline text rules one run of characters follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TextRules {
    pub strictness: Strictness,
    /// The content language is Chinese or Japanese, which some line-break rules require.
    pub chinese_or_japanese: bool,
    /// A line may end before a wave dash or a double hyphen. CSS Text 3 §5.2 asks for it in
    /// Chinese and Japanese under `normal` and `loose`. Chrome also has it in Korean, and in
    /// Chinese under `auto`.
    pub wave_dash: bool,
    /// The share of extra line height placed above the glyphs. `None` splits it by the
    /// font's ascent and descent.
    pub leading_share: Share,
    /// The line height is a number, which follows the font size.
    pub relative_line_height: bool,
    /// CSS Text 3 §5.2 `word-break: keep-all`: no break between letters.
    pub keep_all: bool,
    /// CSS Text 4 §5.2 `word-break: auto-phrase` in a language with known phrases. Chrome has
    /// them in Japanese and Korean.
    pub phrases: bool,
    /// Extra space between the line boxes of a block (`lineSpacing`).
    pub line_spacing: f64,
    /// Extra space between the paragraphs of a block (`paragraphSpacing` after one and
    /// `paragraphSpacingBefore` before the next).
    pub paragraph_spacing: f64,
    /// The text has emphasis marks: `Some(true)` under it, `Some(false)` over it.
    pub emphasis: Option<bool>,
    pub autospace: glyph_space::Autospace,
    /// No letter spacing at the two ends of a line.
    pub trim_letter_edges: bool,
    pub trim: glyph_space::SpacingTrim,
    /// The text has a word that automatic hyphenation has no rules for.
    pub unhyphenated: bool,
    pub ruby: ruby::Rules,
    /// `invisibleCharacterMarks`: a space is drawn as `␣`, with the advance of that glyph
    /// (measured with `NSLayoutManager.showsInvisibleCharacters`).
    pub marks: crate::invisible_marks::Marks,
}

impl Default for TextRules {
    /// The rules of text without any of these styles: half the leading above the glyphs.
    fn default() -> Self {
        Self {
            strictness: Strictness::Auto,
            chinese_or_japanese: false,
            wave_dash: false,
            leading_share: Share::Half,
            relative_line_height: false,
            keep_all: false,
            phrases: false,
            line_spacing: 0.0,
            paragraph_spacing: 0.0,
            emphasis: None,
            autospace: glyph_space::Autospace::default(),
            trim_letter_edges: false,
            trim: glyph_space::SpacingTrim::default(),
            unhyphenated: false,
            ruby: ruby::Rules::default(),
            marks: Default::default(),
        }
    }
}

/// CSS Text 3 §5.2 `line-break`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Strictness {
    /// CSS leaves this to the user agent. Chrome resolves class CJ as ID, like `normal`.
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
        // A percentage is of the font size, as for the line height.
        let length = |property| {
            style
                .values
                .get(&property)
                .and_then(|value| value_length_px(value, env, font_size, font_size))
                .filter(|value| value.is_finite())
                .unwrap_or(0.0)
        };
        let spacing = |property| {
            Some(length(property))
                .filter(|value| *value >= 0.0)
                .unwrap_or(0.0)
        };
        let strictness = match keyword(&style.values, sm::StyleProperty::LineBreakStrictness) {
            Some("loose") => Strictness::Loose,
            Some("normal") => Strictness::Normal,
            Some("strict") => Strictness::Strict,
            Some("anywhere") => Strictness::Anywhere,
            Some(_) | None if redacted(style) => Strictness::Anywhere,
            Some(_) | None => Strictness::Auto,
        };
        let language = keyword(&style.values, sm::StyleProperty::ContentLanguage)
            .and_then(|tag| tag.strip_prefix('"'))
            .map(|tag| tag.trim_end_matches('"').to_ascii_lowercase())
            .and_then(|tag| tag.split(['-', '_']).next().map(str::to_owned))
            .unwrap_or_default();
        let chinese_or_japanese = matches!(language.as_str(), "ja" | "zh");
        let wave_dash = match strictness {
            Strictness::Loose | Strictness::Normal => chinese_or_japanese || language == "ko",
            Strictness::Auto => language == "zh",
            Strictness::Strict | Strictness::Anywhere => false,
        };
        let leading_share = match style.values.get(&sm::StyleProperty::LeadingDistribution) {
            Some(sm::StyleValue::Number { value }) if (0.0..=1.0).contains(value) => {
                Share::Part(*value)
            }
            Some(sm::StyleValue::Keyword { value }) if value == "proportional" => {
                Share::Proportional
            }
            Some(_) | None => Share::Half,
        };
        let leading_share = leading_share.with_rounding(keyword(
            &style.values,
            sm::StyleProperty::FontMetricsRounding,
        ));
        Self {
            strictness,
            chinese_or_japanese,
            wave_dash,
            leading_share,
            relative_line_height: super::inline_align::relative_line_height(style),
            keep_all: keyword(&style.values, sm::StyleProperty::WordBreak) == Some("keep-all"),
            phrases: keyword(&style.values, sm::StyleProperty::WordBreak) == Some("auto-phrase")
                && matches!(language.as_str(), "ja" | "ko"),
            line_spacing: spacing(sm::StyleProperty::LineSpacing)
                + super::font_leading::between_lines(
                    style,
                    length(sm::StyleProperty::FontLeading),
                    env.zoom,
                ),
            // The room after a paragraph and the room before the next add up (TextKit).
            paragraph_spacing: spacing(sm::StyleProperty::ParagraphSpacing)
                + spacing(sm::StyleProperty::ParagraphSpacingBefore),
            emphasis: keyword(&style.values, sm::StyleProperty::TextEmphasisMark)
                .filter(|mark| *mark != "none")
                .map(|_| {
                    keyword(&style.values, sm::StyleProperty::TextEmphasisPosition)
                        .is_some_and(|position| position.starts_with("under"))
                }),
            autospace: glyph_space::Autospace::of(style),
            trim_letter_edges: keyword(&style.values, sm::StyleProperty::LetterSpacingEdges)
                == Some("trim"),
            trim: glyph_space::SpacingTrim::of(style),
            unhyphenated: false,
            ruby: ruby::Rules::of(style),
            marks: crate::invisible_marks::Marks::of(keyword(
                &style.values,
                sm::StyleProperty::InvisibleCharacterMarks,
            )),
        }
    }

    /// The character that is drawn for `ch`.
    pub fn shown(&self, ch: char) -> char {
        if self.marks.spaces && ch == ' ' {
            '␣'
        } else {
            ch
        }
    }
}

/// The room the emphasis marks of a piece of text need (CSS Text Decoration 3 §3.4): the
/// marks are set at half the font size with their em box against the text's em box. The em
/// box splits 1em as the typographic metrics of the font say; Chrome rounds the room to whole
/// pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Marks {
    /// The marks are under the text, not over it.
    pub under: bool,
    /// From the baseline to the far side of the marks.
    pub room: f64,
    /// The text's em box above and below the baseline. Marks of a neighbouring line may not
    /// reach into it.
    pub over: f64,
    pub below: f64,
    /// They are the annotation of a ruby, which keeps off the marks of the other line too.
    pub solid: bool,
}

impl Marks {
    /// The marks of text with `scale` times this size.
    pub fn at(self, scale: f64) -> Self {
        Self {
            room: self.room * scale,
            over: self.over * scale,
            below: self.below * scale,
            ..self
        }
    }

    /// The marks of text of this size that reaches this far over and under its baseline.
    pub fn of(under: bool, size: f64, (over, below): (f64, f64)) -> Self {
        Self {
            under,
            room: if under { below } else { over } + (size / 2.0).round(),
            over,
            below,
            solid: false,
        }
    }
}

/// Move lines apart so that the emphasis marks of each line fit. Chrome lets marks use the
/// leading and the free part of the neighbouring line, but not the text there; the first
/// and the last line of the block hold all of their marks themselves.
pub(super) fn make_room_for_marks(lines: &mut [InlineLine], tokens: &[InlineToken], above: f64) {
    /// Distances from the baseline of one line.
    #[derive(Clone, Copy)]
    struct Room {
        over: f64,
        under: f64,
        text_over: f64,
        text_under: f64,
        solid: bool,
    }
    let room = |line: &InlineLine| {
        line.entries
            .iter()
            .filter_map(|entry| entry.token)
            .flat_map(|token| &tokens[token].segments)
            .filter_map(|segment| segment.place.marks.map(|marks| (marks, segment.place.rise)))
            .map(|(marks, rise)| Room {
                over: if marks.under { 0.0 } else { marks.room + rise },
                under: if marks.under { marks.room - rise } else { 0.0 },
                text_over: marks.over + rise,
                text_under: marks.below - rise,
                solid: marks.solid,
            })
            .reduce(|a, b| Room {
                over: a.over.max(b.over),
                under: a.under.max(b.under),
                text_over: a.text_over.max(b.text_over),
                text_under: a.text_under.max(b.text_under),
                solid: a.solid || b.solid,
            })
    };
    let rooms: Vec<_> = lines.iter().map(room).collect();
    let mut offset = 0.0;
    for index in 0..lines.len() {
        if index == 0 {
            offset += rooms[0].map_or(0.0, |own| {
                (own.over - lines[0].baseline - above).round().max(0.0)
            });
        } else if let Some(any) = rooms[index].or(rooms[index - 1]) {
            // A line without marks is taken to have the same font as the one beside it.
            let zero = Room {
                over: 0.0,
                under: 0.0,
                ..any
            };
            let (above, own) = (
                rooms[index - 1].unwrap_or(zero),
                rooms[index].unwrap_or(zero),
            );
            // The text beside the marks counts as far as its own line reaches.
            let below = above
                .text_under
                .min(lines[index - 1].line_height - lines[index - 1].baseline);
            let over = own.text_over.min(lines[index].baseline);
            let mut needed = (own.over + below).max(above.under + over);
            if own.solid || above.solid {
                needed = needed.max(own.over + above.under);
            }
            let [previous, line] = [index - 1, index].map(|at| lines[at].y + lines[at].baseline);
            // The line above has already moved by `offset`.
            offset += (needed.round() - (line - (previous - offset))).max(0.0);
        }
        lines[index].y += offset;
    }
    if let (Some(line), Some(Some(own))) = (lines.last_mut(), rooms.last()) {
        line.trim_end -= (own.under - (line.line_height - line.baseline))
            .round()
            .max(0.0);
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

/// Whether the content of the style is replaced by placeholder shapes.
pub(super) fn redacted(style: &ComputedStyle) -> bool {
    match keyword(&style.values, sm::StyleProperty::ContentRedaction) {
        Some("placeholder") => true,
        Some("privacy") => {
            keyword(&style.values, sm::StyleProperty::ContentPrivacy) == Some("sensitive")
        }
        Some(_) | None => false,
    }
}

/// The glyph that SwiftUI sets for every letter, space and line break of redacted text. It is
/// one of Apple's system font, which every other font falls back to. Measured on macOS 26 as
/// the width of redacted `Text` in ten families: 0.4375em, and 0.4883em in the system font.
const PLACEHOLDER: &str = "\u{100BB7}";

pub(super) fn placeholders(text: &str) -> String {
    PLACEHOLDER.repeat(text.graphemes(true).count())
}

/// What the style does to every glyph of the text and its line.
pub(super) fn glyph_shape(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<crate::measure::GlyphShape> {
    let number = |property| match style.values.get(&property) {
        Some(sm::StyleValue::Number { value }) if value.is_finite() => Some(*value),
        Some(_) | None => None,
    };
    let shape = crate::measure::GlyphShape {
        mark: None,
        scale_x: number(sm::StyleProperty::GlyphScaleX)
            .filter(|scale| *scale > 0.0)
            .unwrap_or(1.0),
        skew_x: number(sm::StyleProperty::GlyphSkewX).unwrap_or(0.0),
        fixed_advance: style
            .values
            .get(&sm::StyleProperty::FixedGlyphAdvance)
            .and_then(|value| value_length_px(value, env, font_size, font_size))
            .filter(|advance| advance.is_finite() && *advance >= 0.0),
        size: 1.0,
        whole_places: keyword(&style.values, sm::StyleProperty::GlyphPlacement) == Some("pixel"),
        whole_advances: match keyword(&style.values, sm::StyleProperty::GlyphAdvanceRounding) {
            Some("device-pixel") => Some(crate::measure::WholeUnit::DevicePixel),
            Some("whole") => Some(crate::measure::WholeUnit::Whole),
            Some(_) | None => None,
        },
        ink_offset: 0.0,
        metrics: match keyword(&style.values, sm::StyleProperty::FontMetricsRounding) {
            Some("none") => crate::measure::MetricsRounding::None,
            Some("whole") => crate::measure::MetricsRounding::Whole,
            Some(_) | None => crate::measure::MetricsRounding::Nearest,
        },
        ascent: number(sm::StyleProperty::FontAscentOverride).filter(|part| *part >= 0.0),
        descent: number(sm::StyleProperty::FontDescentOverride).filter(|part| *part >= 0.0),
        without_tracking: keyword(&style.values, sm::StyleProperty::FontTracking) == Some("none"),
        without_line_gap: super::font_leading::without_line_gap(style),
        line_gap_below: super::font_leading::line_gap_below(style),
    };
    (shape != crate::measure::GlyphShape::default()).then_some(shape)
}

pub(super) const SOFT_HYPHEN: char = '\u{ad}';

/// CSS Text 4 §6.1 `hyphens` and §6.2 `hyphenate-character`: the text shown at a break at
/// a soft hyphen or at an automatic one, or `None` when text is not hyphenated. `auto` uses
/// U+2010 HYPHEN, the character CSS recommends.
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

/// The character the UAX #14 table sees for `ch`: unless `line-break` is `strict`, a conditional Japanese starter (class CJ) resolves to ID (CSS Text 3 §5.2), so an
/// ideograph of the same UTF-8 length stands in for it.
pub(super) fn table_char(ch: char, rules: TextRules) -> char {
    let strict = matches!(rules.strictness, Strictness::Strict | Strictness::Anywhere);
    if strict || class(ch) != BreakClass::ConditionalJapaneseStarter {
        return ch;
    }
    match ch.len_utf8() {
        4 => '\u{20000}',
        _ => '\u{4e00}',
    }
}

/// The character the table sees for `ch` where phrases are kept whole: a letter of the same
/// UTF-8 length for each letter that phrases are made of.
fn phrase_table_char(ch: char) -> char {
    match ch.len_utf8() {
        _ if !phrases::keeps_together(ch) => ch,
        4 => '\u{10400}',
        _ => '\u{1e00}',
    }
}

/// Whether CSS Text 3 §5.2 allows a break between `before` and `after` that the default
/// UAX #14 rules forbid. `anywhere` is decided from the grapheme clusters of the whole
/// text by the caller.
pub(super) fn tailored_break(before: char, after: char, rules: TextRules) -> bool {
    let loose = rules.strictness == Strictness::Loose;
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
    // Breaks before CJK hyphen-like characters.
    if rules.wave_dash && matches!(after, '\u{301c}' | '\u{30a0}') {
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
    if !rules.chinese_or_japanese {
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
/// fit too: while it does not, the line ends at the break before instead. `space` is the
/// collapsible space at the break and the word after it. Returns the tokens that move to
/// the next line, in order.
pub(super) fn end_line_at_hyphen(
    entries: &mut Vec<InlineLineEntry>,
    line_width: &mut f64,
    tokens: &[InlineToken],
    limit: f64,
    space: Option<[&InlineToken; 2]>,
) -> Vec<usize> {
    let mut carried = Vec::new();
    // Chrome shows the hyphen before a space only when all of it is one run of text.
    if let Some(around) = space {
        let source = |token: &InlineToken, last: bool| {
            let mut text = token.segments.iter().filter(|part| !part.text.is_empty());
            let part = if last { text.next_back() } else { text.next() };
            part.and_then(|part| part.node_id.clone())
        };
        let before = entries
            .last()
            .and_then(|entry| source(&tokens[entry.token?], true));
        if before.is_none() || around.iter().any(|token| source(token, false) != before) {
            return carried;
        }
    }
    // Preserved spaces hang after the hyphen.
    while let Some(at) = entries.iter().rposition(|entry| {
        entry
            .token
            .is_none_or(|index| !tokens[index].pre_wrap_space())
    }) {
        let Some(index) = entries[at].token else {
            break;
        };
        let token = &tokens[index];
        if token.collapsible_space() || token.stays() {
            // A space before a moved word does not end the line.
            if carried.is_empty() {
                break;
            }
            *line_width -= entries[at].width;
            entries.truncate(at);
            continue;
        }
        let Some((_, hyphen)) = &token.hyphen else {
            break;
        };
        // No line ends inside a unit, so all of it moves.
        let start = (0..=at)
            .rev()
            .find(|at| {
                entries[*at]
                    .token
                    .is_none_or(|index| !tokens[index].joined && !tokens[index].stays())
            })
            .unwrap_or(0);
        if *line_width + hyphen - glyph_space::trailing(token) <= limit + 0.01 || start == 0 {
            entries[at].hyphen = *hyphen;
            entries[at].width += hyphen;
            *line_width += hyphen;
            break;
        }
        for entry in entries.drain(start..).rev() {
            *line_width -= entry.width;
            carried.extend(entry.token);
        }
    }
    carried.sort_unstable();
    carried
}

/// Kern the spaces with the letters beside them. Words are measured alone, but text of one
/// style is shaped as one run, also across inline boxes without edges, and fonts kern some
/// letters with a space, such as "A " in Arial or a closing quote in Times. As in shaping, the
/// first character of a pair takes the change.
pub(super) fn kern_spaces(tokens: &mut [InlineToken], measurer: &mut dyn TextMeasurer) {
    let kerned = |ch: &char| {
        ch.is_alphanumeric() || ch.is_ascii_punctuation() || matches!(ch, '\u{2010}'..='\u{2027}')
    };
    let mut known: Vec<(char, bool, SharedStyle, f64)> = Vec::new();
    let mut kerning = |ch: char, first: bool, space: &InlineSegment| {
        let style = &space.style;
        let old = known
            .iter()
            .find(|known| (known.0, known.1) == (ch, first) && known.2 == *style);
        if let Some(old) = old {
            return old.3;
        }
        let shaped = style.preserved();
        let mut width = |text: &str| measurer.measure(text, shaped, None).width;
        let pair = if first {
            format!("{ch} ")
        } else {
            format!(" {ch}")
        };
        let change = width(&pair) - width(ch.encode_utf8(&mut [0; 4])) - space.width;
        // Smaller ones are rounding.
        let change = if change.abs() > 0.01 { change } else { 0.0 };
        known.push((ch, first, style.clone(), change));
        change
    };
    // An edge without a width does not part the text beside it.
    let segments: Vec<(usize, usize)> = tokens
        .iter()
        .enumerate()
        .flat_map(|(index, token)| {
            let apart = |segment: &InlineSegment| !segment.place.flat || segment.width != 0.0;
            let segments = token.segments.iter().enumerate();
            segments
                .filter(move |(_, segment)| apart(segment))
                .map(move |(at, _)| (index, at))
        })
        .collect();
    for (at, (index, only)) in segments.iter().copied().enumerate() {
        let space = &tokens[index].segments[only];
        if !tokens[index].space || tokens[index].tab.is_some() || space.text != " " {
            continue;
        }
        let beside = |at: usize| {
            let (token, segment) = *segments.get(at)?;
            Some(&tokens[token].segments[segment])
                .filter(|segment| segment.style.font == space.style.font)
        };
        let before = at
            .checked_sub(1)
            .and_then(beside)
            .and_then(|segment| segment.text.chars().next_back())
            .filter(kerned)
            .map_or(0.0, |ch| kerning(ch, true, space));
        let after = beside(at + 1)
            .and_then(|segment| segment.text.chars().next())
            .filter(kerned)
            .map_or(0.0, |ch| kerning(ch, false, space));
        for (at, change) in [(at.wrapping_sub(1), before), (at, after)] {
            if change != 0.0
                && let Some((token, segment)) = segments.get(at)
            {
                tokens[*token].segments[*segment].width += change;
                tokens[*token].width += change;
            }
        }
    }
}

/// Stands in the character stream for a `<wbr>`: a place where a line may always end.
pub(super) const BREAK_HERE: char = '\u{fdd1}';

/// Why words of some scripts are not broken.
pub(super) const DICTIONARY_WORDS: &str = "wordBreak: words of this script without spaces between words are found with a word list, and there is none for it";

fn complex(ch: char) -> bool {
    class(ch) == BreakClass::ComplexContext
}

/// Whether a word break inside this text needs a word list dui does not have (UAX #14
/// class SA).
pub(super) fn needs_dictionary(text: &str) -> bool {
    words::unknown(text, complex)
}

/// Whether Chrome ends a line between two ASCII characters. It follows UAX #14, but keeps
/// addresses and numbers whole: there is no break after a slash or a bar.
fn ascii_break(two_before: Option<char>, before: char, after: char) -> bool {
    match before {
        '-' => {
            if after.is_ascii_digit() {
                // A minus sign belongs to its number.
                two_before.is_some_and(|ch| ch.is_ascii_alphanumeric())
            } else {
                !matches!(
                    after,
                    '!' | '$' | ')' | ',' | '.' | '/' | ':' | ';' | '?' | ']' | '}'
                )
            }
        }
        '?' if !matches!(
            after,
            '!' | '"' | '\'' | ')' | ',' | '.' | '/' | ':' | ';' | '?' | ']' | '}'
        ) =>
        {
            true
        }
        _ => {
            matches!(after, '(' | '<' | '[' | '{')
                && matches!(
                    before,
                    '!' | '"'
                        | '#'
                        | '%'
                        | '&'
                        | ')'
                        | '*'
                        | '+'
                        | ','
                        | '-'
                        | '.'
                        | ':'
                        | ';'
                        | '='
                        | '>'
                        | '?'
                        | '\\'
                        | ']'
                        | '|'
                        | '}'
                        | '~'
                )
        }
    }
}

/// Where the lines of one inline formatting context may end (CSS Text 3 §5).
pub(super) struct Breaks {
    /// Whether a line may end before each character, apart from the breaks at spaces.
    before: Vec<bool>,
    /// The same while the phrases of the text are kept whole.
    phrases: Vec<bool>,
    block_wraps: bool,
}

fn wraps(white_space: &str) -> bool {
    !matches!(white_space, "nowrap" | "pre")
}

/// The outermost atomic box around `item`, which is one object on its line.
fn atomic_root(items: &[InlineItem], item: Option<usize>) -> Option<usize> {
    let mut root = None;
    let mut cursor = item;
    while let Some(index) = cursor {
        if items[index].atomic {
            root = Some(index);
        }
        cursor = items[index].parent;
    }
    root
}

/// A character or an atomic box in the text that decides the breaks.
struct Unit {
    index: usize,
    offset: usize,
    atomic: Option<usize>,
    /// A `<wbr>` is between this and the character before.
    forced: bool,
}

/// The text the UAX #14 table sees: an atomic inline is one object in it, and box
/// edges are not there.
#[derive(Default)]
struct BreakText {
    units: Vec<Unit>,
    table: String,
    /// The characters themselves, with the same offsets as in `table`.
    text: String,
}

impl BreakText {
    fn of(chars: &[InlineChar], items: &[InlineItem]) -> Self {
        let mut out = Self::default();
        let mut forced = false;
        for (index, part) in chars.iter().enumerate() {
            let atomic = atomic_root(items, part.item);
            // An annotation is set beside its base, not in the line.
            if part.glyph.annotation {
                continue;
            }
            if atomic.is_some() && out.units.last().is_some_and(|last| last.atomic == atomic) {
                continue;
            }
            if atomic.is_none() && part.edge.is_some() {
                forced |= part.ch == BREAK_HERE;
                continue;
            }
            out.units.push(Unit {
                index,
                offset: out.table.len(),
                atomic,
                forced: std::mem::take(&mut forced),
            });
            if atomic.is_some() {
                out.table.push('\u{fffc}');
                out.text.push('\u{fffc}');
            } else {
                out.table.push(table_char(part.ch, part.rules));
                out.text.push(part.ch);
            }
        }
        out
    }
}

/// `line-break: anywhere`.
fn breaks_anywhere(part: &InlineChar) -> bool {
    part.rules.strictness == Strictness::Anywhere
}

/// The breaks between the characters of a text, before the styles of its boxes.
struct TextBreaks<'a> {
    chars: &'a [InlineChar],
    text: BreakText,
    /// The offsets where the UAX #14 table and the word lists break.
    table: BTreeSet<usize>,
    /// The same for text whose phrases are kept whole.
    phrases: BTreeSet<usize>,
    /// The offsets of typographic character units, for `line-break: anywhere`.
    graphemes: BTreeSet<usize>,
}

impl<'a> TextBreaks<'a> {
    fn of(chars: &'a [InlineChar], text: BreakText) -> Self {
        let table = if text.text.is_ascii() {
            BTreeSet::new()
        } else {
            // Words of scripts without spaces come from word lists.
            unicode_linebreak::linebreaks(&text.table)
                .map(|(offset, _)| offset)
                .chain(words::starts(&text.table, complex))
                .collect()
        };
        let phrases = if chars.iter().any(|part| part.rules.phrases) {
            let table: String = text.text.chars().map(phrase_table_char).collect();
            unicode_linebreak::linebreaks(&table)
                .map(|(offset, _)| offset)
                .chain(words::starts(&table, complex))
                .chain(phrases::starts(&text.text))
                .collect()
        } else {
            BTreeSet::new()
        };
        let graphemes = if chars.iter().any(breaks_anywhere) {
            let units = text.text.grapheme_indices(true);
            units.map(|(offset, _)| offset).collect()
        } else {
            BTreeSet::new()
        };
        Self {
            chars,
            text,
            table,
            phrases,
            graphemes,
        }
    }

    /// Whether a line may end between the characters of the units `at` and `at + 1` with the
    /// phrases kept whole.
    fn between_phrases(&self, at: usize) -> bool {
        let units = &self.text.units;
        let right = &units[at + 1];
        let (before, after) = (&self.chars[units[at].index], &self.chars[right.index]);
        if !after.rules.phrases
            || breaks_anywhere(after)
            || before.ch.is_ascii() && after.ch.is_ascii()
        {
            return self.between(at);
        }
        let [left, next] = [before.ch, after.ch].map(phrase_table_char);
        !phrases::holds(before.ch, after.ch)
            && (self.phrases.contains(&right.offset) || tailored_break(left, next, after.rules))
    }

    /// Whether a line may end between the characters of the units `at` and `at + 1`.
    fn between(&self, at: usize) -> bool {
        let units = &self.text.units;
        let right = &units[at + 1];
        let (before, after) = (&self.chars[units[at].index], &self.chars[right.index]);
        let two_before = at
            .checked_sub(1)
            .map(|at| &units[at])
            .filter(|unit| unit.atomic.is_none())
            .map(|unit| self.chars[unit.index].ch);
        let usual = if before.ch.is_ascii() && after.ch.is_ascii() {
            ascii_break(two_before, before.ch, after.ch)
        } else {
            self.table.contains(&right.offset)
        };
        if breaks_anywhere(after) {
            return usual || self.graphemes.contains(&right.offset);
        }
        let word_break = before.break_all
            && after.break_all
            && before.ch.is_ascii_alphanumeric()
            && after.ch.is_ascii_alphanumeric();
        // `word-break: keep-all` keeps letters together.
        let base = cluster_base(
            units[..=at]
                .iter()
                .rev()
                .take_while(|unit| unit.atomic.is_none())
                .map(|unit| self.chars[unit.index].ch),
        );
        word_break
            || (usual || tailored_break(before.ch, after.ch, after.rules))
                && !base.is_some_and(|base| kept_together(base, after.ch, after.rules))
    }
}

impl Breaks {
    pub fn of(chars: &[InlineChar], items: &[InlineItem], block_wraps: bool) -> Self {
        let mut breaks = Self {
            before: vec![false; chars.len()],
            phrases: vec![false; chars.len()],
            block_wraps,
        };
        let text = BreakText::of(chars, items);
        if text.units.len() < 2 {
            return breaks;
        }
        let text = TextBreaks::of(chars, text);
        for (at, pair) in text.text.units.windows(2).enumerate() {
            let [left, right] = pair else { continue };
            let (before, after) = (&chars[left.index], &chars[right.index]);
            let separator =
                |unit: &Unit, part: &InlineChar| unit.atomic.is_none() && wrapping_space(part.ch);
            let paired = before.glyph.pair != 0 && before.glyph.pair == after.glyph.pair;
            let [usual, phrases] = if right.forced {
                [true; 2]
            } else if paired
                || separator(left, before)
                || separator(right, after)
                || !breaks.wraps_between(items, before.item, after.item)
            {
                [false; 2]
            } else if left.atomic.is_some() || right.atomic.is_some() {
                // Chrome breaks around every atomic inline, whatever is beside it.
                [true; 2]
            } else {
                [text.between(at), text.between_phrases(at)]
            };
            // A soft hyphen before the next character is a break too. Text that does not
            // wrap has none, and neither has a phrase.
            let hyphen = !paired && before.hyphen_after.is_some() && left.atomic.is_none();
            let usual = usual || hyphen;
            let phrases = phrases || hyphen && !before.rules.phrases;
            if usual || phrases {
                // The start edges of boxes stay with the content that follows them.
                let mut index = right.index;
                let ruby = after.glyph.pair;
                while index > left.index + 1
                    && chars[index - 1].edge.is_some()
                    && (chars[index - 1].ch == INLINE_EDGE_OPEN
                        || ruby != 0 && chars[index - 1].glyph.pair == ruby)
                {
                    index -= 1;
                }
                breaks.before[index] = usual;
                breaks.phrases[index] = phrases;
            }
        }
        breaks
    }

    /// Whether a word ends before this character.
    pub fn before(&self, index: usize) -> bool {
        self.before[index] || self.phrases[index]
    }

    /// CSS Text 3 §5.1: the nearest box around both sides of a break decides whether text
    /// wraps there.
    fn wraps_between(
        &self,
        items: &[InlineItem],
        left: Option<usize>,
        right: Option<usize>,
    ) -> bool {
        let outside = |item: Option<usize>| match atomic_root(items, item) {
            Some(root) => items[root].parent,
            None => item,
        };
        let (left, right) = (outside(left), outside(right));
        let ancestors =
            |item: Option<usize>| std::iter::successors(item, |index| items[*index].parent);
        ancestors(left)
            .find(|item| left == right || ancestors(right).any(|other| other == *item))
            .map_or(self.block_wraps, |item| {
                wraps(&items[item].style.white_space)
            })
    }

    /// Mark every token no line may end before. `spans` are the characters of each token.
    pub fn join(&self, tokens: &mut [InlineToken], spans: &[(usize, usize)], chars: &[InlineChar]) {
        // The last character before the token that is no box edge or place.
        let mut last: Option<&InlineChar> = None;
        for (token, (start, end)) in tokens.iter_mut().zip(spans) {
            let content = &chars[*start..*end];
            let joined = |before: &[bool]| {
                last.is_some_and(|last| {
                    if before[*start] || matches!(last.ch, '\n' | '\r') {
                        false
                    } else if token.space {
                        !wraps(&content[0].style.white_space)
                    } else if wrapping_space(last.ch) {
                        !wraps(&last.style.white_space)
                    } else {
                        true
                    }
                })
            };
            if !token.stays() {
                token.joined = joined(&self.phrases);
                token.joined_in_parts = joined(&self.before);
            }
            last = content
                .iter()
                .rev()
                .find(|part| part.edge.is_none())
                .or(last);
        }
    }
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
    /// Room over the first and under the last line for the tallest glyphs of the font.
    pub padding: FontPadding,
    /// The lines shown under a line clamp. The last of them is the one trimmed.
    pub limit: Option<usize>,
}

/// Why a baseline-to-edge distance is not laid out.
pub(super) const BASELINE_OFFSET_PADDING: &str =
    "firstBaselineOffset: a baseline distance over a percentage padding is not laid out";
pub(super) const BASELINE_OFFSET_BLOCK_CHILDREN: &str =
    "firstBaselineOffset: the first and last lines inside block children are not moved";
pub(super) const BASELINE_OFFSET_NO_TEXT: &str =
    "firstBaselineOffset: the baseline that a box without text gives its parent is not laid out";

/// Whether a style sets the distance of the first or last baseline from its edge.
pub(super) fn has_baseline_offset(style: &ComputedStyle) -> bool {
    [
        sm::StyleProperty::FirstBaselineOffset,
        sm::StyleProperty::LastBaselineOffset,
    ]
    .into_iter()
    .any(|property| {
        matches!(
            style.values.get(&property),
            Some(sm::StyleValue::Length { .. })
        )
    })
}

impl BoxTrim {
    /// The trim of a block from its first available font. `text` is that font's ascent and
    /// descent as line layout rounds them, `cap` its cap height, `ex` its x-height and
    /// `alphabetic` the baseline itself. `ideographic` is the edge of the em box; `ideographic-ink`
    /// needs the ink of the font's ideographs and stays untrimmed.
    pub fn of(style: &ComputedStyle, text: &TextStyle, measurer: &mut dyn TextMeasurer) -> Self {
        let sides = keyword(&style.values, sm::StyleProperty::TextBoxTrim).unwrap_or("none");
        let (start, end) = match sides {
            "start" => (true, false),
            "end" => (false, true),
            "both" => (true, true),
            _ => return Self::default(),
        };
        let edges = super::text_box_edge::TextBoxEdge::of(style).measure(text, measurer);
        Self {
            start: edges.start.filter(|_| start),
            end: edges.end.filter(|_| end),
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

    /// The trim where the first and the last line have text of these scales.
    pub fn by(self, first: f64, last: f64) -> Self {
        Self {
            start: self.start.map(|over| over * first),
            end: self.end.map(|under| under * last),
            padding: self.padding.by(first, last),
            ..self
        }
    }

    /// Take the edges in the font size of the first and the last line.
    pub fn scale(&mut self, lines: &[InlineLine]) {
        let scale = |line: Option<&InlineLine>| {
            line.and_then(|line| line.fitted.as_ref())
                .map_or(1.0, |fitted| fitted.scale)
        };
        let end = self.limit.unwrap_or(lines.len()).min(lines.len());
        *self = self.by(scale(lines.first()), scale(lines[..end].last()));
    }

    /// Remove the space above the first line's over edge and below the last line's under
    /// edge.
    pub fn apply(self, lines: &mut [InlineLine]) {
        // Nothing trims a line that only keeps places.
        let end = lines
            .iter()
            .rposition(|line| !line.phantom)
            .map_or(0, |last| last + 1);
        let end = self.limit.map_or(end, |limit| end.min(limit));
        if end == 0 {
            return;
        }
        if let (Some(over), Some(first)) = (self.start, lines.first()) {
            let trimmed = first.y + first.baseline - over;
            for line in lines.iter_mut() {
                line.y -= trimmed;
            }
        }
        if let (Some(under), Some(last)) = (self.end, lines[..end].last_mut()) {
            last.trim_end = last.line_height - (last.baseline + under).max(0.0);
        }
        let FontPadding(over, under, _) = self.padding;
        for line in lines.iter_mut() {
            line.y += over;
        }
        lines[end - 1].trim_end -= under;
        if let [line] = lines {
            self.padding.fit_line(line);
        }
        if let (Some((offset, padding)), Some(first)) = (self.first_baseline, lines.first()) {
            let shift = (offset - (first.y + first.baseline)).max(0.0) - padding;
            for line in lines.iter_mut() {
                line.y += shift;
            }
        }
        if let (Some((offset, padding)), Some(last)) = (self.last_baseline, lines[..end].last_mut())
        {
            let below = last.line_height - last.trim_end - last.baseline;
            last.trim_end -= (offset - below).max(0.0) - padding;
        }
    }
}

/// The spare room and, for a fitted face, its unsnapped top and bottom in
/// device pixels. The strut scales its original rounded ascent and descent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct FontPadding(pub f64, f64, Option<Extents>);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Extents {
    ascent: f64,
    descent: f64,
    top: f64,
    bottom: f64,
    device: f64,
}

impl FontPadding {
    /// A single natural line of the fitted face has its own ascent and descent.
    /// Keep both edges of the padded box and the baseline in place. Otherwise
    /// snapping the fractional line top can move an already exact baseline.
    fn fit_line(self, line: &mut InlineLine) {
        let Some(metrics) = self.2 else { return };
        let above = metrics.top.ceil() / metrics.device - self.0;
        let below = metrics.bottom.ceil() / metrics.device - self.1;
        if !line.groups.is_empty() || line.baseline != above || line.line_height != above + below {
            return;
        }
        let ascent = metrics.ascent.round() / metrics.device;
        let descent = metrics.descent.round() / metrics.device;
        line.y += above - ascent;
        line.baseline = ascent;
        line.line_height = ascent + descent;
        line.trim_end += descent - below;
    }

    fn by(self, first: f64, last: f64) -> Self {
        let Some(extents) = self.2 else {
            return Self(self.0 * first, self.1 * last, None);
        };
        // Apply the outward rounding once, after fitting. Keep the strut
        // contribution separate from the font's full design-space bounds.
        let side = |extent: f64, padding: f64, scale: f64| {
            let natural = extent.ceil() / extents.device - padding;
            (extent * scale).ceil() / extents.device - natural * scale
        };
        Self(
            side(extents.top, self.0, first),
            side(extents.bottom, self.1, last),
            Some(Extents {
                ascent: extents.ascent * first,
                descent: extents.descent * last,
                top: extents.top * first,
                bottom: extents.bottom * last,
                ..extents
            }),
        )
    }
}

/// Why the room for the tallest glyphs of a font is not laid out.
pub(super) const FONT_EXTENTS: &str =
    "fontExtentPadding: the font does not say how far its tallest glyphs reach";

/// How much further than the ascent and descent the tallest glyphs of the font reach:
/// Android `includeFontPadding` starts the first line at `FontMetrics.top` and ends the last
/// one at `FontMetrics.bottom`, both rounded outwards to whole pixels of the screen. The line
/// box itself has whole CSS pixels over and under its baseline, which the room is added to.
pub(super) fn font_padding(
    style: &ComputedStyle,
    text: &TextStyle,
    measurer: &mut dyn TextMeasurer,
) -> Result<FontPadding, &'static str> {
    if keyword(&style.values, sm::StyleProperty::FontExtentPadding) != Some("font-extents") {
        return Ok(FontPadding::default());
    }
    let natural = TextStyle {
        line_height: None,
        ..text.clone()
    };
    let (ascent, descent) = measurer
        .first_available_font_metrics(&natural)
        .ok_or(FONT_EXTENTS)?;
    let (top, bottom) = measurer
        .font_metrics(&natural)
        .glyph_extent
        .ok_or(FONT_EXTENTS)?;
    let device = Some(measurer.device_scale())
        .filter(|device| device.is_finite() && *device > 0.0)
        .unwrap_or(1.0);
    let outwards = |extent: f64| (extent * device).ceil() / device;
    let fitted = keyword(&style.values, sm::StyleProperty::TextFit) == Some("grow-shrink");
    Ok(FontPadding(
        outwards(top) - ascent.round(),
        outwards(bottom) - descent.round(),
        fitted.then_some(Extents {
            ascent: ascent * device,
            descent: descent * device,
            top: top * device,
            bottom: bottom * device,
            device,
        }),
    ))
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
        if lines[index].phantom {
            lines[index].y += offset;
            continue;
        }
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

/// The base character of the last cluster of a text, whose characters come last first: combining marks, variation
/// selectors and joiners belong to the character before them (UAX #14 LB9).
pub(super) fn cluster_base(chars: impl Iterator<Item = char>) -> Option<char> {
    let mut last = None;
    for ch in chars {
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

/// The part of the extra line height that goes above the glyphs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Share {
    /// CSS: half of it, in whole pixels.
    #[default]
    Half,
    /// `leadingDistribution` as a number, which keeps its fraction: a native text system
    /// rounds the baseline and not the leading (Flutter `TextLeadingDistribution.even`).
    Part(f64),
    /// By the ascent and the descent.
    Proportional,
    /// As `Part`, or by the ascent and the descent without a number, and then the line and what it
    /// has above its baseline are rounded (`fontMetricsRounding: line`).
    Whole(Option<f64>),
    /// Keep both sides fractional until the line has all its runs and its strut.
    FromBottom(Option<f64>),
}

impl Share {
    fn with_rounding(self, rounding: Option<&str>) -> Self {
        let part = match self {
            Self::Half => Some(0.5),
            Self::Part(part) => Some(part),
            Self::Proportional => None,
            Self::Whole(part) | Self::FromBottom(part) => part,
        };
        match rounding {
            Some("line") => Self::Whole(part),
            Some("line-from-bottom") => Self::FromBottom(part),
            _ => self,
        }
    }

    /// The ascent and the descent of a font that the leading goes around: whole pixels, as
    /// browsers round them, unless a native share says otherwise.
    pub(super) fn around(self, (ascent, descent): (f64, f64)) -> (f64, f64) {
        match self {
            Self::Part(_) | Self::Whole(_) | Self::FromBottom(_) => (ascent, descent),
            Self::Half | Self::Proportional => (ascent.round(), descent.round()),
        }
    }
}

/// The part of the leading above the glyphs that follows their ascent and descent.
fn by_ascent(ascent: f64, descent: f64, leading: f64) -> f64 {
    let content = ascent + descent;
    if content > 0.0 {
        leading * ascent / content
    } else {
        leading / 2.0
    }
}

/// Distribute the leading of one inline font contribution over its ascent and descent.
pub(super) fn leading(ascent: f64, descent: f64, line_height: f64, share: Share) -> (f64, f64) {
    let leading = line_height - ascent - descent;
    let above = match share {
        // CSS half-leading; the floor matches the fixed-point line layout verified elsewhere.
        Share::Half => {
            return crate::inline_leading_metrics(ascent, descent, line_height);
        }
        Share::Part(share) | Share::FromBottom(Some(share)) => leading * share,
        Share::Proportional | Share::FromBottom(None) => by_ascent(ascent, descent, leading),
        Share::Whole(share) => {
            let above = share.map_or_else(
                || by_ascent(ascent, descent, leading),
                |part| leading * part,
            );
            let above = (ascent + above).round();
            return (above, line_height.round() - above);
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
            viewport_gutter: 0.0,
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
            wave_dash: cj,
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
        // Small kana and the prolonged sound mark are ideographs for the table, except under
        // strict.
        for (strictness, relaxed) in [
            (Strictness::Auto, true),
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
        assert_eq!(cluster_base("か\u{3099}".chars().rev()), Some('か'));
        assert_eq!(cluster_base("葛\u{e0100}".chars().rev()), Some('葛'));
        assert_eq!(cluster_base("a".chars().rev()), Some('a'));
        assert_eq!(cluster_base("".chars().rev()), None);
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
        assert_eq!(TextRules::default().leading_share, Share::Half);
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
        // CSS 2.1 §10.8.1 gives a percentage of the line height the font size as its base.
        let percent = sm::StyleValue::Length {
            value: 25.0,
            unit: sm::LengthUnit::Percent,
        };
        let spaced = of(&style(&[(sm::StyleProperty::LineSpacing, percent)]));
        assert_eq!(spaced.line_spacing, 4.0);
    }

    #[test]
    fn leading_goes_where_the_share_says() {
        assert_eq!(leading(10.0, 4.0, 20.0, Share::Half), (13.0, 7.0));
        assert_eq!(leading(10.0, 4.0, 20.0, Share::Part(0.0)), (10.0, 10.0));
        assert_eq!(leading(10.0, 4.0, 20.0, Share::Part(1.0)), (16.0, 4.0));
        // An odd extra keeps its half, which CSS rounds down.
        assert_eq!(leading(10.0, 4.0, 19.0, Share::Half), (12.0, 7.0));
        assert_eq!(leading(10.0, 4.0, 19.0, Share::Part(0.5)), (12.5, 6.5));
        let (above, below) = leading(12.0, 4.0, 24.0, Share::Proportional);
        assert_eq!((above, below), (18.0, 6.0));
        let proportional = of(&style(&[(
            sm::StyleProperty::LeadingDistribution,
            word("proportional"),
        )]));
        assert_eq!(proportional.leading_share, Share::Proportional);
        let top = of(&style(&[(
            sm::StyleProperty::LeadingDistribution,
            sm::StyleValue::Number { value: 0.0 },
        )]));
        assert_eq!(top.leading_share, Share::Part(0.0));
    }

    /// Roboto in Flutter: a line of `12 * 1.43` is 17 high with its baseline at 13
    /// (`tooltip+desktop-material3`), and one of 16 for 11px has it at 12 (the `100+` of
    /// `list-row+both-material3`), a pixel lower than with a rounded ascent.
    #[test]
    fn a_whole_line_is_rounded_with_its_leading() {
        let roboto = |size: f64, height: f64, share: Share| {
            let (ascent, descent) = share.around((size * 1900.0 / 2048.0, size * 500.0 / 2048.0));
            leading(ascent, descent, height, share)
        };
        let whole = of(&style(&[(
            sm::StyleProperty::FontMetricsRounding,
            word("line"),
        )]));
        assert_eq!(whole.leading_share, Share::Whole(Some(0.5)));
        for (size, height, line) in [
            (11.0, 16.0, (12.0, 4.0)),
            (12.0, 17.16, (13.0, 4.0)),
            (14.0, 20.0, (15.0, 5.0)),
            (16.0, 24.0, (17.0, 7.0)),
            // The recorded lines are 20 and 28 high, not the sum of two rounded sides.
            (13.0, 19.5, (14.0, 6.0)),
            (22.0, 27.94, (21.0, 7.0)),
        ] {
            assert_eq!(roboto(size, height, whole.leading_share), line);
        }
        assert_eq!(roboto(11.0, 16.0, Share::Half), (11.0, 5.0));
        // `TextLeadingDistribution.proportional`: 20 * 1900 / 2400.
        assert_eq!(roboto(14.0, 20.0, Share::Whole(None)), (16.0, 4.0));
    }
}
