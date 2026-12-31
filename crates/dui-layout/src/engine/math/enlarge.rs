//! Operators drawn in a larger form than that of their text (MathML Core §3.2.4.3).

use super::{
    super::text_style::text_style,
    attribute::Length,
    edges::Styled,
    metrics::{Metrics, grid},
    operator::{Core, Form, Properties},
    prepare::Setter,
};
use crate::{
    math_sign::{PlacedGlyph, SignAxis},
    measure::TextStyle,
};

/// The size an operator is asked to stretch to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Target {
    /// Above and below the baseline.
    Block { ascent: f64, descent: f64 },
    /// Along the line.
    Inline(f64),
}

/// What the box around an operator knows about it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Ask {
    pub(super) target: Option<Target>,
    /// The form its place gives it.
    pub(super) form: Option<Form>,
}

/// Glyphs drawn for a part in place of text, from the start and the top of its content.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sign {
    /// The character the glyphs are a form of.
    pub(super) text: String,
    pub(super) style: TextStyle,
    pub(super) glyphs: Vec<PlacedGlyph>,
    pub(super) start: f64,
    pub(super) top: f64,
    pub(super) width: f64,
    pub(super) ascent: f64,
    pub(super) descent: f64,
}

/// An operator at its size.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Enlarged {
    pub(super) size: Metrics,
    /// How far a large operator leans over the script below it.
    pub(super) italic: f64,
    /// Nothing when the operator is drawn as text.
    pub(super) sign: Option<Sign>,
}

/// The least and the most height an operator asks for.
#[derive(Clone, Copy, Debug)]
struct Bounds {
    least: f64,
    most: f64,
}

/// What a stretched operator has to cover above and below the baseline. Without a size to
/// stretch to Chrome puts its middle on the baseline and not on the math axis.
fn covered(target: Option<Target>, symmetric: bool, axis: f64, bounds: Bounds) -> (f64, f64) {
    let Some(Target::Block { ascent, descent }) = target else {
        return (0.0, 0.0);
    };
    let (up, down) = if symmetric {
        let half = (ascent - axis).max(descent + axis);
        (half + axis, half - axis)
    } else {
        (ascent, descent)
    };
    let least = bounds.least.max(0.0);
    let most = bounds.most.max(least);
    let whole = up + down;
    let sized = |size: f64| {
        let up = ((up - axis) * size / whole + axis).max(0.0);
        (up, size - up)
    };
    if whole <= 0.0 {
        let up = least / 2.0 + axis;
        (up, least - up)
    } else if whole < least {
        sized(least)
    } else if most < whole {
        sized(most)
    } else {
        (up, down)
    }
}

/// `size` moved down until its middle is that of the covered part.
fn centred(mut size: Metrics, (up, down): (f64, f64)) -> Metrics {
    let lower = ((size.ascent - size.descent) - (up - down)) / 2.0;
    size.ascent -= lower;
    size.descent += lower;
    size
}

