//! Scripts before and after a base (MathML Core §3.4.1 and §3.4.3).

use super::metrics::{Arrangement, Metrics, Place, grid};
use crate::math_font::MathConstants;

/// The scripts of one column. A pair written as such has both.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Pair {
    pub(super) sub: Option<Metrics>,
    pub(super) sup: Option<Metrics>,
}

impl Pair {
    fn width(&self) -> f64 {
        let width = |part: Option<Metrics>| part.map_or(0.0, |part| part.width);
        width(self.sub).max(width(self.sup))
    }

    /// How far the lower script is lowered and the upper one raised.
    fn shifts(&self, base: &Metrics, font: &MathConstants, cramped: bool) -> (f64, f64) {
        let mut down = self.sub.map_or(0.0, |sub| {
            grid(font.subscript_shift_down)
                .max(sub.ascent - grid(font.subscript_top_max))
                .max(grid(font.subscript_baseline_drop_min) + base.descent)
        });
        let mut up = self.sup.map_or(0.0, |sup| {
            let shift = if cramped {
                font.superscript_shift_up_cramped
            } else {
                font.superscript_shift_up
            };
            grid(shift)
                .max(grid(font.superscript_bottom_min) + sup.descent)
                .max(base.ascent - grid(font.superscript_baseline_drop_max))
        });
        if let (Some(sub), Some(sup)) = (self.sub, self.sup) {
            let least = grid(font.sub_superscript_gap_min);
            let bottom = up - sup.descent;
            let gap = (down - sub.ascent) + bottom;
            if gap < least {
                let raise = (grid(font.superscript_bottom_max_with_subscript) - bottom)
                    .clamp(0.0, least - gap);
                up += raise;
                down += least - gap - raise;
            }
        }
        (down, up)
    }
}

/// The places are those of the base, then of the scripts after it and of those before it,
/// each pair with the lower script first and only the scripts it has. A large operator leans by
/// `italic` over the lower script after it.
pub(super) fn arrange(
    (base, italic): (Metrics, f64),
    after: &[Pair],
    before: &[Pair],
    font: &MathConstants,
    cramped: bool,
) -> Arrangement {
    let space = grid(font.space_after_script);
    let (mut down, mut up) = (0.0_f64, 0.0_f64);
    for pair in after.iter().chain(before) {
        let shifts = pair.shifts(&base, font, cramped);
        down = down.max(shifts.0);
        up = up.max(shifts.1);
    }
    let start: f64 = before.iter().map(|pair| pair.width() + space).sum();
    let mut parts = vec![(
        base,
        Place {
            x: start,
            down: 0.0,
        },
    )];
    let mut x = start + base.width;
    for pair in after {
        for (part, x, down) in [(pair.sub, x - italic, down), (pair.sup, x, -up)] {
            if let Some(part) = part {
                parts.push((part, Place { x, down }));
            }
        }
        x += pair.width() + space;
    }
    let mut x = 0.0;
    for pair in before {
        x += space + pair.width();
        for (part, down) in [(pair.sub, down), (pair.sup, -up)] {
            if let Some(part) = part {
                let place = Place {
                    x: x - part.width,
                    down,
                };
                parts.push((part, place));
            }
        }
    }
    let width = widest_columns(base.width, after, before, space);
    Arrangement {
        size: Metrics::around(width, &parts),
        places: parts.into_iter().map(|(_, place)| place).collect(),
        ..Arrangement::default()
    }
}

/// The width of a base with several columns of scripts. Chrome gives every column at least the
/// width of the widest one it has seen, first after the base and then before it.
fn widest_columns(base: f64, after: &[Pair], before: &[Pair], space: f64) -> f64 {
    let mut widest = 0.0_f64;
    after.iter().chain(before).fold(base, |width, pair| {
        widest = widest.max(pair.width());
        width + widest + space
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FONT: MathConstants = MathConstants {
        subscript_shift_down: 4.0,
        subscript_top_max: 8.0,
        superscript_shift_up: 10.0,
        superscript_shift_up_cramped: 6.0,
        superscript_bottom_min: 2.0,
        superscript_baseline_drop_max: 5.0,
        superscript_bottom_max_with_subscript: 9.0,
        sub_superscript_gap_min: 3.0,
        space_after_script: 1.0,
        ..MathConstants::NONE
    };

    fn part(width: f64, ascent: f64, descent: f64) -> Metrics {
        Metrics {
            width,
            ascent,
            descent,
        }
    }

    const BASE: Metrics = Metrics {
        width: 20.0,
        ascent: 14.0,
        descent: 2.0,
    };

    #[test]
    fn scripts_that_come_too_close_move_apart() {
        let pair = [Pair {
            sub: Some(part(5.0, 12.0, 0.0)),
            sup: Some(part(5.0, 7.0, 4.0)),
        }];
        // Lowered by 4 and raised by 10, the scripts overlap by 2. The upper one may rise
        // until its bottom is 9 above the baseline, the lower one takes the rest.
        let both = arrange((BASE, 0.0), &pair, &[], &FONT, false);
        assert_eq!((both.places[1].down, both.places[2].down), (6.0, -13.0));
    }

    #[test]
    fn a_cramped_script_is_raised_less() {
        let pair = [Pair {
            sub: None,
            sup: Some(part(5.0, 7.0, 0.0)),
        }];
        let flat = part(20.0, 7.0, 0.0);
        assert_eq!(
            arrange((flat, 0.0), &pair, &[], &FONT, false).places[1].down,
            -10.0
        );
        assert_eq!(
            arrange((flat, 0.0), &pair, &[], &FONT, true).places[1].down,
            -6.0
        );
    }

    #[test]
    fn columns_before_the_base_end_at_it() {
        let pair = |sub: f64, sup: f64| Pair {
            sub: Some(part(sub, 7.0, 0.0)),
            sup: Some(part(sup, 7.0, 0.0)),
        };
        let all = arrange(
            (BASE, 0.0),
            &[pair(8.0, 17.0), pair(0.0, 8.0)],
            &[pair(8.0, 0.0), pair(8.0, 17.0)],
            &FONT,
            false,
        );
        let starts: Vec<f64> = all.places.iter().map(|place| place.x).collect();
        assert_eq!(starts, [27.0, 47.0, 47.0, 65.0, 65.0, 1.0, 9.0, 19.0, 10.0]);
        assert_eq!(all.size.width, 92.0);
    }
}
