//! HTML Range state, allowed value step and numerical stepping.
//! https://html.spec.whatwg.org/multipage/input.html#range-state-(type=range)
//! https://html.spec.whatwg.org/multipage/input.html#the-step-attribute
//! https://html.spec.whatwg.org/multipage/input.html#dom-input-stepup

#[path = "range_input/decimal.rs"]
mod decimal;

use super::protocol::protocol;
use decimal::Decimal;

protocol! {
    SANITIZE = 0, DEFAULT = 1, STEP_UP = 2, STEP_DOWN = 3,
    ALIGNED = 4, MINIMUM = 5, MAXIMUM = 6,
}

// Missing, invalid and over-capacity tokens have no numeric value. Infinity
// is not a valid HTML number, so it can identify the step keyword alone.
pub fn parse(bytes: Option<&[u8]>, step: bool) -> f64 {
    let Some(text) = bytes.and_then(|b| std::str::from_utf8(b).ok()) else {
        return f64::NAN;
    };
    if step && text.eq_ignore_ascii_case("any") {
        return f64::INFINITY;
    }
    // HTML excludes a leading plus sign and requires a digit after a dot.
    if text.starts_with('+')
        || text
            .split_once('.')
            .is_some_and(|(_, tail)| !tail.as_bytes().first().is_some_and(u8::is_ascii_digit))
    {
        return f64::NAN;
    }
    text.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .unwrap_or(f64::NAN)
}

struct Range {
    min: Decimal,
    max: Decimal,
    base: Decimal,
    step: Decimal,
    /// Whether there is no smallest and no largest value.
    open: [bool; 2],
}

impl Range {
    fn offset(&self, value: &Decimal) -> Decimal {
        (value.clone() - self.base.clone()).remainder(&self.step)
    }

    // Starting from a clamped value, at most two neighboring grid points
    // need checking. A value attribute can put both outside the interval.
    fn nearest(&self, value: &Decimal) -> Option<Decimal> {
        let offset = self.offset(value);
        if offset.is_zero() {
            return Some(value.clone());
        }
        let lower = value.clone() - offset.clone();
        let upper = lower.clone() + self.step.clone();
        let low = !self.open[0] && lower < self.min;
        if (self.open[1] || upper <= self.max) && (low || offset.times(2) >= self.step) {
            Some(upper)
        } else {
            (!low).then_some(lower)
        }
    }

    fn advance(&self, value: Decimal, up: bool, count: i32, number: bool) -> Option<Decimal> {
        let offset = self.offset(&value);
        let delta = if offset.is_zero() {
            let distance = self.step.clone().times(count.unsigned_abs());
            if up == (count >= 0) {
                distance
            } else {
                -distance
            }
        } else if number {
            // A number can start between grid points. Reaching the first point in
            // the signed direction consumes one step, even with a negative count.
            if count == 0 {
                return Some(value);
            }
            if up == (count > 0) {
                self.step.clone().times(count.unsigned_abs()) - offset
            } else {
                -offset - self.step.clone().times(count.unsigned_abs() - 1)
            }
        } else if up {
            self.step.clone() - offset
        } else {
            -offset
        };
        let target = value + delta;
        if !self.open[0] && target < self.min {
            self.nearest(&self.min)
        } else if !self.open[1] && target > self.max {
            self.nearest(&self.max)
        } else {
            Some(target)
        }
    }
}

/// A finite result is the number for the live control. Stepping can also
/// return NaN to leave the control untouched or infinity for InvalidStateError.
/// A missing limit is that of a slider. A number field gives an infinite one for none.
pub fn select(operation: u32, attributes: [f64; 4], value: f64, count: i32) -> f64 {
    select_input(operation, attributes, value, count, false)
}

