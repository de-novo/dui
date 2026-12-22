//! Bidirectional text (UAX #9 through `unicode-bidi`, CSS Writing Modes 4 §2): the embedding
//! level of every inline character, and the visual order of the pieces of each line. Glyph
//! shaping inside one piece stays with the font system, which receives each piece in
//! logical order with a single direction. A piece that an override sets against its own
//! direction holds only such characters, so the painter can reverse it as a whole.

use super::{
    inline::{
        items::{InlineChar, InlineItem, InlineToken},
        line_box::InlineLine,
    },
    style_values::keyword,
};
use crate::style::ComputedStyle;
use dui_core::source_model as sm;
use unicode_bidi::{BidiClass, BidiInfo, Level};

/// The resolved embedding level of a character and the level of its paragraph.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Levels {
    pub own: u8,
    pub paragraph: u8,
    pub piece: Piece,
}

/// Which characters of one level may be drawn together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Piece {
    /// The font system finds the direction from the characters.
    #[default]
    Natural,
    /// An override runs left-to-right characters to the left.
    Reversed,
    /// An override runs a right-to-left letter to the right: each letter, counted from the
    /// start of the content, is placed on its own.
    Letter(u32),
    /// The same for a script whose letters join, which the font system cannot shape apart.
    Joined,
}

/// How the block's own style sets up the bidi paragraphs of its inline content.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Paragraph {
    rtl: bool,
    /// `unicode-bidi: plaintext`: each paragraph takes its direction from its text (UAX #9
    /// P2 and P3).
    plaintext: bool,
    /// The block's `unicode-bidi` opens an embedding around all of its content.
    controls: Controls,
}

impl Paragraph {
    pub fn of(style: &ComputedStyle) -> Self {
        let rtl = rtl(style);
        let mode = keyword(&style.values, sm::StyleProperty::BidiMode).unwrap_or("normal");
        Self {
            rtl,
            plaintext: mode == "plaintext",
            // CSS Writing Modes 4 §2.4.2: on a block container only the override matters;
            // the embedding and isolation it would open coincide with the paragraph.
            controls: match mode {
                "bidi-override" | "isolate-override" => Controls::of(mode, rtl),
                _ => Controls::default(),
            },
        }
    }
}

impl Paragraph {
    /// Generated content in the direction of `style`, isolated from the text around it.
    pub fn isolated(style: &ComputedStyle) -> Self {
        Self {
            rtl: rtl(style),
            ..Self::default()
        }
    }
}

fn rtl(style: &ComputedStyle) -> bool {
    keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl")
}

const LRE: &str = "\u{202a}";
const RLE: &str = "\u{202b}";
const PDF: &str = "\u{202c}";
const LRO: &str = "\u{202d}";
const RLO: &str = "\u{202e}";
const LRI: &str = "\u{2066}";
const RLI: &str = "\u{2067}";
const FSI: &str = "\u{2068}";
const PDI: &str = "\u{2069}";

/// The control characters an inline box's `unicode-bidi` and `direction` stand for at its
/// start and end (CSS Writing Modes 4 §2.4.2).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Controls {
    open: &'static str,
    close: &'static str,
}

impl Controls {
    pub fn of_style(style: &ComputedStyle) -> Self {
        let mode = keyword(&style.values, sm::StyleProperty::BidiMode).unwrap_or("normal");
        Self::of(mode, rtl(style))
    }

    fn of(mode: &str, rtl: bool) -> Self {
        let (open, close) = match (mode, rtl) {
            ("embed", false) => (LRE, PDF),
            ("embed", true) => (RLE, PDF),
            ("isolate", false) => (LRI, PDI),
            ("isolate", true) => (RLI, PDI),
            ("bidi-override", false) => (LRO, PDF),
            ("bidi-override", true) => (RLO, PDF),
            ("isolate-override", false) => ("\u{2066}\u{202d}", "\u{202c}\u{2069}"),
            ("isolate-override", true) => ("\u{2067}\u{202e}", "\u{202c}\u{2069}"),
            ("plaintext", _) => (FSI, PDI),
            _ => ("", ""),
        };
        Self { open, close }
    }

    fn is_empty(self) -> bool {
        self.open.is_empty()
    }
}

/// The reason kept when joining right-to-left letters are overridden to run left to right.
/// The font system shapes each piece by its characters, so the joined forms need a glyph
/// order the painter cannot ask for.
pub(super) const OVERRIDE: &str =
    "bidiMode: joining letters overridden to run left to right are shaped in their natural order";

