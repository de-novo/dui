//! Ruby annotations over or under their base text (CSS Ruby 1).
//!
//! A base and its annotation stay on one line of characters: the base with the space that
//! `ruby-align` puts around and inside it, a step back, and the annotation raised over it.
//! The distances are Chrome's. A base longer than its line is not divided yet.

use super::{
    element_style::compute_element_style,
    glyph_space,
    inline::{
        items::{InlineChar, InlineItem, InlineLineEntry, InlineSegment, InlineToken},
        tokens::measured_token,
        white_space::wrapping_space,
    },
    inline_align,
    output::LayoutError,
    style_values::keyword,
    text_rules,
    tree_build::{builder::Builder, record::Record},
};
use crate::{
    measure::{TextMeasurer, TextStyle},
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;
use taffy::{
    NodeId,
    prelude::{LengthPercentageAuto, Style},
};

/// The marks around a pair in the character stream: before the base, between the base and
/// its annotation, and after the annotation. They carry an advance and no text.
const BASE: char = '\u{fff9}';
const ANNOTATION: char = '\u{fffa}';
const END: char = '\u{fffb}';
/// The space `ruby-align` puts between two characters.
const GAP: char = '\u{200b}';

/// What a box is in a ruby.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Ruby,
    Annotation,
}

/// Take the ruby displays out of a style: they are inline boxes with a role.
pub(super) fn take_role(style: &mut ComputedStyle, tag: &str) {
    let display = keyword(&style.values, sm::StyleProperty::Display);
    style.ruby = match display {
        Some("ruby") => Some(Role::Ruby),
        Some("ruby-text") => Some(Role::Annotation),
        None if tag.eq_ignore_ascii_case("ruby") => Some(Role::Ruby),
        None if tag.eq_ignore_ascii_case("rt") => Some(Role::Annotation),
        Some(_) | None => None,
    };
    if display.is_some() && style.ruby.is_some() {
        style.values.insert(
            sm::StyleProperty::Display,
            sm::StyleValue::Keyword {
                value: "inline".to_owned(),
            },
        );
    }
}

/// CSS Ruby 1 §4.3 `ruby-align`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Spread {
    Start,
    Center,
    Between,
    #[default]
    Around,
}

/// CSS Ruby 1 §4.4 `ruby-overhang`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Overhang {
    None,
    Spaces,
    #[default]
    Auto,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Rules {
    spread: Spread,
    overhang: Overhang,
}

impl Rules {
    pub fn of(style: &ComputedStyle) -> Self {
        let value = |property| keyword(&style.values, property).unwrap_or_default();
        Self {
            spread: match value(sm::StyleProperty::RubyAlign) {
                "start" => Spread::Start,
                "center" => Spread::Center,
                "space-between" => Spread::Between,
                _ => Spread::Around,
            },
            overhang: match value(sm::StyleProperty::RubyOverhang) {
                "none" => Overhang::None,
                "spaces" => Overhang::Spaces,
                _ => Overhang::Auto,
            },
        }
    }
}

/// The distance from the baseline to the bottom of the em box of the first available font.
/// Without typographic metrics the em box is split like the ascent and descent of the font.
pub(super) fn em_box_descent(style: &TextStyle, measurer: &mut dyn TextMeasurer) -> f64 {
    let size = style.font.size.max(0.0);
    let known = measurer.font_metrics(style).em_box_descent;
    known.unwrap_or_else(|| {
        let (ascent, descent) = natural_extent(style, measurer);
        if ascent + descent > 0.0 {
            size * descent / (ascent + descent)
        } else {
            0.0
        }
    })
}

fn natural_extent(style: &TextStyle, measurer: &mut dyn TextMeasurer) -> (f64, f64) {
    measurer
        .first_available_font_metrics(style)
        .unwrap_or_else(|| {
            let probe = measurer.measure(" ", style, None);
            (probe.ascent, (probe.height - probe.ascent).max(0.0))
        })
}

/// How far a text reaches above and below its baseline for its ruby: its line ends at the em
/// box, less than a pixel further out. Chrome takes the whole pixels between the em box and
/// the rounded ascent and descent off the line.
pub(super) fn em_box(style: &TextStyle, measurer: &mut dyn TextMeasurer) -> (f64, f64) {
    let natural = TextStyle {
        line_height: None,
        ..style.clone()
    };
    let (ascent, descent) = natural_extent(&natural, measurer);
    let under = em_box_descent(&natural, measurer);
    let end = |edge: f64, em: f64| edge.round() - (edge.round() - em).trunc();
    let over = natural.font.size.max(0.0) - under;
    (end(ascent, over), end(descent, under))
}

