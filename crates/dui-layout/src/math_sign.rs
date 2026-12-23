//! The larger forms a font has for a sign of a formula, and how one is made for a size: the
//! sign itself, one of its variants or an assembly of its parts (MathML Core §5.3).

use serde::{Deserialize, Serialize};

/// The direction a sign grows in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SignAxis {
    /// Up and down, as a bracket.
    Block,
    /// Along the line, as an arrow.
    Inline,
}

/// A glyph with its size in px. The edges of its ink are from its origin on the baseline.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SignGlyph {
    pub id: u32,
    pub advance: f64,
    pub left: f64,
    pub right: f64,
    pub ascent: f64,
    pub descent: f64,
    /// How far the top leans over, from the font's `MathItalicsCorrectionInfo`.
    pub italic: f64,
}

/// A larger form in one glyph and the size the font tells for it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SignVariant {
    pub glyph: SignGlyph,
    pub reach: f64,
}

/// A piece of an assembly.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SignPart {
    pub glyph: SignGlyph,
    /// How much of its ends may lie under the pieces beside it.
    pub start: f64,
    pub end: f64,
    pub reach: f64,
    /// The piece may be repeated or left out.
    pub extender: bool,
}

/// What a font has for one sign along one axis, in px at one font size.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sign {
    pub base: SignGlyph,
    /// Whether the font says anything about larger forms at all.
    pub grows: bool,
    pub variants: Vec<SignVariant>,
    /// The pieces, from the bottom or from the left.
    pub parts: Vec<SignPart>,
    /// The least that two pieces overlap.
    pub overlap: f64,
    /// [`SignGlyph::italic`] of the assembly.
    pub italic: f64,
}

/// A glyph drawn at a place of its own, from the start of its text on the baseline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacedGlyph {
    /// The number of the glyph in the font that draws the text.
    pub id: u32,
    pub x: f64,
    pub y: f64,
}

/// A sign made for a size.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ShapedSign {
    pub(crate) width: f64,
    pub(crate) ascent: f64,
    pub(crate) descent: f64,
    pub(crate) italic: f64,
    pub(crate) glyphs: Vec<PlacedGlyph>,
}

/// How often the extenders are repeated and how much the pieces overlap.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Joint {
    repeats: u32,
    overlap: f64,
    reach: f64,
}

/// No assembly is longer than this many times its extenders.
const MOST_REPEATS: f64 = 4096.0;

impl Sign {
    /// The room the sign takes across its axis whatever its size: that of its widest form
    /// (the preferred inline size of §5.3.2).
    pub(crate) fn widest(&self) -> f64 {
        let variants = self.variants.iter().map(|variant| variant.glyph.advance);
        let parts = self.parts.iter().map(|part| part.glyph.advance);
        let parts = parts.filter(|_| self.joins());
        variants.chain(parts).fold(self.base.advance, f64::max)
    }

    /// The smallest form that reaches `target`, or the largest there is.
    pub(crate) fn shaped(&self, axis: SignAxis, target: f64) -> ShapedSign {
        let own = match axis {
            SignAxis::Block => self.base.ascent + self.base.descent,
            SignAxis::Inline => self.base.advance,
        };
        if own >= target {
            return single(&self.base);
        }
        let reaching = |variant: &&SignVariant| variant.reach >= target;
        if let Some(variant) = self.variants.iter().find(reaching) {
            return single(&variant.glyph);
        }
        if self.joins() {
            return self.assembled(axis, self.joint(target));
        }
        let last = self.variants.last();
        single(last.map_or(&self.base, |variant| &variant.glyph))
    }

    /// Whether the pieces can be put together to any size: there is one to repeat, and every
    /// joint leaves room for the least overlap.
    fn joins(&self) -> bool {
        let grown: f64 = self
            .parts
            .iter()
            .filter(|part| part.extender)
            .map(|part| part.reach - self.overlap)
            .sum();
        grown > 0.0 && self.connectors().all(|length| length >= self.overlap)
    }

    /// The lengths of the ends that lie beside another piece.
    fn connectors(&self) -> impl Iterator<Item = f64> {
        let last = self.parts.len().saturating_sub(1);
        self.parts.iter().enumerate().flat_map(move |(at, part)| {
            let start = (at > 0 || part.extender).then_some(part.start);
            let end = (at < last || part.extender).then_some(part.end);
            start.into_iter().chain(end)
        })
    }

    /// The fewest repeats that reach `target`, with the overlap that then comes closest to it.
    fn joint(&self, target: f64) -> Joint {
        let sum = |extender: bool| {
            let parts = self.parts.iter().filter(|part| part.extender == extender);
            parts.fold((0.0, 0.0), |(count, reach), part| {
                (count + 1.0, reach + part.reach)
            })
        };
        let ((fixed, fixed_reach), (repeated, repeated_reach)) = (sum(false), sum(true));
        let missing = target - fixed_reach + self.overlap * (fixed - 1.0);
        let each = repeated_reach - self.overlap * repeated;
        let repeats = (missing / each).ceil().clamp(0.0, MOST_REPEATS);
        let joints = fixed + repeats * repeated - 1.0;
        let loose = fixed_reach + repeats * repeated_reach;
        let overlap = if joints > 0.0 {
            let even = (loose - target) / joints;
            self.connectors().fold(even, f64::min)
        } else {
            0.0
        };
        Joint {
            repeats: repeats as u32,
            overlap,
            reach: loose - overlap * joints.max(0.0),
        }
    }