/// Resolve the level of every character of one inline formatting context. Characters inside
/// an atomic inline box form their own paragraph there; outside it the box is one neutral
/// object (U+FFFC).
pub(super) fn resolve(
    chars: &mut [InlineChar],
    items: &[InlineItem],
    paragraph: Paragraph,
    atomic_root: impl Fn(usize) -> Option<usize>,
) {
    let any_rtl_text = chars.iter().any(|part| strong_rtl(part.ch));
    let any_controls =
        !paragraph.controls.is_empty() || items.iter().any(|item| !item.bidi.is_empty());
    if !paragraph.rtl && !any_rtl_text && !any_controls {
        return;
    }
    let mut text = String::new();
    let mut offsets: Vec<Option<usize>> = Vec::with_capacity(chars.len());
    let mut open: Vec<usize> = Vec::new();
    let mut last_atomic = None;
    text.push_str(paragraph.controls.open);
    for part in chars.iter() {
        let atomic = part.item.and_then(&atomic_root);
        // The inline boxes around the character, outermost first; an atomic box's own
        // controls apply inside it, not to the line around it.
        let mut chain = Vec::new();
        let mut cursor = atomic.map_or(part.item, |root| items[root].parent);
        while let Some(index) = cursor {
            chain.push(index);
            cursor = items[index].parent;
        }
        chain.reverse();
        let common = open
            .iter()
            .zip(&chain)
            .take_while(|(open, chain)| open == chain)
            .count();
        while open.len() > common {
            if let Some(index) = open.pop() {
                text.push_str(items[index].bidi.close);
            }
        }
        for &index in &chain[common..] {
            text.push_str(items[index].bidi.open);
            open.push(index);
        }
        if let Some(root) = atomic {
            if last_atomic != Some(root) {
                offsets.push(Some(text.len()));
                text.push('\u{fffc}');
            } else {
                offsets.push(offsets.last().copied().flatten());
            }
            last_atomic = Some(root);
            continue;
        }
        last_atomic = None;
        // The place of an out-of-flow box is a neutral object, like an atomic box.
        if part.ch == super::static_position::PLACEHOLDER {
            offsets.push(Some(text.len()));
            text.push('\u{fffc}');
            continue;
        }
        if part.edge.is_some() {
            offsets.push(None);
            continue;
        }
        // CSS Writing Modes 4 §2.4.2: a bidi paragraph ends at a forced break. The controls of
        // every open box are closed before it and opened again after it.
        let separator = unicode_bidi::bidi_class(part.ch) == unicode_bidi::BidiClass::B;
        if separator {
            for &index in open.iter().rev() {
                text.push_str(items[index].bidi.close);
            }
            text.push_str(paragraph.controls.close);
        }
        offsets.push(Some(text.len()));
        text.push(part.ch);
        if separator {
            text.push_str(paragraph.controls.open);
            for &index in &open {
                text.push_str(items[index].bidi.open);
            }
        }
    }
    while let Some(index) = open.pop() {
        text.push_str(items[index].bidi.close);
    }
    text.push_str(paragraph.controls.close);

    let level = if paragraph.plaintext {
        None
    } else if paragraph.rtl {
        Some(Level::rtl())
    } else {
        Some(Level::ltr())
    };
    let info = BidiInfo::new(&text, level);
    let at = |offset: usize| Levels {
        own: info.levels.get(offset).map_or(0, |level| level.number()),
        paragraph: info
            .paragraphs
            .iter()
            .find(|paragraph| paragraph.range.contains(&offset))
            .map_or(0, |paragraph| paragraph.level.number()),
        piece: Piece::Natural,
    };
    let mut letters = 0;
    let mut previous = Piece::Natural;
    for (part, offset) in chars.iter_mut().zip(&offsets) {
        if let Some(offset) = offset {
            part.bidi = at(*offset);
            if part.edge.is_none() && part.item.and_then(&atomic_root).is_none() {
                part.bidi.piece = match unicode_bidi::bidi_class(part.ch) {
                    BidiClass::L | BidiClass::EN | BidiClass::AN if part.bidi.own % 2 == 1 => {
                        Piece::Reversed
                    }
                    BidiClass::R if part.bidi.own % 2 == 0 => {
                        letters += 1;
                        Piece::Letter(letters)
                    }
                    BidiClass::AL if part.bidi.own % 2 == 0 => Piece::Joined,
                    // A combining mark is drawn with its letter.
                    BidiClass::NSM => previous,
                    _ => Piece::Natural,
                };
            }
            previous = part.bidi.piece;
        }
    }
    // An inline box edge takes the level of the text it opens or closes.
    for index in 0..chars.len() {
        if offsets[index].is_some() {
            continue;
        }
        let closing = chars[index].ch == super::inline::items::INLINE_EDGE_CLOSE;
        let neighbour = if closing {
            (0..index).rev().find(|at| offsets[*at].is_some())
        } else {
            (index + 1..chars.len()).find(|at| offsets[*at].is_some())
        }
        .or_else(|| {
            if closing {
                (index + 1..chars.len()).find(|at| offsets[*at].is_some())
            } else {
                (0..index).rev().find(|at| offsets[*at].is_some())
            }
        });
        if let Some(neighbour) = neighbour {
            chars[index].bidi = Levels {
                piece: Piece::Natural,
                ..chars[neighbour].bidi
            };
        }
    }
}

