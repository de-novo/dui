//! Parts under and over a base (MathML Core §3.4.2).

use super::metrics::{Arrangement, Metrics, Place, grid};
use crate::math_font::MathConstants;

/// What the parts are under and over.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Kind {
    #[default]
    Plain,
    /// An operator that is drawn large, such as a sum.
    Large,
    /// An operator that stretches along the line, such as an arrow.
    Along,
}

/// A part under or over the base, and whether it is an accent of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Mark {
    pub(super) metrics: Metrics,
    pub(super) accent: bool,
}

/// How far the baseline of the upper part is above the top of the base, and the room above it.
fn over(base: &Metrics, kind: Kind, mark: &Mark, font: &MathConstants) -> (f64, f64) {
    let descent = mark.metrics.descent;
    match kind {
        Kind::Large => (
            grid(font.upper_limit_baseline_rise_min).max(grid(font.upper_limit_gap_min) + descent),
            0.0,
        ),
        Kind::Along => (
            grid(font.stretch_stack_top_shift_up)
                .max(grid(font.stretch_stack_gap_below_min) + descent),
            0.0,
        ),
        Kind::Plain => {
            let gap = if mark.accent {
                (grid(font.accent_base_height) - base.ascent).max(0.0)
            } else {
                grid(font.overbar_vertical_gap)
            };
            (gap + descent, grid(font.overbar_extra_ascender))
        }
    }
}

/// How far the baseline of the lower part is below the bottom of the base, and the room below
/// it.
fn under(kind: Kind, mark: &Mark, font: &MathConstants) -> (f64, f64) {
    let ascent = mark.metrics.ascent;
    match kind {
        Kind::Large => (
            grid(font.lower_limit_baseline_drop_min).max(grid(font.lower_limit_gap_min) + ascent),
            0.0,
        ),
        Kind::Along => (
            grid(font.stretch_stack_bottom_shift_down)
                .max(grid(font.stretch_stack_gap_above_min) + ascent),
            0.0,
        ),
        Kind::Plain => {
            let gap = if mark.accent {
                0.0
            } else {
                grid(font.underbar_vertical_gap)
            };
            (gap + ascent, grid(font.underbar_extra_descender))
        }
    }
}

/// The places are those of the base, the lower part and the upper part, without a part there
/// is not.
pub(super) fn arrange(
    base: Metrics,
    kind: Kind,
    lower: Option<Mark>,
    upper: Option<Mark>,
    font: &MathConstants,
) -> Arrangement {
    // Offsets are from the middle of the base first.
    let mut parts = vec![(
        base,
        Place {
            x: -base.width / 2.0,
            down: 0.0,
        },
    )];
    let (mut above, mut below) = (0.0_f64, 0.0_f64);
    if let Some(mark) = lower {
        let (shift, room) = under(kind, &mark, font);
        let down = base.descent + shift;
        below = down + mark.metrics.descent + room;
        let x = -mark.metrics.width / 2.0;
        parts.push((mark.metrics, Place { x, down }));
    }
    if let Some(mark) = upper {
        let (shift, room) = over(&base, kind, &mark, font);
        let up = base.ascent + shift;
        above = up + mark.metrics.ascent + room;
        let x = -mark.metrics.width / 2.0;
        parts.push((mark.metrics, Place { x, down: -up }));
    }
    let start = parts
        .iter()
        .map(|(_, place)| place.x)
        .fold(f64::INFINITY, f64::min);
    let end = parts
        .iter()
        .map(|(part, place)| place.x + part.width)
        .fold(f64::NEG_INFINITY, f64::max);
    for (_, place) in &mut parts {
        place.x -= start;
    }
    let mut size = Metrics::around(end - start, &parts);
    size.ascent = size.ascent.max(above);
    size.descent = size.descent.max(below);
    Arrangement {
        size,
        places: parts.into_iter().map(|(_, place)| place).collect(),
        centred: true,
        ..Arrangement::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FONT: MathConstants = MathConstants {
        accent_base_height: 9.0,
        overbar_vertical_gap: 2.0,
        overbar_extra_ascender: 1.0,
        underbar_vertical_gap: 3.0,
        underbar_extra_descender: 1.0,
        upper_limit_baseline_rise_min: 6.0,
        upper_limit_gap_min: 4.0,
        lower_limit_baseline_drop_min: 8.0,
        lower_limit_gap_min: 3.0,
        ..MathConstants::NONE
    };

    fn part(width: f64, ascent: f64, descent: f64) -> Metrics {
        Metrics {
            width,
            ascent,
            descent,
        }
    }

    fn mark(width: f64, accent: bool) -> Option<Mark> {
        Some(Mark {
            metrics: part(width, 7.0, 1.0),
            accent,
        })
    }

    #[test]
    fn marks_keep_a_gap_and_are_centred() {
        let base = part(10.0, 14.0, 2.0);
        let all = arrange(
            base,
            Kind::Plain,
            mark(4.0, false),
            mark(20.0, false),
            &FONT,
        );
        assert_eq!(all.places[0], Place { x: 5.0, down: 0.0 });
        assert_eq!(all.places[1], Place { x: 8.0, down: 12.0 });
        assert_eq!(
            all.places[2],
            Place {
                x: 0.0,
                down: -17.0
            }
        );
        assert_eq!((all.size.ascent, all.size.descent), (25.0, 14.0));
    }

    #[test]
    fn an_accent_rests_on_low_letters_at_the_height_of_the_font() {
        let low = arrange(
            part(10.0, 5.0, 0.0),
            Kind::Plain,
            None,
            mark(4.0, true),
            &FONT,
        );
        assert_eq!(low.places[1].down, -(5.0 + 4.0 + 1.0));
        let tall = arrange(
            part(10.0, 14.0, 0.0),
            Kind::Plain,
            None,
            mark(4.0, true),
            &FONT,
        );
        assert_eq!(tall.places[1].down, -15.0);
    }

    #[test]
    fn the_limits_of_a_large_operator_keep_their_own_distances() {
        let base = part(20.0, 14.0, 2.0);
        let all = arrange(base, Kind::Large, mark(4.0, false), mark(4.0, false), &FONT);
        assert_eq!((all.places[1].x, all.places[2].x), (8.0, 8.0));
        assert_eq!((all.places[1].down, all.places[2].down), (12.0, -20.0));
        assert_eq!((all.size.ascent, all.size.descent), (27.0, 13.0));
    }
}