    fn assembled(&self, axis: SignAxis, joint: Joint) -> ShapedSign {
        let mut glyphs = Vec::new();
        let mut at = 0.0;
        for part in &self.parts {
            let times = if part.extender { joint.repeats } else { 1 };
            for _ in 0..times {
                let (x, y) = match axis {
                    // A piece stands on the lower edge of its ink.
                    SignAxis::Block => (0.0, -at - part.glyph.descent),
                    SignAxis::Inline => (at, 0.0),
                };
                glyphs.push(PlacedGlyph {
                    id: part.glyph.id,
                    x,
                    y,
                });
                at += part.reach - joint.overlap;
            }
        }
        let edge = |edge: fn(&SignGlyph) -> f64| {
            let edges = self.parts.iter().map(|part| edge(&part.glyph));
            edges.reduce(f64::max).unwrap_or(0.0)
        };
        let (width, ascent, descent) = match axis {
            // As Chrome 161 has it, the width is that of the ink.
            SignAxis::Block => (
                edge(|glyph| glyph.right) + edge(|glyph| -glyph.left),
                joint.reach,
                0.0,
            ),
            SignAxis::Inline => (
                joint.reach,
                edge(|glyph| glyph.ascent),
                edge(|glyph| glyph.descent),
            ),
        };
        ShapedSign {
            width,
            ascent,
            descent,
            italic: self.italic,
            glyphs,
        }
    }
}

fn single(glyph: &SignGlyph) -> ShapedSign {
    ShapedSign {
        width: glyph.advance,
        ascent: glyph.ascent,
        descent: glyph.descent,
        italic: glyph.italic,
        glyphs: vec![PlacedGlyph {
            id: glyph.id,
            ..PlacedGlyph::default()
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyph(id: u32, width: f64, height: f64) -> SignGlyph {
        SignGlyph {
            id,
            advance: width,
            right: width - 1.0,
            left: 1.0,
            ascent: height,
            ..SignGlyph::default()
        }
    }

    fn part(id: u32, reach: f64, ends: (f64, f64), extender: bool) -> SignPart {
        SignPart {
            glyph: glyph(id, 6.0, reach),
            start: ends.0,
            end: ends.1,
            reach,
            extender,
        }
    }

    /// A bracket 10 high with a form 20 high and three pieces.
    fn bracket() -> Sign {
        Sign {
            base: glyph(1, 4.0, 10.0),
            grows: true,
            variants: vec![SignVariant {
                glyph: glyph(2, 8.0, 20.0),
                reach: 20.0,
            }],
            parts: vec![
                part(3, 12.0, (0.0, 5.0), false),
                part(4, 10.0, (8.0, 8.0), true),
                part(5, 12.0, (5.0, 0.0), false),
            ],
            overlap: 2.0,
            italic: 0.0,
        }
    }

    fn shown(sign: &ShapedSign) -> Vec<(u32, f64)> {
        sign.glyphs
            .iter()
            .map(|glyph| (glyph.id, glyph.y))
            .collect()
    }

    #[test]
    fn the_smallest_form_that_reaches_is_taken() {
        let sign = bracket();
        for (target, id) in [(0.0, 1), (10.0, 1), (10.5, 2), (20.0, 2)] {
            assert_eq!(sign.shaped(SignAxis::Block, target).glyphs[0].id, id);
        }
        assert_eq!(sign.widest(), 8.0);
    }

    #[test]
    fn an_assembly_repeats_and_overlaps_to_the_asked_size() {
        // 24 without the extender, which adds 8 each time: two make 24 - 2 * 3 + 20.
        let sign = bracket().shaped(SignAxis::Block, 35.0);
        assert_eq!(sign.ascent, 35.0);
        assert_eq!((sign.width, sign.descent), (4.0, 0.0));
        assert_eq!(shown(&sign), [(3, 0.0), (4, -9.0), (4, -16.0), (5, -23.0)]);
    }

    #[test]
    fn pieces_overlap_no_more_than_their_ends() {
        // One extender is needed at least, and its neighbours take 5 at most.
        let sign = bracket().shaped(SignAxis::Block, 22.5);
        assert_eq!(sign.ascent, 24.0);
    }

    #[test]
    fn pieces_without_room_for_the_overlap_are_not_joined() {
        let mut sign = bracket();
        sign.parts[2].start = 0.0;
        assert_eq!(sign.shaped(SignAxis::Block, 50.0).glyphs[0].id, 2);
        sign.variants.clear();
        assert_eq!(sign.shaped(SignAxis::Block, 50.0).glyphs[0].id, 1);
        assert_eq!(sign.widest(), 4.0);
    }

    #[test]
    fn along_the_line_the_pieces_follow_each_other() {
        let sign = bracket().shaped(SignAxis::Inline, 35.0);
        assert_eq!((sign.width, sign.ascent), (35.0, 12.0));
        assert_eq!(sign.glyphs[1].x, 9.0);
        assert_eq!(sign.glyphs[1].y, 0.0);
    }
}