fn strong_rtl(ch: char) -> bool {
    matches!(unicode_bidi::bidi_class(ch), BidiClass::R | BidiClass::AL)
}

/// A left or right edge of an inline box: its margin, or its border and padding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Side {
    /// The box in document order: a nested box comes after the box around it.
    pub item: usize,
    pub left: bool,
    /// The edge is where the contents of the box start.
    pub opens: bool,
}

fn reorders(segment: &super::inline::items::InlineSegment) -> bool {
    segment.bidi.own != segment.bidi.paragraph || segment.bidi.own % 2 == 1
}

/// The reasons the bidi result of these tokens is not drawn as resolved.
pub(super) fn unresolved(tokens: &[InlineToken]) -> Vec<&'static str> {
    let segments = || tokens.iter().flat_map(|token| &token.segments);
    let mut reasons = Vec::new();
    if segments().any(|segment| segment.bidi.piece == Piece::Joined) {
        reasons.push(OVERRIDE);
    }
    reasons
}

/// An inline box with edges on a line. Reordering moves the contents of the box and may take
/// them apart; its left edge is then at the left end of the leftmost part and its right edge
/// at the right end of the rightmost one, whatever the order of the text (CSS 2.1 §8.6).
struct EdgedBox {
    item: usize,
    /// The pieces between the edges in logical order. A box that starts or ends on another
    /// line reaches the end of this one.
    contents: std::ops::Range<usize>,
}

/// The boxes with edges among the pieces of a line, the inner ones first, and which pieces
/// are edges placed with them. The edges of a box without contents are pieces like others.
fn edged_boxes(sides: &[Option<Side>]) -> (Vec<EdgedBox>, Vec<bool>) {
    let mut found: Vec<usize> = sides.iter().flatten().map(|side| side.item).collect();
    found.sort_unstable();
    found.dedup();
    let mut held: Vec<bool> = sides.iter().map(Option::is_some).collect();
    let mut boxes = Vec::new();
    for item in found.into_iter().rev() {
        let own = |at: &usize, opens: bool| {
            sides[*at].is_some_and(|side| side.item == item && side.opens == opens)
        };
        let start = (0..sides.len()).rfind(|at| own(at, true));
        let end = (0..sides.len()).find(|at| own(at, false));
        let contents = start.map_or(0, |at| at + 1)..end.unwrap_or(sides.len());
        if contents.clone().any(|at| !held[at]) {
            boxes.push(EdgedBox { item, contents });
            continue;
        }
        for (held, side) in held.iter_mut().zip(sides) {
            *held &= side.is_none_or(|side| side.item != item);
        }
    }
    (boxes, held)
}

impl EdgedBox {
    /// Put the edges of the box beside its contents in the visual `order`.
    fn place(&self, sides: &[Option<Side>], order: &mut Vec<usize>) {
        let inside = |index: &usize| self.contents.contains(index);
        let (Some(first), Some(last)) = (
            order.iter().position(inside),
            order.iter().rposition(inside),
        ) else {
            return;
        };
        // From the left: a margin is outside the border, and first where the box opens.
        let edges = |left: bool| {
            let own = |at: &usize| {
                sides[*at].is_some_and(|side| side.item == self.item && side.left == left)
            };
            let mut edges: Vec<usize> = (0..sides.len()).filter(own).collect();
            if edges
                .iter()
                .any(|at| sides[*at].is_some_and(|side| side.opens != left))
            {
                edges.reverse();
            }
            edges
        };
        order.splice(last + 1..last + 1, edges(false));
        order.splice(first..first, edges(true));
    }
}

/// The level of the paragraph `line` is part of, when it has any text.
pub(super) fn paragraph_level(line: &InlineLine, tokens: &[InlineToken]) -> Option<u8> {
    line.entries
        .iter()
        .filter_map(|entry| entry.token.or(entry.end))
        .flat_map(|token| &tokens[token].segments)
        .find(|segment| !segment.list_marker)
        .map(|segment| segment.bidi.paragraph)
}