/// The place of an annotation across its line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placed {
    under: bool,
    /// The reach of the base text above and below its baseline.
    base: (f64, f64),
    /// The reach of the annotation above and below its baseline.
    own: (f64, f64),
}

impl Placed {
    /// Put the em box of the annotation against the one of its base.
    pub fn of(
        style: &ComputedStyle,
        own: &TextStyle,
        base: &TextStyle,
        measurer: &mut dyn TextMeasurer,
    ) -> Self {
        let position = keyword(&style.values, sm::StyleProperty::RubyPosition).unwrap_or_default();
        Self {
            under: position.split(' ').any(|side| side == "under"),
            base: em_box(base, measurer),
            own: em_box(own, measurer),
        }
    }

    pub fn align(self) -> inline_align::Align {
        inline_align::Align::Raised(if self.under {
            -(self.base.1 + self.own.0)
        } else {
            self.base.0 + self.own.1
        })
    }

    /// The room the annotation takes from the lines beside its own.
    pub fn marks(self, rise: f64) -> text_rules::Marks {
        text_rules::Marks {
            under: self.under,
            room: if self.under { self.own.1 } else { self.own.0 },
            over: self.base.0 - rise,
            below: self.base.1 + rise,
            solid: true,
        }
    }
}

/// The pairs of a ruby: the nodes of each base and the annotation after them. Text after the
/// last annotation has none.
pub(super) fn pairs<'n>(
    children: &'n [sm::Node],
    style: &ComputedStyle,
    env: LayoutEnvironment,
) -> Vec<(Vec<&'n sm::Node>, Option<&'n sm::Node>)> {
    fn flat<'n>(nodes: &'n [sm::Node], out: &mut Vec<&'n sm::Node>) {
        for node in nodes {
            match node {
                sm::Node::Fragment(fragment) => flat(&fragment.children, out),
                _ => out.push(node),
            }
        }
    }
    let mut nodes = Vec::new();
    flat(children, &mut nodes);
    let mut out = Vec::new();
    let mut base = Vec::new();
    for node in nodes {
        let annotation = matches!(node, sm::Node::Element(element)
            if compute_element_style(element, style, env).ruby == Some(Role::Annotation));
        if annotation {
            out.push((std::mem::take(&mut base), Some(node)));
        } else {
            base.push(node);
        }
    }
    if !base.is_empty() {
        out.push((base, None));
    }
    out
}

fn mark(
    ch: char,
    item: Option<usize>,
    style: &TextStyle,
    rules: text_rules::TextRules,
) -> InlineChar {
    InlineChar {
        edge: Some(0.0),
        rules,
        ..InlineChar::mark(ch, item, style.clone())
    }
}

/// Whether a character is the start of a pair, which stays with its base.
pub(super) fn opens(part: &InlineChar) -> bool {
    part.ch == BASE && part.edge.is_some()
}

/// White space at the start and the end of an annotation shows nothing, and inside it a run
/// of white space is one space.
pub(super) fn trim(chars: &mut Vec<InlineChar>, from: usize) {
    let mut space = true;
    let mut index = from;
    while index < chars.len() {
        let part = &mut chars[index];
        if part.edge.is_some() || part.style.white_space.starts_with("pre") {
            index += 1;
            continue;
        }
        let blank = wrapping_space(part.ch) || matches!(part.ch, '\n' | '\r');
        if blank && space {
            chars.remove(index);
            continue;
        }
        if blank {
            part.ch = ' ';
        }
        space = blank;
        index += 1;
    }
    let last = chars[from..].iter().rposition(|part| part.edge.is_none());
    if let Some(last) = last.map(|last| from + last)
        && space
        && chars[last].ch == ' '
    {
        chars.remove(last);
    }
}

/// Whether a segment is outside the box of its ruby: the annotation covers it, and at the
/// edge of a line there is nothing outside.
pub(super) fn is_outside(
    token: &InlineToken,
    segment: &InlineSegment,
    entry: &InlineLineEntry,
) -> bool {
    let at_edge = |other: Option<&InlineSegment>, change: f64| {
        change != 0.0 && other.is_some_and(|other| other.glyph.pair == segment.glyph.pair)
    };
    match segment.glyph.outside {
        Some(true) => !at_edge(token.segments.first(), entry.start_change),
        Some(false) => !at_edge(token.segments.last(), entry.end_change),
        None => false,
    }
}