impl Setter<'_> {
    /// The operator `core` with this one character as text, or nothing when it is drawn as
    /// any text is. `text` has the size it has as text.
    pub(super) fn enlarged(
        &mut self,
        core: &Core,
        (shown, text): (char, Metrics),
        own: Styled<'_>,
        target: Option<Target>,
    ) -> Option<Enlarged> {
        let properties = core.properties();
        if properties.stretchy && core.along_line() {
            let length = match target {
                Some(Target::Inline(length)) => length,
                Some(Target::Block { .. }) | None => 0.0,
            };
            return self.along(shown, own, length);
        }
        if properties.stretchy {
            return self.stretched(core, (shown, text), own, target);
        }
        if properties.large && own.display() {
            return self.large(properties, (shown, text), own);
        }
        None
    }

    /// An operator that stretches along the line. Its box keeps the width of the sign itself,
    /// and the longer form is drawn over its middle.
    fn along(&mut self, shown: char, own: Styled<'_>, length: f64) -> Option<Enlarged> {
        let style = text_style(own.style, own.env);
        let sign = self
            .sign(shown, &style, SignAxis::Inline, own)
            .filter(|sign| sign.grows)?;
        let shaped = sign.shaped(SignAxis::Inline, length);
        let size = Metrics {
            width: grid(sign.base.advance),
            ascent: grid(shaped.ascent),
            descent: grid(shaped.descent),
        };
        Some(drawn(shown, style, shaped, size))
    }

    fn stretched(
        &mut self,
        core: &Core,
        (shown, text): (char, Metrics),
        own: Styled<'_>,
        target: Option<Target>,
    ) -> Option<Enlarged> {
        let style = text_style(own.style, own.env);
        let properties = core.properties();
        let axis = grid(self.font(own).axis_height);
        let sign = self.sign(shown, &style, SignAxis::Block, own)?;
        let own_height = sign.base.ascent + sign.base.descent;
        let bound = |asked: &Option<Length>, otherwise: f64| {
            let asked = asked.as_ref().and_then(|length| length.px(own_height));
            asked.unwrap_or(otherwise)
        };
        let bounds = Bounds {
            least: bound(&core.least, 0.0),
            most: bound(&core.most, f64::INFINITY),
        };
        let covered = covered(target, properties.symmetric, axis, bounds);
        if !sign.grows {
            return Some(as_text(centred(text, covered)));
        }
        let shaped = sign.shaped(SignAxis::Block, covered.0 + covered.1);
        let size = Metrics {
            width: grid(sign.widest()),
            ascent: grid(shaped.ascent),
            descent: grid(shaped.descent),
        };
        let italic = shaped.italic;
        let mut out = drawn(shown, style, shaped, size);
        out.size = centred(size, covered);
        out.italic = if properties.large { grid(italic) } else { 0.0 };
        Some(out)
    }

    /// An operator such as a sum in the larger form of a formula on lines of its own.
    fn large(
        &mut self,
        properties: Properties,
        (shown, text): (char, Metrics),
        own: Styled<'_>,
    ) -> Option<Enlarged> {
        let style = text_style(own.style, own.env);
        let sign = self.sign(shown, &style, SignAxis::Block, own)?;
        let font = self.font(own);
        let axis = grid(font.axis_height);
        let placed = |size: Metrics| match properties.symmetric {
            true => centred(size, (axis, -axis)),
            false => size,
        };
        if !sign.grows {
            return Some(as_text(placed(text)));
        }
        let shaped = sign.shaped(SignAxis::Block, font.display_operator_min_height);
        let size = Metrics {
            width: grid(sign.widest()),
            ascent: grid(shaped.ascent),
            descent: grid(shaped.descent),
        };
        let italic = grid(shaped.italic);
        let mut out = drawn(shown, style, shaped, size);
        out.size = placed(size);
        out.italic = italic;
        Some(out)
    }

    /// The forms of a character in the first font, which has to have it.
    fn sign(
        &mut self,
        shown: char,
        style: &TextStyle,
        axis: SignAxis,
        own: Styled<'_>,
    ) -> Option<crate::math_sign::Sign> {
        self.measurer.math_sign(shown, style, axis, own.rtl())
    }
}

/// An operator at the size of its text, moved to where its larger form would be.
fn as_text(size: Metrics) -> Enlarged {
    Enlarged {
        size,
        italic: 0.0,
        sign: None,
    }
}

/// The glyphs of `shaped` in the middle of a box of this size.
fn drawn(
    shown: char,
    style: TextStyle,
    shaped: crate::math_sign::ShapedSign,
    size: Metrics,
) -> Enlarged {
    Enlarged {
        size,
        italic: 0.0,
        sign: Some(Sign {
            text: shown.to_string(),
            style,
            start: (size.width - shaped.width) / 2.0,
            top: 0.0,
            width: shaped.width,
            ascent: size.ascent,
            descent: size.descent,
            glyphs: shaped.glyphs,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANY: Bounds = Bounds {
        least: 0.0,
        most: f64::INFINITY,
    };

    fn beside(ascent: f64, descent: f64) -> Option<Target> {
        Some(Target::Block { ascent, descent })
    }

    #[test]
    fn a_symmetric_operator_covers_as_much_on_both_sides_of_the_axis() {
        assert_eq!(covered(beside(30.0, 2.0), true, 5.0, ANY), (30.0, 20.0));
        assert_eq!(covered(beside(10.0, 9.0), true, 5.0, ANY), (19.0, 9.0));
        assert_eq!(covered(beside(30.0, 2.0), false, 5.0, ANY), (30.0, 2.0));
    }

    #[test]
    fn the_asked_least_and_most_keep_the_middle() {
        let least = Bounds { least: 60.0, ..ANY };
        assert_eq!(covered(beside(20.0, 10.0), true, 5.0, least), (35.0, 25.0));
        assert_eq!(covered(beside(0.0, 0.0), false, 5.0, least), (35.0, 25.0));
        let most = Bounds { most: 10.0, ..ANY };
        assert_eq!(covered(beside(20.0, 10.0), true, 5.0, most), (10.0, 0.0));
    }

    #[test]
    fn without_a_size_the_middle_is_on_the_baseline() {
        let size = Metrics {
            width: 4.0,
            ascent: 14.0,
            descent: 0.0,
        };
        let moved = centred(size, covered(None, true, 5.0, ANY));
        assert_eq!((moved.ascent, moved.descent), (7.0, 7.0));
    }
}
