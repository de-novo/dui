//! Layer clocks and opacity for a variable-color symbol. All times are
//! frame counts. Keep a held frame at a pause, even for a clipped last round.
use std::cell::RefCell;
type Change = (f64, f64, bool);
struct Wave {
    length: f64,
    even: bool,
    changes: Vec<Change>,
}

struct Layer {
    index: usize,
    count: usize,
    fade: f64,
    spread: f64,
    cumulative: bool,
    reversing: bool,
    trail: f64,
    span: f64,
}
fn schedule(layer: Layer) -> Wave {
    let Layer {
        index,
        count,
        fade,
        spread,
        cumulative,
        reversing,
        trail,
        span,
    } = layer;
    let (i, n) = (index as f64, count as f64);
    if cumulative {
        let step = if count > 1 {
            fade.min(spread / (n - 1.))
        } else {
            0.
        };
        let last = step * (n - 1.) + fade;
        let (out, length) = if reversing {
            (last + fade + (n - 1. - i) * step, 2. * last + fade)
        } else {
            (last + fade, last + 2. * fade)
        };
        return Wave {
            length,
            even: false,
            changes: vec![(i * step, i * step + fade, true), (out, out + fade, false)],
        };
    }
    if !reversing {
        let length = span;
        let step = length / (n + trail);
        let lit = (i + 1.) * step;
        return Wave {
            length,
            even: false,
            changes: vec![(lit - step, lit, true), (lit, lit + trail * step, false)],
        };
    }
    let half = span;
    let step = half / (n - 2. + trail);
    let there = i * step;
    let back = half + (n - 1. - i) * step;
    let lit = |at: f64| (at - step, at, true);
    let away = |at: f64| (at, at + trail * step, false);
    let changes = if index == 0 {
        vec![away(0.), lit(back)]
    } else if index + 1 == count {
        vec![lit(there), away(half)]
    } else {
        vec![lit(there), away(there), lit(back), away(back)]
    };
    Wave {
        length: 2. * half,
        even: true,
        changes,
    }
}

type Curve = [f64; 4];
const SMOOTH: Curve = [0.33, 0., 0.67, 1.];

fn prefix(share: f64) -> (f64, Curve) {
    let axis = |a: f64, b: f64, t: f64| {
        let mix = |p: f64, q: f64| p + (q - p) * t;
        let first = mix(0., a);
        let mid = mix(a, b);
        let second = mix(first, mid);
        [first, second, mix(second, mix(mid, mix(b, 1.)))]
    };
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..40 {
        let t = (lo + hi) / 2.;
        if axis(0.33, 0.67, t)[2] < share {
            lo = t;
        } else {
            hi = t;
        }
    }
    let [a, b, x] = axis(0.33, 0.67, hi);
    let [c, d, y] = axis(0., 1., hi);
    (y, [a / x, c / y, b / x, d / y])
}

fn round(out: &mut Vec<f64>, changes: &[Change], start: f64, low: f64, end: f64, count: f64) {
    let mut frames = vec![(0., start, None)];
    let (mut at, mut value) = (0., start);
    for &(from, to, lit) in changes {
        if from > at {
            frames.push((from, value, None));
        }
        let (share, easing) = if to > end {
            prefix((end - from) / (to - from))
        } else {
            (1., SMOOTH)
        };
        if let Some(last) = frames.last_mut() {
            last.2 = Some(easing);
        }
        at = to.min(end);
        let target = if lit { 1. } else { low };
        value += (target - value) * share;
        frames.push((at, value, None));
    }
    if at < end - 1e-6 {
        frames.push((end, value, None));
    }
    // Each round has a three-number header followed by variable-length
    // keyframes. Only the truncated final curve needs explicit handles.
    out.extend([end, count, frames.len() as f64]);
    for (at, value, easing) in frames {
        out.extend([(at / end).min(1.), value]);
        match easing {
            None => out.push(0.),
            Some(points) if points == SMOOTH => out.push(1.),
            Some(points) => {
                out.push(2.);
                out.extend(points);
            }
        }
    }
}

thread_local! {static RESULT:RefCell<Vec<f64>>=const{RefCell::new(Vec::new())};}

// Fixed bounds per layer (at most three rounds and six changes per round).
// The Node host reads the buffer synchronously before the next layer.
#[unsafe(no_mangle)]
pub extern "C" fn symbol_wave(
    index: usize,
    count: usize,
    fade: f64,
    spread: f64,
    cumulative: bool,
    reversing: bool,
    trail: f64,
    span: f64,
    low: f64,
    paused: bool,
    rest: f64,
    rounds: f64,
    ending: f64,
) -> *const f64 {
    let wave = schedule(Layer {
        index,
        count,
        fade,
        spread,
        cumulative,
        reversing,
        trail,
        span,
    });
    let rest = if wave.even && !paused { 0. } else { rest };
    let begin = wave.length + rest;
    let start = if wave.changes.last().is_some_and(|c| c.2) {
        1.
    } else {
        low
    };
    RESULT.with_borrow_mut(|out| {
        out.clear();
        out.push(0.);
        round(out, &[(0., fade, false)], 1., low, fade, 1.);
        if rounds == f64::INFINITY {
            round(out, &wave.changes, start, low, begin, rounds);
        } else {
            if rounds > 1. {
                round(out, &wave.changes, start, low, begin, rounds - 1.);
            }
            let mut end = wave.length + ending;
            let mut changes = wave.changes;
            if begin < end {
                if start == 1. {
                    changes.push((begin, begin, false));
                }
                changes.push((begin, begin + fade, true));
                end = end.min(begin + fade);
            }
            round(out, &changes, start, low, end, 1.);
        }
        out[0] = out.len() as f64;
        out.as_ptr()
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipped_curve_keeps_normalized_handles() {
        let (value, points) = prefix(0.5);
        assert_eq!(value, 0.5);
        assert_eq!(points[0], 0.33);
        assert_eq!(points[1], 0.);
    }
    #[test]
    fn reversing_last_layer_holds_until_turn() {
        let wave = schedule(Layer {
            index: 2,
            count: 3,
            fade: 10.,
            spread: 0.,
            cumulative: false,
            reversing: true,
            trail: 1.,
            span: 40.,
        });
        assert_eq!(wave.changes, [(20., 40., true), (40., 60., false)]);
        assert_eq!(wave.length, 80.);
    }
}
