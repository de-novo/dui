//! Explicit, linear replacement opacity tracks. The Rust binding checks
//! compositing, easing and iterationStart before sampling.

pub(crate) const MAX_FRAMES: usize = 256;
const MAX_INTEGER: f64 = 9_007_199_254_740_991.0;

/// A CSS number or percentage whose computed opacity needs no clamping.
pub(crate) fn parse(css: &str) -> Option<f64> {
    let text = css.trim_matches([' ', '\t', '\n', '\r', '\x0c']);
    let percent = text.strip_suffix('%');
    let number = percent.unwrap_or(text);
    // Rust also accepts "1." and "1.e2", but CSS requires a fractional digit.
    if let Some((_, fraction)) = number.split_once('.')
        && !fraction.as_bytes().first().is_some_and(u8::is_ascii_digit)
    {
        return None;
    }
    let raw = number.parse::<f64>().ok()?;
    let value = if percent.is_some() { raw / 100.0 } else { raw };
    (0.0..=1.0).contains(&value).then_some(value)
}

pub(crate) fn valid(points: &[[f64; 2]], spec: [f64; 6]) -> bool {
    let [duration, delay, count, direction, fill, end_delay] = spec;
    duration.is_finite()
        && duration > 0.0
        && delay.is_finite()
        && end_delay == 0.0
        && (count == f64::INFINITY
            || ((1.0..=MAX_INTEGER).contains(&count) && count.fract() == 0.0))
        && [direction, fill]
            .into_iter()
            .all(|v| matches!(v, 0.0 | 1.0 | 2.0 | 3.0))
        && (2..=MAX_FRAMES).contains(&points.len())
        && points[0][0] == 0.0
        && points[points.len() - 1][0] == 1.0
        && points
            .iter()
            .flatten()
            .all(|value| (0.0..=1.0).contains(value))
        && points.windows(2).all(|pair| pair[0][0] < pair[1][0])
}

fn interpolate(points: &[[f64; 2]], progress: f64) -> Option<f64> {
    let index = points.partition_point(|p| p[0] < progress);
    let [end, b] = *points.get(index)?;
    // Do not lose a tiny endpoint in the subtraction of almost equal values.
    if progress == end {
        return Some(b);
    }
    let [start, a] = points[index.checked_sub(1)?];
    let mix = (progress - start) / (end - start);
    Some((1.0 - mix) * a + mix * b)
}

pub(crate) fn sample(points: &[[f64; 2]], spec: [f64; 6], local_ms: f64) -> Option<f64> {
    if !valid(points, spec) || !local_ms.is_finite() {
        return None;
    }
    let [duration, delay, count, direction, fill, _] = spec;
    let active = local_ms - delay;
    if active < 0.0 && !matches!(fill, 1.0 | 3.0) {
        return None;
    }
    let mut overall = active.max(0.0) / duration;
    // A decimal deadline such as 0.3 / 0.1 can land one ULP below an
    // iteration boundary. At the final boundary, use the last iteration.
    if overall.next_up() == overall.ceil() {
        overall = overall.ceil();
    }
    let (iteration, fraction) = if overall >= count {
        if !matches!(fill, 2.0 | 3.0) || !count.is_finite() {
            return None;
        }
        (count - 1.0, 1.0)
    } else {
        if overall > MAX_INTEGER {
            return None;
        }
        (overall.floor(), overall.fract())
    };
    let odd = iteration % 2.0 == 1.0;
    let reverse = direction == 1.0 || (direction == 2.0 && odd) || (direction == 3.0 && !odd);
    let progress = if reverse { 1.0 - fraction } else { fraction };
    let value = interpolate(points, progress)?;
    // One leading digit plus five fractional digits, rounded to nearest even.
    format!("{value:.5e}").parse().ok()
}

#[cfg(test)]
mod tests {
    use super::{MAX_FRAMES, parse, sample, valid};
    const RAMP: [[f64; 2]; 2] = [[0.0, 0.0], [1.0, 1.0]];
    const BASE: [f64; 6] = [100.0, 0.0, 1.0, 0.0, 0.0, 0.0];

    #[test]
    fn css_tokens() {
        for text in ["+.5", "0.5", "5e-1", "\t+5E+1%\n", "50.0%"] {
            assert_eq!(parse(text), Some(0.5), "{text}");
        }
        assert_eq!(parse("-0%"), Some(0.0));
        for text in [
            "", ".", "1.", "1.e0", "1e", "NaN", "-inf", "1e500", "-.1", "101%", "1 %", "1%%",
            "0x1", "1_0%", "0px", "\u{a0}1",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn rejects_invalid_tracks() {
        assert!(valid(&RAMP, BASE));
        assert!(!valid(&[], BASE));
        for offset in [-0.1, 0.0, 1.0, 1.1, f64::NAN, f64::INFINITY] {
            assert!(!valid(&[RAMP[0], [offset, 0.5], RAMP[1]], BASE));
        }
        for (i, v) in [
            (0, 0.0),
            (0, f64::INFINITY),
            (1, f64::NAN),
            (2, 0.5),
            (2, 9_007_199_254_740_992.0),
            (3, 4.0),
            (4, -1.0),
            (5, 1.0),
        ] {
            let mut spec = BASE;
            spec[i] = v;
            assert!(!valid(&RAMP, spec));
        }
        assert!(!valid(&[[0.0, f64::NAN], RAMP[1]], BASE));
        assert_eq!(sample(&RAMP, BASE, f64::NAN), None);
        let points: Vec<_> = (0..=MAX_FRAMES)
            .map(|i| [i as f64 / MAX_FRAMES as f64, 0.5])
            .collect();
        assert!(!valid(&points, BASE));
    }

    #[test]
    fn delays_fill_and_direction() {
        assert_eq!(sample(&RAMP, BASE, -1.0), None);
        assert_eq!(sample(&RAMP, BASE, 100.0), None);
        assert_eq!(sample(&RAMP, [100., -25., 1., 0., 0., 0.], 0.), Some(0.25));
        assert_eq!(sample(&RAMP, [100., 20., 1., 1., 1., 0.], 0.), Some(1.));
        assert_eq!(
            sample(&RAMP, [100., 0., f64::INFINITY, 2., 0., 0.], 125.),
            Some(0.75)
        );
        for (count, direction, end) in [(2., 2., 0.), (3., 2., 1.), (2., 3., 1.), (3., 3., 0.)] {
            assert_eq!(
                sample(&RAMP, [0.1, 0., count, direction, 2., 0.], 0.3),
                Some(end)
            );
        }
    }

    #[test]
    fn decimal_deadlines_and_computed_precision() {
        assert_eq!(sample(&RAMP, [0.1, 0., 3., 0., 0., 0.], 0.3), None);
        assert_eq!(sample(&RAMP, BASE, 100. / 512.), Some(0.00195312));
        assert_eq!(sample(&RAMP, BASE, 300. / 512.), Some(0.00585938));
        let points = [[0., 1.], [0.25, 1e-18], [1., 0.]];
        assert_eq!(sample(&points, BASE, 25.), Some(1e-18));
        assert_eq!(sample(&points, BASE, 12.5), Some(0.5));
    }
}
