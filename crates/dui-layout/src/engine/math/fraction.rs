//! One part over another, with or without a bar between them (MathML Core §3.3.2).

use super::metrics::{Arrangement, Bar, Metrics, Place, grid};
use crate::math_font::MathConstants;

/// How far the numerator is raised and the denominator lowered.
fn shifts(
    [top, bottom]: [&Metrics; 2],
    font: &MathConstants,
    display: bool,
    bar: f64,
) -> (f64, f64) {
    let pick = |compact: f64, normal: f64| grid(if display { normal } else { compact });
    let (up, down) = if bar > 0.0 {
        (
            pick(
                font.fraction_numerator_shift_up,
                font.fraction_numerator_display_style_shift_up,
            ),
            pick(
                font.fraction_denominator_shift_down,
                font.fraction_denominator_display_style_shift_down,
            ),
        )
    } else {
        (
            pick(
                font.stack_top_shift_up,
                font.stack_top_display_style_shift_up,
            ),
            pick(
                font.stack_bottom_shift_down,
                font.stack_bottom_display_style_shift_down,
            ),
        )
    };
    if bar > 0.0 {
        let axis = grid(font.axis_height);
        let above = pick(
            font.fraction_numerator_gap_min,
            font.fraction_num_display_style_gap_min,
        );
        let below = pick(
            font.fraction_denominator_gap_min,
            font.fraction_denom_display_style_gap_min,
        );
        return (
            up.max(axis + bar / 2.0 + above + top.descent),
            down.max(bar / 2.0 + below + bottom.ascent - axis),
        );
    }
    let gap = (down - bottom.ascent) + (up - top.descent);
    let least = pick(font.stack_gap_min, font.stack_display_style_gap_min);
    let more = (least - gap).max(0.0) / 2.0;
    (up + more, down + more)
}

/// `thickness` is that of the bar in px; `display` whether the math style is `normal`.
pub(super) fn arrange(
    [top, bottom]: [Metrics; 2],
    font: &MathConstants,
    display: bool,
    thickness: f64,
) -> Arrangement {
    let thickness = grid(thickness.max(0.0));
    let (up, down) = shifts([&top, &bottom], font, display, thickness);
    let width = top.width.max(bottom.width);
    let parts = [(top, -up), (bottom, down)].map(|(part, down)| {
        let x = (width - part.width) / 2.0;
        (part, Place { x, down })
    });
    let mut size = Metrics::around(width, &parts);
    let axis = grid(font.axis_height);
    let bar = (thickness > 0.0).then_some(Bar {
        thickness,
        span: None,
        up: axis,
    });
    if bar.is_some() {
        size.ascent = size.ascent.max(axis + thickness / 2.0);
        size.descent = size.descent.max(thickness / 2.0 - axis);
    }
    Arrangement {
        size,
        places: parts.map(|(_, place)| place).to_vec(),
        bar,
        centred: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(width: f64, ascent: f64, descent: f64) -> Metrics {
        Metrics {
            width,
            ascent,
            descent,
        }
    }

    const FONT: MathConstants = MathConstants {
        axis_height: 5.0,
        fraction_numerator_shift_up: 8.0,
        fraction_denominator_shift_down: 7.0,
        fraction_numerator_gap_min: 1.0,
        fraction_denominator_gap_min: 1.0,
        stack_top_shift_up: 6.0,
        stack_bottom_shift_down: 6.0,
        stack_gap_min: 4.0,
        ..MathConstants::NONE
    };

    #[test]
    fn a_bar_keeps_its_gaps_to_both_parts() {
        let both = [part(10.0, 7.0, 0.0), part(20.0, 14.0, 3.0)];
        let fraction = arrange(both, &FONT, false, 2.0);
        // 5 + 1 + 1 is less than the 8 of the font; 1 + 1 + 14 - 5 more than its 7.
        assert_eq!(fraction.places[0], Place { x: 5.0, down: -8.0 });
        assert_eq!(fraction.places[1], Place { x: 0.0, down: 11.0 });
        assert_eq!((fraction.size.ascent, fraction.size.descent), (15.0, 14.0));
        assert_eq!(fraction.bar.map(|bar| bar.up), Some(5.0));
    }

    #[test]
    fn a_stack_without_a_bar_shares_the_missing_gap() {
        let stack = arrange(
            [part(4.0, 9.0, 3.0), part(4.0, 9.0, 0.0)],
            &FONT,
            false,
            0.0,
        );
        // The gap would be 6 - 9 + 6 - 3 = 0, so each side moves by half of 4.
        assert_eq!((stack.places[0].down, stack.places[1].down), (-8.0, 8.0));
        assert_eq!(stack.bar, None);
    }
}
