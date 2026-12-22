//! Bidirectional text (UAX #9 through `unicode-bidi`, CSS Writing Modes 4 §2): the embedding
//! level of every inline character, and the visual order of the pieces of each line. Glyph
//! shaping inside one piece stays with the font system, which receives each piece in
//! logical order with a single direction.

use super::{ComputedStyle, InlineChar, InlineItem, InlineLine, InlineToken, keyword};
use dui_core::source_model as sm;
use unicode_bidi::{BidiInfo, Level};

/// The resolved embedding level of a character and the level of its paragraph.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Levels {
    pub own: u8,
    pub paragraph: u8,
    /// An override sets this character against its own direction.
    pub overridden: bool,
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

/// The reason kept when a character is overridden against its own direction. The font
/// system shapes each piece by its characters, so an override that reverses letters needs
/// glyph order the painter cannot ask for.
pub(super) const OVERRIDE: &str =
    "bidiMode: text overridden against its own direction is shaped in its natural order";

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
        if part.edge.is_some() {
            offsets.push(None);
            continue;
        }
        offsets.push(Some(text.len()));
        text.push(part.ch);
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
        overridden: false,
    };
    for (part, offset) in chars.iter_mut().zip(&offsets) {
        if let Some(offset) = offset {
            part.bidi = at(*offset);
            let odd = part.bidi.own % 2 == 1;
            part.bidi.overridden = part.edge.is_none()
                && part.item.and_then(&atomic_root).is_none()
                && ((odd && strong_ltr(part.ch)) || (!odd && strong_rtl(part.ch)));
        }
    }
    // An inline box edge takes the level of the text it opens or closes.
    for index in 0..chars.len() {
        if offsets[index].is_some() {
            continue;
        }
        let closing = chars[index].ch == super::INLINE_EDGE_CLOSE;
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
                overridden: false,
                ..chars[neighbour].bidi
            };
        }
    }
}

fn strong_rtl(ch: char) -> bool {
    use unicode_bidi::BidiClass::{AL, R};
    matches!(unicode_bidi::bidi_class(ch), R | AL)
}

fn strong_ltr(ch: char) -> bool {
    unicode_bidi::bidi_class(ch) == unicode_bidi::BidiClass::L
}

/// Whether a segment is a box rather than text: an inline box edge, a margin or an atomic box.
fn is_box(segment: &super::InlineSegment) -> bool {
    segment.text.is_empty() && segment.width != 0.0
}

fn reorders(segment: &super::InlineSegment) -> bool {
    segment.bidi.own != segment.bidi.paragraph || segment.bidi.own % 2 == 1
}

/// The reason kept when right-to-left text shares lines with inline box edges or atomic
/// boxes: their lines keep the logical order.
pub(super) const BOXES: &str = "bidiMode: lines that mix reordered text with inline box edges or atomic boxes keep their logical order";

/// The reasons the bidi result of these tokens is not drawn as resolved.
pub(super) fn unresolved(tokens: &[InlineToken]) -> Vec<&'static str> {
    let segments = || tokens.iter().flat_map(|token| &token.segments);
    let mut reasons = Vec::new();
    if segments().any(|segment| segment.bidi.overridden) {
        reasons.push(OVERRIDE);
    }
    if segments().any(reorders) && segments().any(is_box) {
        reasons.push(BOXES);
    }
    reasons
}

/// The x position of every segment of every entry of `line`, in visual order (UAX #9 L1 and
/// L2), or `None` when the visual order is the logical one. A line with box pieces keeps
/// the logical order (see [`BOXES`]).
pub(super) fn visual_positions(line: &InlineLine, tokens: &[InlineToken]) -> Option<Vec<Vec<f64>>> {
    let segments = || {
        line.entries
            .iter()
            .filter_map(|entry| entry.token)
            .flat_map(|token| &tokens[token].segments)
    };
    if !segments().any(reorders) || segments().any(is_box) {
        return None;
    }
    struct Piece {
        entry: usize,
        /// `None` is the part of the entry that no segment covers.
        segment: Option<usize>,
        width: f64,
        level: u8,
    }
    let mut pieces = Vec::new();
    let paragraph = line
        .entries
        .iter()
        .filter_map(|entry| entry.token)
        .flat_map(|token| tokens[token].segments.first())
        .map(|segment| segment.bidi.paragraph)
        .next()
        .unwrap_or(0);
    for (entry_index, entry) in line.entries.iter().enumerate() {
        let Some(token_index) = entry.token else {
            pieces.push(Piece {
                entry: entry_index,
                segment: None,
                width: entry.width,
                level: paragraph,
            });
            continue;
        };
        let token = &tokens[token_index];
        let mut covered = 0.0;
        let mut level = paragraph;
        for (segment_index, segment) in token.segments.iter().enumerate() {
            let width = token.segment_width(segment, entry);
            covered += width;
            level = segment.bidi.own;
            pieces.push(Piece {
                entry: entry_index,
                segment: Some(segment_index),
                width,
                level,
            });
        }
        let rest = entry.width - covered;
        if rest.abs() > 1e-9 {
            pieces.push(Piece {
                entry: entry_index,
                segment: None,
                width: rest,
                level,
            });
        }
    }
    // L1: white space at the end of the line, and before a tab, takes the paragraph level.
    let space = |piece: &Piece| {
        line.entries[piece.entry]
            .token
            .is_some_and(|token| tokens[token].space)
    };
    let tab = |piece: &Piece| {
        line.entries[piece.entry]
            .token
            .is_some_and(|token| tokens[token].tab.is_some())
    };
    let mut trailing = true;
    for piece in pieces.iter_mut().rev() {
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
        .min();
    let Some(lowest_odd) = lowest_odd else {
        return None;
    };
    // L2: from the highest level down to the lowest odd one, reverse every run at that
    // level or higher.
    let mut order: Vec<usize> = (0..pieces.len()).collect();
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
    let mut positions: Vec<Vec<f64>> = line
        .entries
        .iter()
        .map(|entry| {
            let count = entry.token.map_or(0, |token| tokens[token].segments.len());
            vec![0.0; count]
        })
        .collect();
    let mut x = line.x;
    for index in order {
        let piece = &pieces[index];
        if let Some(segment) = piece.segment {
            positions[piece.entry][segment] = x;
        }
        x += piece.width;
    }
    Some(positions)
}