/// The x position of every segment of every entry of `line`, in visual order (UAX #9 L1 and
/// L2), or `None` when the visual order is the logical one.
pub(super) fn visual_positions(line: &InlineLine, tokens: &[InlineToken]) -> Option<Vec<Vec<f64>>> {
    let on_line = || line.entries.iter().filter_map(|entry| entry.token);
    let mut segments = on_line().flat_map(|token| &tokens[token].segments);
    if !segments.any(reorders) {
        return None;
    }
    struct Part {
        entry: usize,
        /// `None` is the part of the entry that no segment covers.
        segment: Option<usize>,
        width: f64,
        level: u8,
        side: Option<Side>,
    }
    let mut pieces = Vec::new();
    let paragraph = paragraph_level(line, tokens).unwrap_or(0);
    for (entry_index, entry) in line.entries.iter().enumerate() {
        let Some(token_index) = entry.token else {
            pieces.push(Part {
                entry: entry_index,
                segment: None,
                width: entry.width,
                level: paragraph,
                side: None,
            });
            continue;
        };
        let token = &tokens[token_index];
        if token.atomic.is_some() {
            pieces.push(Part {
                entry: entry_index,
                segment: None,
                width: entry.width,
                level: token
                    .segments
                    .first()
                    .map_or(paragraph, |first| first.bidi.own),
                side: None,
            });
            continue;
        }
        let mut covered = 0.0;
        let mut level = paragraph;
        for (segment_index, segment) in token.segments.iter().enumerate() {
            let width = token.segment_width(segment, entry);
            covered += width;
            level = segment.bidi.own;
            pieces.push(Part {
                entry: entry_index,
                segment: Some(segment_index),
                width,
                level,
                side: segment.place.side,
            });
        }
        let rest = entry.width - covered;
        if rest.abs() > 1e-9 {
            pieces.push(Part {
                entry: entry_index,
                segment: None,
                width: rest,
                level,
                side: None,
            });
        }
    }
    // L1: white space at the end of the line, and before a tab, takes the paragraph level.
    let space = |piece: &Part| {
        line.entries[piece.entry]
            .token
            .is_some_and(|token| tokens[token].space)
    };
    let tab = |piece: &Part| {
        line.entries[piece.entry]
            .token
            .is_some_and(|token| tokens[token].tab.is_some())
    };
    let mut trailing = true;
    for piece in pieces.iter_mut().rev().filter(|piece| piece.side.is_none()) {
        let separator = tab(piece);
        if separator {
            piece.level = paragraph;
            trailing = true;
        } else if trailing && space(piece) {
            piece.level = paragraph;
        } else {
            trailing = false;
        }
    }
    let highest = pieces.iter().map(|piece| piece.level).max()?;
    let lowest_odd = pieces
        .iter()
        .map(|piece| piece.level)
        .filter(|level| level % 2 == 1)
        .min()?;
    // L2: from the highest level down to the lowest odd one, reverse every run at that
    // level or higher.
    let sides: Vec<Option<Side>> = pieces.iter().map(|piece| piece.side).collect();
    let (boxes, held) = edged_boxes(&sides);
    let mut order: Vec<usize> = (0..pieces.len()).filter(|index| !held[*index]).collect();
    for level in (lowest_odd..=highest).rev() {
        let mut start = 0;
        while start < order.len() {
            if pieces[order[start]].level < level {
                start += 1;
                continue;
            }
            let mut end = start;
            while end < order.len() && pieces[order[end]].level >= level {
                end += 1;
            }
            order[start..end].reverse();
            start = end;
        }
    }
    for edged in &boxes {
        edged.place(&sides, &mut order);
    }
    let mut positions: Vec<Vec<f64>> = line
        .entries
        .iter()
        .map(|entry| {
            let count = entry.token.map_or(0, |token| tokens[token].segments.len());
            vec![0.0; count]
        })
        .collect();
    // Hanging spaces are not in the line's width. They end a right-to-left line, on its left.
    let mut x = line.x - if paragraph % 2 == 1 { line.hang } else { 0.0 };
    for index in order {
        let piece = &pieces[index];
        let entry = &line.entries[piece.entry];
        if let Some(segment) = piece.segment {
            positions[piece.entry][segment] = x;
        } else if let Some(token) = entry.token.map(|token| &tokens[token])
            && token.atomic.is_some()
        {
            let mut at = x;
            for (segment, position) in token.segments.iter().zip(&mut positions[piece.entry]) {
                *position = at;
                at += token.segment_width(segment, entry);
            }
        }
        x += piece.width;
    }
    Some(positions)
}