/// Mark the pair whose base starts at `start` and whose annotation starts at `middle`.
pub(super) fn enclose(
    chars: &mut Vec<InlineChar>,
    (start, middle): (usize, usize),
    item: Option<usize>,
    style: &TextStyle,
    rules: text_rules::TextRules,
) {
    let end = mark(END, None, style, rules);
    chars.push(end);
    chars.insert(middle, mark(ANNOTATION, None, style, rules));
    chars.insert(start, mark(BASE, item, style, rules));
    // The place in the stream tells the pairs apart.
    let pair = start + 1;
    for (index, part) in chars[start..].iter_mut().enumerate() {
        part.glyph.pair = pair;
        part.glyph.annotation = start + index > middle;
        part.glyph.pair_end = part.ch == END && part.edge.is_some();
        // The pair is one piece of its line.
        if part.style.white_space == "normal" {
            part.style
                .change(|style| style.white_space = "nowrap".to_owned());
        }
    }
}

/// The space `ruby-align` puts before, between and after the characters of one text.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Insets {
    start: f64,
    between: f64,
    end: f64,
}

fn insets(spread: Spread, extra: f64, places: usize, limit: Option<f64>) -> Insets {
    if extra <= 0.0 {
        return Insets::default();
    }
    let half = extra / 2.0;
    let around = |inset: f64| Insets {
        start: inset,
        between: (extra - 2.0 * inset) / places as f64,
        end: inset,
    };
    match spread {
        Spread::Start => Insets {
            end: extra,
            ..Default::default()
        },
        Spread::Center => Insets {
            start: half,
            between: 0.0,
            end: half,
        },
        _ if places == 0 => Insets {
            start: half,
            between: 0.0,
            end: half,
        },
        Spread::Between => around(0.0),
        Spread::Around => {
            let even = extra / (places as f64 + 1.0) / 2.0;
            around(limit.map_or(even, |limit| even.min(limit)))
        }
    }
}

/// The places in a text where it may be spread, each after a character.
fn places(chars: &[InlineChar]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut last: Option<usize> = None;
    for (index, part) in chars.iter().enumerate() {
        if part.edge.is_some() {
            continue;
        }
        if let Some(last) = last
            && glyph_space::may_spread(chars[last].ch, part.ch)
        {
            out.push(last);
        }
        last = Some(index);
    }
    out
}

/// How far an annotation may reach over the text beside its base: half its own size and half
/// the text there, or over spaces only.
fn reach(
    overhang: Overhang,
    beside: &[&InlineChar],
    base_size: f64,
    size: f64,
    before: bool,
    width: &mut dyn FnMut(&[InlineChar]) -> f64,
) -> f64 {
    let Some(first) = beside.first() else {
        return 0.0;
    };
    // `beside` starts next to the ruby.
    let own = |part: &&&InlineChar| {
        part.node_id == first.node_id && part.item == first.item && part.glyph.pair == 0
    };
    if overhang == Overhang::None
        || first.glyph.pair != 0
        || first.style.font.size > base_size
        || matches!(first.ch, '\n' | '\r' | '\u{fffc}')
    {
        return 0.0;
    }
    let mut text: Vec<InlineChar> = beside
        .iter()
        .take(16)
        .take_while(own)
        .filter(|part| overhang == Overhang::Auto || wrapping_space(part.ch))
        .map(|part| (*part).clone())
        .collect();
    if overhang == Overhang::Spaces {
        let spaces = beside
            .iter()
            .take_while(|part| wrapping_space(part.ch))
            .count();
        text.truncate(spaces);
        return if text.is_empty() { 0.0 } else { width(&text) };
    }
    if before {
        text.reverse();
    }
    (width(&text) / 2.0).min(size / 2.0)
}

