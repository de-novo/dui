//! Space between and inside East Asian characters: `text-autospace` puts a space between
//! ideographs and letters, `text-spacing-trim` draws full-width punctuation at half its width
//! (CSS Text 4 §8), and justified lines expand between ideographs or between all characters
//! (CSS Text 4 §6.4).
//!
//! The half-width form is the font's own (`halt`), so punctuation of a font without it keeps
//! its width, as in Chrome.

use super::{
    inline::{
        items::{InlineChar, InlineLineEntry, InlineToken},
        line_box::InlineLine,
    },
    shared_style::SharedStyle,
    style_values::keyword,
};
use crate::{
    measure::{TextMeasurer, TextStyle},
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};
use unicode_segmentation::UnicodeSegmentation;

const HALF_WIDTH: &str = "halt";

/// What `text-autospace` separates from ideographs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Autospace {
    pub letters: bool,
    pub digits: bool,
}

impl Autospace {
    /// Chrome's initial value is `no-autospace`.
    pub fn of(style: &ComputedStyle) -> Self {
        let value = keyword(&style.values, sm::StyleProperty::TextAutospace).unwrap_or_default();
        let has = |name: &str| value.split(' ').any(|part| part == name);
        let all = has("normal") || has("auto");
        Self {
            letters: all || has("ideograph-alpha"),
            digits: all || has("ideograph-numeric"),
        }
    }
}

/// Where a side of a line trims full-width punctuation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Trim {
    Never,
    /// At a line start: on every line but the first one and those after a forced break. At a
    /// line end: when the character does not fit otherwise.
    #[default]
    Sometimes,
    Always,
}

/// CSS Text 4 §8.4 `text-spacing-trim`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SpacingTrim {
    pub start: Trim,
    pub end: Trim,
    pub adjacent: bool,
    pub all: bool,
}

impl Default for SpacingTrim {
    fn default() -> Self {
        Self {
            start: Trim::Never,
            end: Trim::Sometimes,
            adjacent: true,
            all: false,
        }
    }
}

impl SpacingTrim {
    pub fn of(style: &ComputedStyle) -> Self {
        let mut trim = Self::default();
        let value = keyword(&style.values, sm::StyleProperty::TextSpacingTrim).unwrap_or_default();
        for part in value.split(' ') {
            match part {
                "space-all" => {
                    (trim.start, trim.end, trim.adjacent) = (Trim::Never, Trim::Never, false);
                }
                "space-first" => trim.start = Trim::Sometimes,
                "trim-start" => trim.start = Trim::Always,
                "trim-both" => (trim.start, trim.end) = (Trim::Always, Trim::Always),
                "trim-all" => trim.all = true,
                "space-end" => trim.end = Trim::Never,
                "trim-end" => trim.end = Trim::Always,
                "space-adjacent" => trim.adjacent = false,
                _ => {}
            }
        }
        trim
    }
}

/// A full-width punctuation character that has a half-width form.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Punctuation {
    opens: bool,
    /// What the half-width form saves.
    half: f64,
    /// The character is half-width inside a line.
    halved: bool,
    trim: SpacingTrim,
}

/// The space after and inside one character or one segment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Glyph {
    /// The space `text-autospace` adds after it.
    pub after: f64,
    /// The letter spacing in its advance that the end of a line leaves out
    /// (`letterSpacingEdges: trim`).
    pub trailing: f64,
    pub punctuation: Option<Punctuation>,
    /// Automatic hyphenation divides the word after it.
    pub divided: bool,
    /// The base and annotation of a ruby it belongs to (see `ruby`), or zero.
    pub pair: usize,
    /// It is part of an annotation, or the end of the pair.
    pub annotation: bool,
    pub pair_end: bool,
    /// How far an annotation reaches over the text on this side of its base. At the edge of
    /// a line it has nothing to reach over.
    pub overhang: f64,
    /// The space before (`Some(true)`) or after a base that the annotation covers outside the
    /// ruby's own box.
    pub outside: Option<bool>,
}