pub fn select_input(
    operation: u32,
    [minimum, maximum, step, default]: [f64; 4],
    value: f64,
    count: i32,
    number: bool,
) -> f64 {
    let min = if minimum.is_nan() { 0. } else { minimum };
    let max = if maximum.is_nan() { 100. } else { maximum };
    let any = step == f64::INFINITY;
    match operation {
        MINIMUM => return min,
        MAXIMUM => return max.max(min),
        STEP_UP | STEP_DOWN if any => return f64::INFINITY,
        STEP_UP | STEP_DOWN if max < min => return f64::NAN,
        ALIGNED if any || max < min => return 1.,
        SANITIZE | DEFAULT if max < min => return min,
        SANITIZE | DEFAULT | STEP_UP | STEP_DOWN | ALIGNED => {}
        _ => return f64::NAN,
    }

    let base = if !minimum.is_finite() && default.is_finite() {
        default
    } else if min.is_finite() {
        min
    } else {
        0.
    };
    let open = [min, max].map(f64::is_infinite);
    let [min, max] = [min, max].map(|limit| if limit.is_infinite() { base } else { limit });
    let step = if step.is_finite() && step > 0. {
        step
    } else {
        1.
    };
    let input = if operation == DEFAULT { default } else { value };
    let numeric = if input.is_finite() { input } else { 0. };
    let ([min, max, base, step, mut current], scale) =
        Decimal::scale([min, max, base, step, numeric]);
    let range = Range {
        min,
        max,
        base,
        step,
        open,
    };

    if matches!(operation, ALIGNED | STEP_UP | STEP_DOWN) {
        // Serializing a grid point as a double can lose decimal places.
        // Recover that point only when it round-trips to the exact observed
        // number. A fixed epsilon would also accept distinct off-grid values.
        let aligned = range
            .nearest(&current)
            .filter(|point| point.number(scale) == numeric);
        if operation == ALIGNED {
            return f64::from(aligned.is_some());
        }
        return range
            .advance(
                aligned.unwrap_or(current),
                operation == STEP_UP,
                count,
                number,
            )
            .map_or(f64::NAN, |target| target.number(scale));
    }
    if !input.is_finite() {
        current = (range.min.clone() + range.max.clone()).half();
    }
    current = current.clamp(range.min.clone(), range.max.clone());
    if !any && let Some(nearest) = range.nearest(&current) {
        current = nearest;
    }
    current.number(scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MISSING: f64 = f64::NAN;

    #[test]
    fn host_operations_distinguish_the_content_attribute_from_the_live_value() {
        let codes: std::collections::BTreeMap<_, _> = CODES.iter().copied().collect();
        assert_eq!(codes.len(), CODES.len());
        let attrs = [MISSING, 10., 2., 3.];
        let run = |name: &str| select(codes[name], attrs, 7., 1);
        assert_eq!(run("MINIMUM"), 0.);
        assert_eq!(run("MAXIMUM"), 10.);
        assert_eq!(run("DEFAULT"), 3.);
        assert_eq!(run("SANITIZE"), 7.);
        assert_eq!(run("ALIGNED"), 1.);
        assert_eq!(run("STEP_UP"), 9.);
        assert_eq!(run("STEP_DOWN"), 5.);
    }

    #[test]
    fn only_complete_finite_html_numbers_and_the_step_keyword_are_accepted() {
        for (text, expected) in [
            (".5", 0.5),
            ("-1.25E+2", -125.),
            ("001", 1.),
            ("-.25e-3", -0.00025),
            ("1e-999999", 0.),
            ("-0", 0.),
        ] {
            assert_eq!(parse(Some(text.as_bytes()), false), expected);
        }
        for invalid in [
            "", ".", "1.", "-.e1", "1.e2", "1e", "2e+", "3\0", " 4", "5\n", "+3", "0x10", "1_2",
            "3em", "NaN", "Infinity", "-inf", "1e999999", "any",
        ] {
            assert!(parse(Some(invalid.as_bytes()), false).is_nan(), "{invalid}");
        }
        assert!(parse(None, true).is_nan());
        assert!(parse(Some(b"any "), true).is_nan());
        assert_eq!(parse(Some(b"aNy"), true), f64::INFINITY);
    }

    #[test]
    fn defaults_and_bounds_use_the_same_grid_as_assignments() {
        for (attrs, value, expected) in [
            ([MISSING; 4], MISSING, 50.),
            ([0., 5., MISSING, MISSING], MISSING, 3.),
            ([0., 10., 2., 3.], 3., 4.),
            ([0., 10., 0., 3.], 3.5, 4.),
            ([-3., 4., -3., MISSING], -1.5, -1.),
            ([-1., 1., 0.1, MISSING], -0.15, -0.1),
            ([0., 1., 0.1, MISSING], 0.15, 0.2),
            ([0., 1., 0.1, MISSING], 0.15_f64.next_down(), 0.1),
            ([0., 1., 0.1, MISSING], 0.15_f64.next_up(), 0.2),
            ([0.1, 0.4, 0.1, MISSING], MISSING, 0.3),
            ([0.1, 0.4, f64::INFINITY, MISSING], MISSING, 0.25),
            ([0., 5., 2., 1.], 10., 4.),
            ([MISSING, 5., 2., 1.], 0., 1.),
            ([MISSING, 5., 2., 1.], 4., 5.),
            ([MISSING, 1., 5., 3.], 0.7, 0.7),
            ([10., 2., 1., 3.], 20., 10.),
        ] {
            assert_eq!(
                select(SANITIZE, attrs, value, 0),
                expected,
                "{attrs:?} {value}"
            );
        }
    }

    #[test]
    fn fractional_grid_agrees_with_independent_integer_rounding_on_both_sides_of_zero() {
        // Use cents for the grid and half cents for the assigned value.
        // Include ties and a final partial interval at the high bound.
        for min in [-301, -105, -10, -1, 0, 3, 41] {
            for step in [1, 2, 3, 5, 9, 17, 34, 91, 98] {
                let cents = |n: i32| f64::from(n) / 100.;
                let attrs = [cents(min), cents(min + 103), cents(step), MISSING];
                for offset in -4_i32..=214 {
                    let value = f64::from(min * 2 + offset) / 200.;
                    let nearest = (offset + step).div_euclid(step * 2).clamp(0, 103 / step);
                    let expected = cents(min + nearest * step);
                    let actual = select(SANITIZE, attrs, value, 0);
                    assert_eq!(actual, expected, "{attrs:?} {value}");
                    assert_eq!(select(ALIGNED, attrs, actual, 0), 1.);
                }
            }
        }
    }

    #[test]
    fn a_rounded_grid_point_remains_valid_and_can_take_more_than_one_step() {
        let attrs = [0., 1., 0.10000000000000002, MISSING];
        let selected = select(SANITIZE, attrs, 0.3, 0);
        assert_eq!(selected, 0.30000000000000004);
        assert_eq!(select(ALIGNED, attrs, selected, 0), 1.);
        assert_eq!(select(ALIGNED, attrs, selected.next_down(), 0), 0.);
        assert_eq!(select(STEP_UP, attrs, selected, 2), 0.5000000000000001);
    }

    #[test]
    fn stepping_is_bounded_even_at_extreme_scales_and_counts() {
        let grid = [-1., 1., 0.1, MISSING];
        assert_eq!(select(STEP_UP, grid, 0.1, 2), 0.3);
        assert_eq!(select(STEP_DOWN, grid, 0.1, 2), -0.1);
        assert_eq!(select(STEP_UP, grid, 0.11, 9), 0.2);
        assert_eq!(select(STEP_DOWN, grid, -0.11, 9), -0.2);
        assert_eq!(select(STEP_UP, grid, 0.1, i32::MAX), 1.);
        assert_eq!(select(STEP_DOWN, grid, 0.1, i32::MIN), 1.);
        let inverted = [9., 1., 2., MISSING];
        assert!(select(STEP_UP, inverted, 9., 1).is_nan());
        let impossible = [MISSING, 1., 5., 3.];
        assert!(select(STEP_DOWN, impossible, 0.7, 1).is_nan());
        let any = [0., 1., f64::INFINITY, MISSING];
        assert_eq!(select(STEP_DOWN, any, 0.7, 1), f64::INFINITY);

        let tiny = f64::from_bits(1);
        let wide = [-f64::MAX, f64::MAX, tiny, MISSING];
        assert_eq!(select(DEFAULT, wide, MISSING, 0), 0.);
        assert_eq!(select(STEP_UP, wide, 0., 1), tiny);
        assert_eq!(select(SANITIZE, wide, f64::MAX, 0), f64::MAX);
        let huge = [0., f64::MAX, f64::MAX, MISSING];
        assert_eq!(select(STEP_UP, huge, 0., i32::MAX), f64::MAX);
        let midpoint = [1.6e308, 1.7e308, 1., MISSING];
        assert_eq!(select(DEFAULT, midpoint, MISSING, 0), 1.65e308);
        assert!(select(u32::MAX, grid, 0., 0).is_nan());
    }
}