/// The spaces of one text of a pair, each with the index of the character it follows. The
/// text is between two marks and reaches `over` the text before and after the ruby.
fn side_gaps(
    chars: &[InlineChar],
    (mark, end): (usize, usize),
    places: &[usize],
    insets: Insets,
    over: (f64, f64),
) -> Vec<(usize, InlineChar)> {
    // A space belongs to the box of the text it is beside.
    let gap = |text: usize, at: usize, space: f64, outside: Option<bool>| {
        let mut gap = chars[text].clone();
        gap.edge = Some(space);
        gap.ch = GAP;
        gap.hyphen_after = None;
        gap.glyph.outside = outside;
        (at, gap)
    };
    let start = mark + 1;
    let mut text = (start..end).filter(|at| chars[*at].edge.is_none());
    // Without text the space is that of the mark.
    let first = text.next().unwrap_or(mark);
    let last = text.next_back().unwrap_or(first);
    let before = if first == mark { mark } else { first - 1 };
    let mut gaps = vec![
        gap(first, before, over.0, Some(true)),
        gap(first, before, insets.start - over.0, None),
    ];
    gaps.extend(
        places
            .iter()
            .map(|at| gap(start + at, start + at, insets.between, None)),
    );
    gaps.push(gap(last, last, insets.end - over.1, None));
    gaps.push(gap(last, last, over.1, Some(false)));
    gaps.retain(|(_, gap)| gap.edge != Some(0.0));
    gaps
}

/// Give the marks of every pair their advances, and put the space between the characters.
pub(super) fn place(
    chars: &mut Vec<InlineChar>,
    items: &[InlineItem],
    measurer: &mut dyn TextMeasurer,
) {
    let mut from = 0;
    while let Some(start) = chars[from..].iter().position(opens) {
        let start = from + start;
        from = start + 1;
        let find = |ch: char| {
            chars[start..]
                .iter()
                .position(|part| part.ch == ch && part.edge.is_some())
                .map(|index| start + index)
        };
        let (Some(middle), Some(end)) = (find(ANNOTATION), find(END)) else {
            continue;
        };
        let mut width = |part: &[InlineChar]| {
            if part.is_empty() {
                0.0
            } else {
                measured_token(items, part, measurer, false).width
            }
        };
        let (base, own) = (&chars[start + 1..middle], &chars[middle + 1..end]);
        let (base_width, own_width) = (width(base), width(own));
        let whole = base_width.max(own_width);
        let size = |text: &[InlineChar]| {
            text.iter()
                .find(|part| part.edge.is_none())
                .map_or(0.0, |part| part.style.font.size)
        };
        let (base_size, own_size) = (size(base), size(own));
        let rules = chars[start].rules.ruby;
        let (base_places, own_places) = (places(base), places(own));
        let around = insets(rules.spread, whole - base_width, base_places.len(), None);
        let inside = insets(
            rules.spread,
            whole - own_width,
            own_places.len(),
            Some(own_size),
        );
        let text = |part: &&InlineChar| part.edge.is_none();
        let before: Vec<&InlineChar> = chars[..start].iter().rev().filter(text).collect();
        let after: Vec<&InlineChar> = chars[end + 1..].iter().filter(text).collect();
        let mut over = |beside: &[&InlineChar], inset: f64, before: bool| {
            // A single character that is not spread fills its base.
            if inset <= 0.0 || rules.spread == Spread::Between {
                0.0
            } else {
                reach(
                    rules.overhang,
                    beside,
                    base_size,
                    own_size,
                    before,
                    &mut width,
                )
                .min(inset)
            }
        };
        let (over_start, over_end) = (
            over(&before, around.start, true),
            over(&after, around.end, false),
        );
        let mut gaps = side_gaps(
            chars,
            (start, middle),
            &base_places,
            around,
            (over_start, over_end),
        );
        gaps.extend(side_gaps(
            chars,
            (middle, end),
            &own_places,
            inside,
            (0.0, 0.0),
        ));
        chars[start].edge = Some(-over_start);
        chars[start].glyph.overhang = over_start;
        chars[start].glyph.outside = Some(true);
        chars[middle].edge = Some(-whole);
        chars[end].edge = Some(-over_end);
        chars[end].glyph.overhang = over_end;
        for (at, gap) in gaps.into_iter().rev() {
            chars.insert(at + 1, gap);
        }
    }
}

/// Whether the content of a box keeps off everything outside it.
fn keeps_to_itself(record: &Record, parent: Option<&Record>) -> bool {
    let scrolls =
        |overflow: &Option<String>| overflow.as_deref().is_some_and(|value| value != "visible");
    let display = |record: &Record| record.display.clone().unwrap_or_default();
    record.float.as_deref().is_some_and(|side| side != "none")
        || record.max_lines.is_some()
        || matches!(record.position.as_deref(), Some("absolute" | "fixed"))
        || scrolls(&record.overflow_x)
        || scrolls(&record.overflow_y)
        || !matches!(
            display(record).as_str(),
            "" | "block" | "list-item" | "inline"
        )
        || parent.is_some_and(|parent| {
            ["flex", "grid"]
                .iter()
                .any(|kind| display(parent).ends_with(kind))
        })
}