impl Glyph {
    /// Whether the character `self` belongs to may share a segment with the one after it.
    pub fn joins(self, next: Self) -> bool {
        self.after == 0.0
            && self.punctuation.is_none()
            && next.punctuation.is_none()
            && (self.pair, self.annotation) == (next.pair, next.annotation)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Open,
    Close,
    Middle,
    Space,
}

/// The side of its cell a punctuation character stands on, and whether it is full-width.
fn side(ch: char, style: &TextStyle, measurer: &mut dyn TextMeasurer) -> Option<(Side, bool)> {
    let full = match ch {
        '〈' | '《' | '「' | '『' | '【' | '〔' | '〖' | '〘' | '〚' | '〝' | '（' | '［'
        | '｛' | '｟' => Side::Open,
        '〉' | '》' | '」' | '』' | '】' | '〕' | '〗' | '〙' | '〛' | '〞' | '〟' | '）'
        | '］' | '｝' | '｠' => Side::Close,
        // Their place in the cell differs by region: the font tells it.
        '、' | '。' | '，' | '．' | '：' | '；' => {
            // The cell is one em wide.
            let middle = style.font.size / 2.0;
            match measurer.glyph_ink(ch.encode_utf8(&mut [0; 4]), style) {
                Some((_, right)) if right <= middle => Side::Close,
                Some((left, _)) if left >= middle => Side::Open,
                Some(_) => Side::Middle,
                None if matches!(ch, '：' | '；') => Side::Middle,
                None => Side::Close,
            }
        }
        '・' => Side::Middle,
        '\u{3000}' => Side::Space,
        '(' | '[' | '{' | '“' | '‘' | '«' | '‹' | '„' | '‚' => {
            return Some((Side::Open, false));
        }
        ')' | ']' | '}' | '”' | '’' | '»' | '›' => return Some((Side::Close, false)),
        _ => return None,
    };
    Some((full, true))
}

fn with_half_width(style: &TextStyle) -> TextStyle {
    let mut style = style.clone();
    style.font.features.push(sm::FontFeatureSetting {
        tag: HALF_WIDTH.to_owned(),
        value: 1,
    });
    style
}

/// The half-width form, or the full one when the style has the half-width one.
fn other_form(style: &TextStyle) -> TextStyle {
    let mut other = style.clone();
    other.font.features.retain(|part| part.tag != HALF_WIDTH);
    if other.font.features.len() == style.font.features.len() {
        return with_half_width(style);
    }
    other
}

fn in_table(table: &[(u32, u32)], ch: char) -> bool {
    let code = ch as u32;
    let after = table.partition_point(|&(start, _)| start <= code);
    after > 0 && code <= table[after - 1].1
}

fn letter(ch: char) -> bool {
    ch.is_alphabetic()
        && !in_table(&EXPANDING, ch)
        && !in_table(&IDEOGRAPHIC, ch)
        && !matches!(ch as u32, 0x2160..=0x2188 | 0x24b6..=0x24e9)
}

/// CSS Text 4 §8.4.1 separates decimal digits (Nd) from ideographs. Fullwidth
/// digits already occupy their own cell. Other numeric characters, such as
/// fractions and number signs, do not take this space.
fn digit(ch: char) -> bool {
    ch.is_ascii_digit()
        || (!ch.is_ascii()
            && !('０'..='９').contains(&ch)
            && ch.general_category() == GeneralCategory::DecimalNumber)
}

fn mark(ch: char) -> bool {
    matches!(ch as u32, 0x300..=0x36f | 0x1ab0..=0x1aff | 0x1dc0..=0x1dff | 0x20d0..=0x20ff
        | 0x302a..=0x302f | 0x3099..=0x309a | 0xfe00..=0xfe0f | 0xfe20..=0xfe2f
        | 0xe0100..=0xe01ef)
}

/// The letter spacing a line may leave out after each character. A tab, a line break and a box
/// have none in their advance.
pub(super) fn mark_trailing(chars: &mut [InlineChar]) {
    let spaced = |part: &&mut InlineChar| {
        part.rules.trim_letter_edges
            && part.edge.is_none()
            && !matches!(part.ch, '\t' | '\n' | '\r' | '\u{fffc}')
    };
    for part in chars.iter_mut().filter(spaced) {
        part.glyph.trailing = part.style.font.letter_spacing;
    }
}

/// The letter spacing in the width of a token that a line leaves out when it ends with it.
pub(super) fn trailing(token: &InlineToken) -> f64 {
    changing(token, true).map_or(0.0, |segment| segment.glyph.trailing)
}

/// The part of [`trailing`] that `entry` left out. A hyphen after the token gives up its own
/// letter spacing instead.
pub(super) fn end_spacing(token: &InlineToken, entry: &InlineLineEntry) -> f64 {
    if entry.end_change != 0.0 && entry.hyphen == 0.0 {
        trailing(token)
    } else {
        0.0
    }
}

/// The part of [`end_spacing`] in `segment`.
pub(super) fn left_out(
    token: &InlineToken,
    segment: &super::inline::items::InlineSegment,
    entry: &InlineLineEntry,
) -> f64 {
    if changing(token, true).is_some_and(|part| std::ptr::eq(part, segment)) {
        end_spacing(token, entry)
    } else {
        0.0
    }
}

/// Find the space each character has after it, and draw the punctuation that is half-width
/// beside its neighbours in that form. Box edges do not separate characters.
pub(super) fn prepare(chars: &mut [InlineChar], measurer: &mut dyn TextMeasurer) {
    let needed = |part: &InlineChar| part.edge.is_none() && !part.ch.is_ascii();
    if !chars.iter().any(needed) {
        return;
    }
    let mut previous: Option<usize> = None;
    let mut base = '\0';
    let mut kinds: Vec<Option<(Side, bool)>> = vec![None; chars.len()];
    for index in 0..chars.len() {
        if chars[index].edge.is_some() || chars[index].glyph.annotation {
            continue;
        }
        let ch = chars[index].ch;
        kinds[index] = side(ch, &chars[index].style, measurer);
        if mark(ch) && previous.is_some() {
            previous = Some(index);
            continue;
        }
        let before = std::mem::replace(&mut base, ch);
        let Some(last) = previous.replace(index) else {
            continue;
        };
        if chars[last].list_marker != chars[index].list_marker {
            continue;
        }
        let rules = chars[index].rules.autospace;
        let takes = |ch| (rules.letters && letter(ch)) || (rules.digits && digit(ch));
        let pair = (in_table(&IDEOGRAPHIC, before) && takes(ch))
            || (takes(before) && in_table(&IDEOGRAPHIC, ch));
        if pair && chars[last].rules.autospace == rules {
            chars[last].glyph.after = chars[last].style.font.size / 8.0;
        }
    }
    let beside = |index: usize, step: isize| {
        let mut at = index;
        loop {
            at = at.checked_add_signed(step).filter(|at| *at < chars.len())?;
            if chars[at].edge.is_none() {
                break (chars[at].list_marker == chars[index].list_marker)
                    .then_some(kinds[at])?
                    .map(|(side, _)| side);
            }
        }
    };
    let found: Vec<(usize, bool, bool)> = (0..chars.len())
        .filter_map(|index| match kinds[index]? {
            (Side::Open, true) => Some((index, true, beside(index, -1).is_some())),
            (Side::Close, true) => Some((
                index,
                false,
                beside(index, 1).is_some_and(|next| next != Side::Open),
            )),
            _ => None,
        })
        .collect();
    let mut known: Vec<(char, SharedStyle, f64)> = Vec::new();
    for (index, opens, beside) in found {
        let part = &mut chars[index];
        let trim = part.rules.trim;
        if trim.end == Trim::Never && trim.start == Trim::Never && !trim.adjacent && !trim.all {
            continue;
        }
        let half = match known
            .iter()
            .find(|(ch, style, _)| *ch == part.ch && *style == part.style)
        {
            Some((_, _, half)) => *half,
            None => {
                let text = part.ch.to_string();
                let half_style = with_half_width(&part.style);
                let half = measurer.measure(&text, &part.style, None).width
                    - measurer.measure(&text, &half_style, None).width;
                known.push((part.ch, part.style.clone(), half));
                half
            }
        };
        if half <= 0.0 {
            continue;
        }
        let halved = trim.all || (trim.adjacent && beside);
        if halved {
            part.style = with_half_width(&part.style).into();
        }
        part.glyph.punctuation = Some(Punctuation {
            opens,
            half,
            halved,
            trim,
        });
    }
}

/// The first or last text of a token. The text of an atomic box is on lines of its own.
fn text_segment(token: &InlineToken, last: bool) -> Option<&super::inline::items::InlineSegment> {
    if token.atomic.is_some() {
        return None;
    }
    let mut text = token.segments.iter().filter(|part| !part.text.is_empty());
    if last { text.next_back() } else { text.next() }
}

/// The edge of a ruby whose annotation reaches over the text before or after it, when the
/// token starts or ends with it.
fn overhang(token: &InlineToken, last: bool) -> Option<&super::inline::items::InlineSegment> {
    let edge = |part: &&super::inline::items::InlineSegment| part.glyph.overhang != 0.0;
    let mut outside = token
        .segments
        .iter()
        .take_while(|part| part.text.is_empty());
    let mut after = token
        .segments
        .iter()
        .rev()
        .take_while(|part| part.text.is_empty());
    if last {
        after.find(edge)
    } else {
        outside.find(edge)
    }
}

/// The segment that takes what a line start or end changes.
fn changing(token: &InlineToken, last: bool) -> Option<&super::inline::items::InlineSegment> {
    overhang(token, last).or_else(|| text_segment(token, last))
}

/// What a token that starts a line gains over its width inside one. `first` is a line that
/// starts the block or follows a forced break.
pub(super) fn start_of_line(token: &InlineToken, first: bool) -> f64 {
    if let Some(edge) = overhang(token, false) {
        return edge.glyph.overhang;
    }
    let Some(punctuation) = text_segment(token, false)
        .and_then(|segment| segment.glyph.punctuation)
        .filter(|punctuation| punctuation.opens)
    else {
        return 0.0;
    };
    let wanted = punctuation.trim.all
        || match punctuation.trim.start {
            Trim::Never => false,
            Trim::Sometimes => !first,
            Trim::Always => true,
        };
    match (punctuation.halved, wanted) {
        (true, false) => punctuation.half,
        (false, true) => -punctuation.half,
        _ => 0.0,
    }
}

/// The part of a token's width that a line may leave out when it ends with the token.
pub(super) fn end_slack(token: &InlineToken) -> f64 {
    if let Some(edge) = overhang(token, true) {
        return -edge.glyph.overhang;
    }
    let Some(segment) = text_segment(token, true) else {
        return 0.0;
    };
    let closing = segment
        .glyph
        .punctuation
        .filter(|part| !part.opens && !part.halved && part.trim.end != Trim::Never);
    segment.glyph.after + segment.glyph.trailing + closing.map_or(0.0, |part| part.half)
}

/// Leave out what does not count at the end of a line.
pub(super) fn end_line(
    entries: &mut [InlineLineEntry],
    line_width: &mut f64,
    tokens: &[InlineToken],
    limit: f64,
) {
    let Some((entry, segment)) = entries.iter_mut().rev().find_map(|entry| {
        let token = &tokens[entry.token?];
        if token.stays() || token.collapsible_space() || token.pre_wrap_space() {
            return None;
        }
        Some((entry, changing(token, true)?))
    }) else {
        return;
    };
    if segment.glyph.overhang != 0.0 {
        entry.end_change = segment.glyph.overhang;
        entry.width += segment.glyph.overhang;
        *line_width += segment.glyph.overhang;
        return;
    }
    let trailing = segment.glyph.trailing;
    let mut change = -segment.glyph.after;
    if entry.hyphen == 0.0 {
        change -= trailing;
    } else {
        entry.hyphen -= trailing;
        entry.width -= trailing;
        *line_width -= trailing;
    }
    if let Some(part) = segment.glyph.punctuation.filter(|part| !part.opens) {
        let over = *line_width + change > limit + 0.01;
        let wanted = match part.trim.end {
            Trim::Never => false,
            Trim::Sometimes => over,
            Trim::Always => true,
        };
        if wanted && !part.halved {
            change -= part.half;
        }
    }
    entry.end_change = change;
    entry.width += change;
    *line_width += change;
}

/// What `entry` changes in the width of `segment` of its token.
pub(super) fn segment_change(
    token: &InlineToken,
    segment: &super::inline::items::InlineSegment,
    entry: &InlineLineEntry,
) -> f64 {
    let mut change = 0.0;
    let is = |other: Option<&super::inline::items::InlineSegment>| {
        other.is_some_and(|part| std::ptr::eq(part, segment))
    };
    if entry.start_change != 0.0 && is(changing(token, false)) {
        change += entry.start_change;
    }
    if entry.end_change != 0.0 && is(changing(token, true)) {
        change += entry.end_change;
    }
    if !entry.spread.is_empty()
        && let Some(index) = token
            .segments
            .iter()
            .position(|part| std::ptr::eq(part, segment))
        && let Some(spread) = entry.spread.get(index)
    {
        change += spread.width(&segment.text);
    }
    change
}

/// The style a segment is drawn in on its line.
pub(super) fn segment_style(
    token: &InlineToken,
    index: usize,
    entry: &InlineLineEntry,
) -> TextStyle {
    let segment = &token.segments[index];
    let is = |last: bool| text_segment(token, last).is_some_and(|part| std::ptr::eq(part, segment));
    let mut style = (*segment.style).clone();
    let turned = (entry.start_change != 0.0 && overhang(token, false).is_none() && is(false))
        || (is(true)
            && entry.end_change + segment.glyph.after + left_out(token, segment, entry) < -0.001);
    if turned {
        style = other_form(&style);
    }
    if let Some(spread) = entry.spread.get(index) {
        style.font.letter_spacing += spread.inside;
    }
    style
}

/// Whether the text after this segment starts apart from its last glyph.
pub(super) fn ends_apart(token: &InlineToken, index: usize, entry: &InlineLineEntry) -> bool {
    token.segments[index].glyph.after != 0.0
        || entry
            .spread
            .get(index)
            .is_some_and(|spread| *spread != Spread::default())
}

/// What justification adds to one segment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Spread {
    /// After each character.
    inside: f64,
    /// After the last character, on top of `inside`.
    after: f64,
}

