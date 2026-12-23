//! The root sign, its line over the content and its index (MathML Core §3.3.3).

use super::{
    super::text_style::text_style,
    edges::Styled,
    enlarge::Sign,
    metrics::{Arrangement, Bar, Metrics, Place, grid},
    part::Part,
    prepare::Setter,
    schema::in_row,
};
use crate::{
    math_font::MathConstants,
    math_sign::{self, SignAxis},
};
use dui_core::source_model as sm;

const SQUARE_ROOT: char = '\u{221a}';

/// The distances between the content of a root and what is drawn around it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Distances {
    gap: f64,
    rule: f64,
    above: f64,
}

impl Distances {
    fn of(font: &MathConstants, display: bool) -> Self {
        let gap = if display {
            font.radical_display_style_vertical_gap
        } else {
            font.radical_vertical_gap
        };
        Self {
            gap: grid(gap),
            rule: grid(font.radical_rule_thickness),
            above: grid(font.radical_extra_ascender),
        }
    }
}

/// The root sign: its own size and the room it takes in the width of the root.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Surd {
    size: Metrics,
    room: f64,
}

/// A root with the places of its parts.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rooted {
    size: Metrics,
    /// Where the content, the index and the sign go.
    base: Place,
    index: Place,
    surd: Place,
    /// The middle of the line above the baseline.
    line: f64,
}

fn arrange(
    base: Metrics,
    surd: Surd,
    index: Option<Metrics>,
    font: &MathConstants,
    distances: Distances,
) -> Rooted {
    let Distances { gap, rule, above } = distances;
    let sign = surd.size.ascent + surd.size.descent;
    let mut size = Metrics {
        width: surd.room + base.width,
        ascent: base.ascent + gap + rule + above,
        descent: 0.0,
    };
    size.descent = base.descent.max(sign + above - size.ascent);
    // Chrome 161 hangs the sign and the middle of the line one line lower than the
    // specification does.
    let top = size.ascent - above - rule;
    let (mut start, mut place) = (0.0, Place::default());
    if let Some(index) = index {
        let before = grid(font.radical_kern_before_degree.max(0.0));
        let after = -grid(-font.radical_kern_after_degree).min(index.width);
        start = before + index.width + after;
        // Chrome 161 counts the height from the sign without the room above it, raises the
        // bottom of the index by a part of it, and makes room for the index on both sides.
        let raise = grid(grid(font.radical_degree_bottom_raise) * sign);
        let height = index.ascent + index.descent;
        let bottom = size.descent;
        size.ascent = size.ascent.max(raise + height - bottom);
        size.descent = bottom.max(bottom - raise + height);
        size.width += start;
        place = Place {
            x: before,
            down: size.descent - raise - index.descent,
        };
    }
    Rooted {
        size,
        base: Place {
            x: start + surd.size.width,
            down: 0.0,
        },
        index: place,
        surd: Place {
            x: start,
            down: surd.size.ascent - top,
        },
        line: top,
    }
}

impl Setter<'_> {
    /// The parts of a root: a row under the sign, or a base and its `index`.
    pub(super) fn root(
        &mut self,
        element: &sm::Element,
        own: Styled<'_>,
        parts: &[Part],
        (index, spaced): (bool, bool),
    ) -> (Arrangement, Option<Sign>) {
        let font = self.font(own);
        let distances = Distances::of(&font, own.display());
        let row = if index {
            in_row(&parts[..1], false)
        } else {
            in_row(parts, spaced)
        };
        let base = row.size;
        let target = distances.rule + distances.gap + base.ascent + base.descent;
        let style = text_style(own.style, own.env);
        let sign = self
            .measurer
            .math_sign(SQUARE_ROOT, &style, SignAxis::Block, own.rtl());
        if sign.is_none() {
            let reason = "display: the font has no root sign";
            self.notes.reason(&element.id, reason);
        }
        let sign = sign.map(|sign| (sign.widest(), sign.shaped(SignAxis::Block, target)));
        let surd = sign
            .as_ref()
            .map_or_else(Surd::default, |(room, shaped)| Surd {
                size: Metrics {
                    width: grid(shaped.width),
                    ascent: grid(shaped.ascent),
                    descent: grid(shaped.descent),
                },
                room: grid(*room),
            });
        let rooted = arrange(
            base,
            surd,
            index.then(|| parts[1].metrics),
            &font,
            distances,
        );
        let mut places = row.places;
        for place in &mut places {
            place.x += rooted.base.x;
        }
        if index {
            places.push(rooted.index);
        }
        let arrangement = Arrangement {
            size: rooted.size,
            places,
            bar: Some(Bar {
                thickness: font.radical_rule_thickness,
                up: rooted.line,
                span: Some((rooted.base.x, base.width)),
            }),
            ..Arrangement::default()
        };
        let sign = sign.map(|(_, shaped)| drawn(shaped, style, surd, &rooted));
        (arrangement, sign)
    }
}

fn drawn(
    shaped: math_sign::ShapedSign,
    style: crate::measure::TextStyle,
    surd: Surd,
    rooted: &Rooted,
) -> Sign {
    Sign {
        text: SQUARE_ROOT.to_string(),
        style,
        glyphs: shaped.glyphs,
        start: rooted.surd.x,
        top: rooted.size.ascent + rooted.surd.down - surd.size.ascent,
        width: surd.size.width,
        ascent: surd.size.ascent,
        descent: surd.size.descent,
    }
}
