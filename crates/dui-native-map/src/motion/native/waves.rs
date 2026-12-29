//! Layer clocks and opacity for a variable-color symbol. All times are frame counts. A held
//! frame stays at a pause, even for a clipped last round.
use super::F;
use super::value::{count as amount, rec};

type Change = (f64, f64, bool);
type Curve = [f64; 4];
struct Schedule {
    length: f64,
    even: bool,
    changes: Vec<Change>,
}

/// What a rule and an effect say about the wave of one layer.
pub(super) struct Wave {
    pub index: usize,
    pub count: usize,
    pub fade: f64,
    pub spread: f64,
    pub cumulative: bool,
    pub reversing: bool,
    pub trail: f64,
    pub span: f64,
    pub low: f64,
    pub paused: bool,
    pub rest: f64,
    pub rounds: f64,
    pub ending: f64,
}
/// One round, or several that are the same.
pub(super) struct Round {
    pub frames: f64,
    pub count: f64,
    pub tracks: Vec<F>,
}

const SMOOTH: Curve = [0.33, 0., 0.67, 1.];

impl Wave {
    fn schedule(&self) -> Schedule {
        let (i, n) = (self.index as f64, self.count as f64);
        let (fade, trail) = (self.fade, self.trail);
        if self.cumulative {
            let step = if self.count > 1 {
                fade.min(self.spread / (n - 1.))
            } else {
                0.
            };
            let last = step * (n - 1.) + fade;
            let (out, length) = if self.reversing {
                (last + fade + (n - 1. - i) * step, 2. * last + fade)
            } else {
                (last + fade, last + 2. * fade)
            };
            return Schedule {
                length,
                even: false,
                changes: vec![(i * step, i * step + fade, true), (out, out + fade, false)],
            };
        }
        if !self.reversing {
            let length = self.span;
            let step = length / (n + trail);
            let lit = (i + 1.) * step;
            return Schedule {
                length,
                even: false,
                changes: vec![(lit - step, lit, true), (lit, lit + trail * step, false)],
            };
        }
        let half = self.span;
        let step = half / (n - 2. + trail);
        let there = i * step;
        let back = half + (n - 1. - i) * step;
        let lit = |at: f64| (at - step, at, true);
        let away = |at: f64| (at, at + trail * step, false);
        let changes = if self.index == 0 {
            vec![away(0.), lit(back)]
        } else if self.index + 1 == self.count {
            vec![lit(there), away(half)]
        } else {
            vec![lit(there), away(there), lit(back), away(back)]
        };
        Schedule {
            length: 2. * half,
            even: true,
            changes,
        }
    }

    pub fn play(&self) -> Vec<Round> {
        let Self {
            fade,
            low,
            rounds,
            ending,
            ..
        } = *self;
        let mut wave = self.schedule();
        let rest = if wave.even && !self.paused {
            0.
        } else {
            self.rest
        };
        let begin = wave.length + rest;
        let start = if wave.changes.last().is_some_and(|c| c.2) {
            1.
        } else {
            low
        };
        let mut out = vec![round(&[(0., fade, false)], 1., low, fade, 1.)];
        if rounds == f64::INFINITY {
            out.push(round(&wave.changes, start, low, begin, rounds));
            return out;
        }
        if rounds > 1. {
            out.push(round(&wave.changes, start, low, begin, rounds - 1.));
        }
        let mut end = wave.length + ending;
        if begin < end {
            if start == 1. {
                wave.changes.push((begin, begin, false));
            }
            wave.changes.push((begin, begin + fade, true));
            end = end.min(begin + fade);
        }
        out.push(round(&wave.changes, start, low, end, 1.));
        out
    }
}

/// The part of the smooth curve until a share of its time, as a curve of its own.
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

fn round(changes: &[Change], start: f64, low: f64, end: f64, count: f64) -> Round {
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
    let keyframes: Vec<F> = frames
        .into_iter()
        .map(|(at, value, easing)| {
            rec! {
                "offset" => (at / end).min(1.),
                "value" => amount(value),
                "easing" => easing.map(|points: Curve| rec!{"kind" => "cubicBezier", "points" => points}),
            }
        })
        .collect();
    Round {
        frames: end,
        count,
        tracks: vec![rec! {"property" => "opacity", "keyframes" => keyframes}],
    }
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
        let wave = Wave {
            index: 2,
            count: 3,
            fade: 10.,
            spread: 0.,
            cumulative: false,
            reversing: true,
            trail: 1.,
            span: 40.,
            low: 0.,
            paused: false,
            rest: 0.,
            rounds: 1.,
            ending: 0.,
        }
        .schedule();
        assert_eq!(wave.changes, [(20., 40., true), (40., 60., false)]);
        assert_eq!(wave.length, 80.);
    }
}