impl Spread {
    fn width(self, text: &str) -> f64 {
        if self.inside == 0.0 {
            return self.after;
        }
        self.inside * text.graphemes(true).count() as f64 + self.after
    }
}

/// Where a justified line expands (CSS Text 4 §6.4.3 `text-justify`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Justify {
    None,
    /// At word separators, and around ideographs and symbols.
    #[default]
    Auto,
    Words,
    Characters,
}

impl Justify {
    pub fn of(style: &ComputedStyle) -> Self {
        let value = keyword(&style.values, sm::StyleProperty::TextJustify).unwrap_or("auto");
        match value.split(' ').next() {
            Some("none") => Self::None,
            Some("inter-word") => Self::Words,
            Some("inter-character" | "distribute") => Self::Characters,
            _ => Self::Auto,
        }
    }

    fn expands(self, before: Unit, after: Unit) -> bool {
        match self {
            Self::None => false,
            Self::Words => before == Unit::Space,
            Self::Auto => {
                before == Unit::Space || before == Unit::Ideograph || after == Unit::Ideograph
            }
            Self::Characters => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    Space,
    Ideograph,
    Other,
}

fn unit(ch: char) -> Unit {
    match ch {
        ' ' | '\u{a0}' => Unit::Space,
        _ if in_table(&EXPANDING, ch) => Unit::Ideograph,
        _ => Unit::Other,
    }
}

/// Whether a text is spread between two characters.
pub(super) fn may_spread(before: char, after: char) -> bool {
    !mark(after) && Justify::Auto.expands(unit(before), unit(after))
}

/// Whether two characters expand alike, so that they may share a segment.
pub(super) fn expand_alike(a: char, b: char) -> bool {
    a.is_ascii() && b.is_ascii() || mark(b) || unit(a) == unit(b)
}

/// Share `free` among the places where the line may expand. A tab keeps the text before it in
/// place.
pub(super) fn justify(
    line: &mut InlineLine,
    tokens: &[InlineToken],
    free: f64,
    mode: Justify,
) -> bool {
    let from = line
        .entries
        .iter()
        .rposition(|entry| entry.token.is_some_and(|index| tokens[index].tab.is_some()))
        .map_or(0, |tab| tab + 1);
    // The segments with text or an atomic box: their place, characters and kinds.
    let mut parts: Vec<(usize, usize, usize, Unit, Unit)> = Vec::new();
    let mut pair: Option<(Unit, Unit)> = None;
    for (at, entry) in line.entries.iter().enumerate().skip(from) {
        let Some(token) = entry.token.map(|index| &tokens[index]) else {
            continue;
        };
        if token.atomic.is_some() {
            parts.push((at, 0, 0, Unit::Other, Unit::Other));
            continue;
        }
        for (index, segment) in token.segments.iter().enumerate() {
            // A base with its annotation is one piece, which expands like its text.
            if segment.glyph.pair != 0 {
                if !segment.glyph.annotation {
                    let mut text = segment.text.chars().map(unit);
                    if let Some(first) = text.next() {
                        let last = text.next_back().unwrap_or(first);
                        pair = Some((pair.map_or(first, |known| known.0), last));
                    }
                }
                if segment.glyph.pair_end {
                    let (first, last) = pair.take().unwrap_or((Unit::Other, Unit::Other));
                    parts.push((at, index, 1, first, last));
                }
                continue;
            }
            let mut text = segment.text.chars().filter(|ch| !mark(*ch));
            let Some(first) = text.next() else {
                continue;
            };
            let last = text.next_back().unwrap_or(first);
            let count = segment.text.graphemes(true).count();
            parts.push((at, index, count, unit(first), unit(last)));
        }
    }
    let content = |part: &(usize, usize, usize, Unit, Unit)| part.3 != Unit::Space;
    let (Some(first), Some(last)) = (
        parts.iter().position(content),
        parts.iter().rposition(content),
    ) else {
        return false;
    };
    let parts = &parts[first..=last];
    let gaps: Vec<(bool, bool)> = parts
        .iter()
        .enumerate()
        .map(|(at, part)| {
            let inside = part.2 > 1 && mode.expands(part.3, part.3);
            let after = parts
                .get(at + 1)
                .is_some_and(|next| mode.expands(part.4, next.3));
            (inside, after)
        })
        .collect();
    let count: usize = gaps
        .iter()
        .zip(parts)
        .map(|((inside, after), part)| {
            usize::from(*inside) * part.2.saturating_sub(1) + usize::from(*after)
        })
        .sum();
    if count == 0 {
        return false;
    }
    let share = free / count as f64;
    for ((inside, after), (at, index, characters, ..)) in gaps.into_iter().zip(parts) {
        let entry = &mut line.entries[*at];
        let mut spread = Spread::default();
        if inside {
            spread.inside = share;
            entry.width += share * (*characters as f64 - 1.0);
        }
        if after {
            entry.width += share;
        }
        // `inside` also follows the last character.
        spread.after = match (inside, after) {
            (true, false) => -share,
            (false, true) => share,
            _ => 0.0,
        };
        if spread != Spread::default() {
            if entry.spread.len() <= *index {
                entry.spread.resize(*index + 1, Spread::default());
            }
            entry.spread[*index] = spread;
        }
    }
    line.width += free;
    true
}

/// The characters that take a space beside letters and digits, measured in Chrome 159.
#[rustfmt::skip]
const IDEOGRAPHIC: [(u32, u32); 25] = [
    (0x2c7, 0x2c7), (0x2c9, 0x2cb), (0x2d9, 0x2d9), (0x2ea, 0x2eb), (0x1100, 0x11ff),
    (0x3005, 0x3007), (0x3013, 0x3013), (0x3021, 0x3029), (0x3031, 0x3035), (0x3038, 0x303c),
    (0x3041, 0x3096), (0x309b, 0x309f), (0x30a1, 0x30fa), (0x30fc, 0x30ff), (0x3105, 0x312f),
    (0x3131, 0x318e), (0x31a0, 0x31bf), (0x31f0, 0x31ff), (0x3400, 0x4dbf), (0x4e00, 0xa48c),
    (0xa960, 0xa97c), (0xac00, 0xd7fb), (0xf900, 0xfa6d), (0xfa70, 0xfad9), (0x20000, 0x3fffd),
];

/// The characters around which a justified line also expands, measured in Chrome 159.
#[rustfmt::skip]
const EXPANDING: [(u32, u32); 131] = [
    (0xa0, 0xa0), (0x2c7, 0x2c7), (0x2ca, 0x2cb), (0x2d9, 0x2d9), (0x2020, 0x2021),
    (0x2030, 0x2030), (0x203b, 0x203c), (0x2042, 0x2042), (0x2047, 0x2049), (0x2051, 0x2051),
    (0x2100, 0x2100), (0x2103, 0x2103), (0x2105, 0x2105), (0x2109, 0x210a), (0x2113, 0x2113),
    (0x2116, 0x2116), (0x2121, 0x2121), (0x212b, 0x212b), (0x213b, 0x213b), (0x2150, 0x2152),
    (0x2156, 0x215a), (0x2160, 0x216b), (0x2170, 0x217b), (0x217f, 0x217f), (0x2189, 0x2189),
    (0x2194, 0x2195), (0x2307, 0x2307), (0x2312, 0x2312), (0x231a, 0x231b), (0x23be, 0x23cc),
    (0x23ce, 0x23ce), (0x23e9, 0x23ec), (0x23f0, 0x23f0), (0x23f3, 0x23f3), (0x2423, 0x2423),
    (0x2460, 0x2492), (0x249c, 0x24ff), (0x25a0, 0x25a2), (0x25aa, 0x25ab), (0x25b1, 0x25b3),
    (0x25b6, 0x25b7), (0x25bc, 0x25bd), (0x25c0, 0x25c1), (0x25c6, 0x25c7), (0x25c9, 0x25c9),
    (0x25cb, 0x25cc), (0x25ce, 0x25d3), (0x25e2, 0x25e6), (0x25ef, 0x25ef), (0x25fd, 0x25fe),
    (0x2600, 0x2603), (0x2605, 0x2606), (0x260e, 0x260e), (0x2614, 0x2617), (0x261d, 0x261d),
    (0x2620, 0x2620), (0x2640, 0x2640), (0x2642, 0x2642), (0x2648, 0x2653), (0x2660, 0x266f),
    (0x2672, 0x267d), (0x267f, 0x267f), (0x2693, 0x2693), (0x2695, 0x2696), (0x26a0, 0x26a1),
    (0x26a7, 0x26a7), (0x26aa, 0x26ab), (0x26bd, 0x26be), (0x26c4, 0x26c5), (0x26ce, 0x26ce),
    (0x26d3, 0x26d4), (0x26ea, 0x26ea), (0x26f2, 0x26f3), (0x26f5, 0x26f5), (0x26f9, 0x26fa),
    (0x26fd, 0x26fd), (0x2705, 0x2705), (0x2708, 0x2708), (0x270a, 0x270d), (0x2713, 0x2713),
    (0x271a, 0x271a), (0x2728, 0x2728), (0x273f, 0x2740), (0x2744, 0x2744), (0x274c, 0x274c),
    (0x274e, 0x274e), (0x2753, 0x2757), (0x2763, 0x2764), (0x2776, 0x277f), (0x2795, 0x2797),
    (0x27a1, 0x27a1), (0x27b0, 0x27b0), (0x27bf, 0x27bf), (0x2b1a, 0x2b1c), (0x2b50, 0x2b50),
    (0x2b55, 0x2b55), (0x2e80, 0x2fdf), (0x2ff0, 0x3029), (0x3031, 0x3098), (0x309b, 0x312f),
    (0x3190, 0x31ef), (0x3200, 0x9fff), (0xf900, 0xfaff), (0xfe10, 0xfe12), (0xfe19, 0xfe19),
    (0xfe30, 0xfe6f), (0xff00, 0xff0c), (0xff0e, 0xff1a), (0xff1d, 0xff1d), (0xff1f, 0xff9d),
    (0xffa1, 0xffef), (0x1f004, 0x1f004), (0x1f0cf, 0x1f0cf), (0x1f100, 0x1f100),
    (0x1f110, 0x1f129), (0x1f130, 0x1f149), (0x1f150, 0x1f169), (0x1f170, 0x1f189),
    (0x1f18e, 0x1f18e), (0x1f191, 0x1f19a), (0x1f1e6, 0x1f3fa), (0x1f400, 0x1f6ff),
    (0x1f7e0, 0x1f7eb), (0x1f7f0, 0x1f7f0), (0x1f900, 0x1f9ff), (0x1fa70, 0x1fa7c),
    (0x1fa80, 0x1fac6), (0x1fac8, 0x1fadd), (0x1fadf, 0x1faeb), (0x1faef, 0x1fafa),
    (0x20000, 0x3fffd),
];
