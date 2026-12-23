//! Curves: the progress of a value for the progress of time.

use crate::motion::spring::Spring;
use crate::source_model::animation::{Easing, EasingPoint, StepPosition};

/// Where in the timing the curve is asked.
#[derive(Clone, Copy, Debug)]
pub struct EasingInput {
    /// The fraction of the segment. Outside [0, 1] when an outer curve overshoots.
    pub progress: f64,
    /// The length of the segment, for curves that follow real time.
    pub duration_ms: f64,
    /// The animation has not begun (Web Animations 1 "before flag"), where a step that jumps
    /// at the start has not jumped yet.
    pub before: bool,
}

impl EasingInput {
    fn at(self, progress: f64) -> Self {
        Self { progress, ..self }
    }

    /// The input of a curve that takes only this share of the segment.
    fn part(self, progress: f64, share: f64) -> Self {
        Self {
            progress,
            duration_ms: self.duration_ms * share,
            ..self
        }
    }

    fn seconds(self) -> f64 {
        self.progress * self.duration_ms / 1000.0
    }
}

/// The output of `easing`. It may leave [0, 1].
pub fn ease(easing: &Easing, input: EasingInput) -> f64 {
    let t = input.progress;
    match easing {
        Easing::Linear => t,
        Easing::CubicBezier { points } => cubic_bezier(*points, t),
        Easing::Steps { count, position } => steps(*count, *position, input),
        Easing::Points { points } => polyline(points, t),
        Easing::Spring { .. } => {
            Spring::of(easing).map_or(t, |spring| spring.position(input.seconds()))
        }
        Easing::Decay { rate } => 1.0 - (-rate * input.seconds().max(0.0)).exp(),
        Easing::Power { exponent } => t.max(0.0).powf(*exponent),
        Easing::HalfCosine => (1.0 - (std::f64::consts::PI * t).cos()) / 2.0,
        Easing::CircularArc => 1.0 - (1.0 - t.clamp(0.0, 1.0).powi(2)).sqrt(),
        Easing::Cycle { count } => (std::f64::consts::TAU * count * t).sin(),
        Easing::Elastic { period } => elastic(*period, t),
        Easing::BezierPath { segments } => bezier_path(segments, t),
        Easing::Flipped { easing } => 1.0 - ease(easing, input.at(1.0 - t)),
        Easing::Interval { start, end, easing } => {
            let inner = if t < *start {
                0.0
            } else if t >= *end {
                1.0
            } else {
                (t - start) / (end - start)
            };
            // At rest the curve's own ends do not matter.
            if inner == 0.0 || inner == 1.0 {
                inner
            } else {
                ease(easing, input.part(inner, end - start))
            }
        }
        Easing::Split { at, first, second } => {
            if t < *at {
                at * ease(first, input.part(t / at, *at))
            } else if *at >= 1.0 {
                1.0
            } else {
                at + (1.0 - at) * ease(second, input.part((t - at) / (1.0 - at), 1.0 - at))
            }
        }
        Easing::Sawtooth { count } => {
            if t >= 1.0 {
                1.0
            } else {
                (t * f64::from(*count)).rem_euclid(1.0)
            }
        }
    }
}

/// The swing has faded to a thousandth at the end of the time, where the curve rests on 1.
fn elastic(period: f64, t: f64) -> f64 {
    if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        1.0 - (-10.0 * t).exp2() * (std::f64::consts::TAU * t / period).cos()
    }
}

fn bezier(a: f64, b: f64, c: f64, d: f64, s: f64) -> f64 {
    let r = 1.0 - s;
    r * r * r * a + 3.0 * r * r * s * b + 3.0 * r * s * s * c + s * s * s * d
}