/// The free space around the lines of blocks, which what stands over a line may use.
struct Room<'a, 'b>(&'a Builder<'b>);

impl Room<'_, '_> {
    fn px(value: LengthPercentageAuto) -> f64 {
        let raw = value.into_raw();
        if raw.tag() == taffy::CompactLength::LENGTH_TAG {
            f64::from(raw.value())
        } else {
            0.0
        }
    }

    fn find(&self, node: NodeId) -> Option<usize> {
        let mut records = self.0.records.iter();
        records.position(|record| record.taffy == node)
    }

    fn style(&self, node: NodeId) -> Result<&Style, LayoutError> {
        let style = self.0.tree.style(node);
        style.map_err(|error| LayoutError(error.to_string()))
    }

    /// The children of a box that are in its flow, up to `end`.
    fn in_flow(&self, parent: NodeId, end: Option<NodeId>) -> Result<Vec<usize>, LayoutError> {
        let children = self.0.tree.children(parent);
        let children = children.map_err(|error| LayoutError(error.to_string()))?;
        Ok(children
            .into_iter()
            .take_while(|node| Some(*node) != end)
            .filter_map(|node| self.find(node))
            .filter(|index| {
                let record = &self.0.records[*index];
                !matches!(record.position.as_deref(), Some("absolute" | "fixed"))
                    && record.float.as_deref().is_none_or(|side| side == "none")
            })
            .collect())
    }

    /// The space above the first line of a block: its padding, the margin to the block before
    /// it, and the free space at the end of that block.
    fn above(&self, mut index: usize) -> Result<f64, LayoutError> {
        let mut room = 0.0;
        loop {
            let record = &self.0.records[index];
            let style = self.style(record.taffy)?;
            room += Self::px(style.padding.top.into()) + Self::px(style.border.top.into());
            let Some((node, parent)) = record
                .parent
                .and_then(|node| Some((node, self.find(node)?)))
            else {
                return Ok(room);
            };
            if keeps_to_itself(record, Some(&self.0.records[parent])) {
                return Ok(room);
            }
            let own = Self::px(style.margin.top);
            if let Some(before) = self.in_flow(node, Some(record.taffy))?.last() {
                let below = self.style(self.0.records[*before].taffy)?.margin.bottom;
                return Ok(room + own.max(Self::px(below)) + self.end(*before)?);
            }
            room += own;
            index = parent;
        }
    }

    /// The space at the end of a block: its padding and the leading under its last line.
    fn end(&self, mut index: usize) -> Result<f64, LayoutError> {
        let mut room = 0.0;
        loop {
            let record = &self.0.records[index];
            let parent = record.parent.and_then(|node| self.find(node));
            if keeps_to_itself(record, parent.map(|parent| &self.0.records[parent])) {
                return Ok(0.0);
            }
            let style = self.style(record.taffy)?;
            room += Self::px(style.padding.bottom.into()) + Self::px(style.border.bottom.into());
            if !record.inline_tokens.is_empty() {
                let marked = |token: &InlineToken| {
                    let mut marks = token.segments.iter().filter_map(|part| part.place.marks);
                    marks.any(|marks| marks.under)
                };
                let leading = record.container_strut.leading;
                return Ok(match leading {
                    Some(leading) if !record.inline_tokens.iter().any(marked) => {
                        room + leading.free_under()
                    }
                    Some(_) | None => room,
                });
            }
            let Some(last) = self.in_flow(record.taffy, None)?.last().copied() else {
                return Ok(room);
            };
            room += Self::px(self.style(self.0.records[last].taffy)?.margin.bottom);
            index = last;
        }
    }
}

/// Tell each block with annotations or emphasis marks how much space is above it.
pub(super) fn prepare_room(builder: &mut Builder<'_>) -> Result<(), LayoutError> {
    for index in 0..builder.records.len() {
        let tokens = &builder.records[index].inline_tokens;
        let marked = tokens
            .iter()
            .flat_map(|token| &token.segments)
            .any(|part| part.place.marks.is_some_and(|marks| !marks.under));
        if !marked {
            continue;
        }
        let room = Room(builder).above(index)?;
        let record = &mut builder.records[index];
        record.container_strut.above = room;
        if let Some(context) = builder.tree.get_node_context_mut(record.taffy) {
            context.container_strut.above = room;
        }
    }
    Ok(())
}