/// The curve parameter at which the ascending cubic `a, b, c, d` reaches `value`.
fn parameter([a, b, c, d]: [f64; 4], value: f64) -> f64 {
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    // The inputs ascend, so halving always converges; 60 halvings exhaust an f64.
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        if bezier(a, b, c, d, middle) < value {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.0
}

/// CSS Easing 1 §2.2. Outside [0, 1] the curve goes on along the tangent at its end.
fn cubic_bezier([x1, y1, x2, y2]: [f64; 4], t: f64) -> f64 {
    if t <= 0.0 {
        let slope = if x1 > 0.0 {
            y1 / x1
        } else if y1 == 0.0 && x2 > 0.0 {
            y2 / x2
        } else {
            0.0
        };
        return slope * t;
    }
    if t >= 1.0 {
        let slope = if x2 < 1.0 {
            (y2 - 1.0) / (x2 - 1.0)
        } else if y2 == 1.0 && x1 < 1.0 {
            (y1 - 1.0) / (x1 - 1.0)
        } else {
            0.0
        };
        return 1.0 + slope * (t - 1.0);
    }
    bezier(0.0, y1, y2, 1.0, parameter([0.0, x1, x2, 1.0], t))
}

fn bezier_path(segments: &[[f64; 6]], t: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    let mut start = (0.0, 0.0);
    for [x1, y1, x2, y2, x, y] in segments {
        if t < *x {
            let s = parameter([start.0, *x1, *x2, *x], t);
            return bezier(start.1, *y1, *y2, *y, s);
        }
        start = (*x, *y);
    }
    1.0
}

/// CSS Easing 2 §2.3.
fn steps(count: u32, position: StepPosition, input: EasingInput) -> f64 {
    let count = f64::from(count);
    let scaled = input.progress * count;
    let mut step = scaled.floor();
    let jumps_first = matches!(position, StepPosition::JumpStart | StepPosition::JumpBoth);
    if jumps_first {
        step += 1.0;
    }
    if input.before && scaled.fract() == 0.0 {
        step -= 1.0;
    }
    let jumps = match position {
        StepPosition::JumpStart | StepPosition::JumpEnd => count,
        StepPosition::JumpNone => count - 1.0,
        StepPosition::JumpBoth => count + 1.0,
    };
    if input.progress >= 0.0 {
        step = step.max(0.0);
    }
    if input.progress <= 1.0 {
        step = step.min(jumps);
    }
    step / jumps
}

/// CSS Easing 2 §2.1.1: straight lines, continued beyond the first and last point.
fn polyline(points: &[EasingPoint], t: f64) -> f64 {
    let [first, .., last] = points else {
        return points.first().map_or(t, |point| point.output);
    };
    // The last point at or before the input starts the line; a jump takes its later point.
    let after = points
        .iter()
        .rposition(|point| point.input <= t)
        .map_or(1, |index| index + 1)
        .clamp(1, points.len() - 1);
    let (Some(a), Some(b)) = (points.get(after - 1), points.get(after)) else {
        return last.output;
    };
    if b.input == a.input {
        return if t < a.input { first.output } else { b.output };
    }
    a.output + (b.output - a.output) * (t - a.input) / (b.input - a.input)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(easing: &Easing, progress: f64) -> f64 {
        ease(
            easing,
            EasingInput {
                progress,
                duration_ms: 1000.0,
                before: false,
            },
        )
    }

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-3,
            "{actual} is not {expected}"
        );
    }

    #[test]
    fn cubic_bezier_runs_through_its_ends_and_follows_the_tangent_outside() {
        let ease_curve = Easing::CubicBezier {
            points: [0.25, 0.1, 0.25, 1.0],
        };
        close(at(&ease_curve, 0.0), 0.0);
        close(at(&ease_curve, 1.0), 1.0);
        // The value Chrome computes for `ease` halfway.
        close(at(&ease_curve, 0.5), 0.8024);
        let overshoot = Easing::CubicBezier {
            points: [0.5, 1.0, 0.5, 1.0],
        };
        close(at(&overshoot, -0.1), -0.2);
        close(at(&overshoot, 1.5), 1.0);
    }

    #[test]
    fn an_elastic_curve_swings_around_its_end() {
        let out = Easing::Elastic { period: 0.4 };
        close(at(&out, 0.0), 0.0);
        close(at(&out, 0.1), 1.0);
        close(at(&out, 0.2), 1.25);
        close(at(&out, 1.0), 1.0);
        let turned = Easing::Flipped {
            easing: Box::new(out),
        };
        close(at(&turned, 0.8), -0.25);
    }

    #[test]
    fn steps_jump_where_css_easing_says() {
        let expected = [
            (StepPosition::JumpStart, [0.25, 0.5, 1.0, 1.0]),
            (StepPosition::JumpEnd, [0.0, 0.25, 0.75, 1.0]),
            (StepPosition::JumpNone, [0.0, 1.0 / 3.0, 1.0, 1.0]),
            (StepPosition::JumpBoth, [0.2, 0.4, 0.8, 1.0]),
        ];
        for (position, outputs) in expected {
            let easing = Easing::Steps { count: 4, position };
            for (input, output) in [0.0, 0.25, 0.75, 1.0].into_iter().zip(outputs) {
                close(at(&easing, input), output);
            }
        }
        let start = Easing::Steps {
            count: 1,
            position: StepPosition::JumpStart,
        };
        let before = EasingInput {
            progress: 0.0,
            duration_ms: 1000.0,
            before: true,
        };
        close(ease(&start, before), 0.0);
    }

    #[test]
    fn points_form_lines_and_jumps() {
        let point = |input, output| EasingPoint { input, output };
        let easing = Easing::Points {
            points: vec![
                point(0.0, 0.0),
                point(0.5, 0.2),
                point(0.5, 0.6),
                point(1.0, 1.0),
            ],
        };
        close(at(&easing, 0.25), 0.1);
        close(at(&easing, 0.5), 0.6);
        close(at(&easing, 0.75), 0.8);
        close(at(&easing, 1.5), 1.4);
        close(at(&easing, -0.5), -0.2);
    }

    #[test]
    fn cosine_and_circle_have_their_published_values() {
        // The table of the Android property animation guide, which gives three digits.
        for (input, output) in [
            (0.0, 0.0),
            (0.2, 0.1),
            (0.4, 0.345),
            (0.6, 0.654),
            (0.8, 0.9),
        ] {
            assert!(
                (at(&Easing::HalfCosine, input) - output).abs() < 5.5e-3,
                "{input}"
            );
        }
        // SwiftUI `UnitCurve.circularEaseIn` and `circularEaseInOut` on macOS 26.
        close(at(&Easing::CircularArc, 0.25), 1.0 - 0.9375_f64.sqrt());
        assert!((at(&Easing::CircularArc, 0.75) - 0.33856).abs() < 1e-5);
        let both = Easing::Split {
            at: 0.5,
            first: Box::new(Easing::CircularArc),
            second: Box::new(Easing::Flipped {
                easing: Box::new(Easing::CircularArc),
            }),
        };
        assert!((at(&both, 0.25) - 0.06699).abs() < 1e-5);
        assert!((at(&both, 0.75) - 0.93301).abs() < 1e-5);
    }

    #[test]
    fn a_spring_keeps_its_real_time_inside_a_part_of_the_segment() {
        let spring = Easing::Spring {
            mass: 1.0,
            stiffness: 100.0,
            damping: 20.0,
            velocity: None,
            step_ms: None,
        };
        let input = |progress, duration_ms| EasingInput {
            progress,
            duration_ms,
            before: false,
        };
        let alone = ease(&spring, input(0.25, 1000.0));
        let delayed = Easing::Interval {
            start: 0.5,
            end: 1.0,
            easing: Box::new(spring),
        };
        close(ease(&delayed, input(0.625, 2000.0)), alone);
    }

    #[test]
    fn combined_curves_rest_split_and_flip() {
        let square = || Box::new(Easing::Power { exponent: 2.0 });
        close(at(&Easing::Flipped { easing: square() }, 0.5), 0.75);
        let interval = Easing::Interval {
            start: 0.5,
            end: 1.0,
            easing: square(),
        };
        close(at(&interval, 0.4), 0.0);
        close(at(&interval, 0.75), 0.25);
        let split = Easing::Split {
            at: 0.4,
            first: Box::new(Easing::Linear),
            second: square(),
        };
        close(at(&split, 0.2), 0.2);
        close(at(&split, 0.7), 0.55);
        close(at(&Easing::Sawtooth { count: 3 }, 0.5), 0.5);
        close(at(&Easing::Cycle { count: 0.5 }, 0.5), 1.0);
        close(
            at(&Easing::Decay { rate: 2.0 }, 0.5),
            1.0 - (-1.0_f64).exp(),
        );
    }
}
