//! Closed-form motion and the platform-specific tests for coming to rest.
use super::*;
const NO_REST: &str = "A spring without damping never comes to rest";
const LEFT: f64 = 1e-4;
const LOOK_SECONDS: f64 = 1e-4;

pub(super) struct Spring {
    sin_cos: SinCos,
    slowed: f64,
    frequency_squared: f64,
}
impl Spring {
    pub(super) fn read(v: &F, sin_cos: SinCos) -> Read<Self> {
        let mass = get(v, "mass")?;
        if mass <= 0. {
            return Err(INVALID.into());
        }
        Ok(Self {
            sin_cos,
            slowed: finite(get(v, "damping")? / (2. * mass))?,
            frequency_squared: finite(get(v, "stiffness")? / mass)?,
        })
    }
    pub(super) fn state(&self, place: f64, speed: f64, t: f64) -> Read<[f64; 2]> {
        let slowed = self.slowed;
        let square = slowed * slowed - self.frequency_squared;
        let fades = (-slowed * t).exp();
        let pull = speed + slowed * place;
        let turn = square.abs().sqrt();
        // For a large positive argument cosh and sinh overflow even though
        // both physical modes decay. Combine their exponentials first.
        if square > 0. && slowed > 0. && turn * t > 700. {
            let fast = -slowed - turn;
            let slow = self.frequency_squared / fast;
            let a = (speed - fast * place) / (2. * turn);
            let b = place - a;
            let first = a * (slow * t).exp();
            let second = b * (fast * t).exp();
            return Ok([
                finite(first + second)?,
                finite(slow * first + fast * second)?,
            ]);
        }
        let (even, odd, slope) = if turn < 1e-6 * slowed {
            (1., t, 0.)
        } else {
            let angle = turn * t;
            let (even, odd) = if square < 0. {
                let (sin, cos) = (self.sin_cos)(angle);
                (cos, sin / turn)
            } else {
                (angle.cosh(), angle.sinh() / turn)
            };
            (even, odd, square * odd)
        };
        let displacement = place * even + pull * odd;
        Ok([
            finite(fades * displacement)?,
            finite(fades * (place * slope + pull * even) - slowed * fades * displacement)?,
        ])
    }
    fn reach(&self, speed: f64, t: f64) -> Read<f64> {
        let square = self.frequency_squared - self.slowed * self.slowed;
        if square > 0. {
            return finite(
                (-self.slowed * t).exp() * length(1., (self.slowed - speed) / square.sqrt()),
            );
        }
        Ok(self.state(-1., speed, t)?[0].abs())
    }
}
pub(super) fn at(v: &F, sin_cos: SinCos) -> Read<F> {
    let spring = Spring::read(v.at("spring"), sin_cos)?;
    let [place, speed] = spring.state(get(v, "place")?, get(v, "speed")?, get(v, "seconds")?)?;
    Ok(F::object([
        ("place", number(place)),
        ("speed", number(speed)),
    ]))
}
pub(super) fn creeps(v: &F) -> Read<F> {
    Ok(F::Bool(
        get(v, "damping")? > 2. * (get(v, "stiffness")? * get(v, "mass")?).sqrt() * (1. + 1e-9),
    ))
}
fn moving(v: &F, sin_cos: SinCos) -> Read<Spring> {
    let s = v.at("spring");
    if s.at("damping").number().unwrap_or_default() <= 0. {
        return Err(NO_REST.into());
    }
    Spring::read(s, sin_cos)
}
// Preserve repeated addition: a multiplied step can change the first
// crossing at a threshold, which changes the number of frames.
pub(super) fn resting(v: &F, sin_cos: SinCos) -> Read<f64> {
    let s = moving(v, sin_cos)?;
    let (way, speed) = (get(v, "way")?, get(v, "speed")?);
    if s.slowed < s.frequency_squared.sqrt() * (1. - 1e-9) {
        let envelope = finite(way.abs() + (speed - s.slowed * way).abs())?;
        // The crossing has already happened for a stationary or sub-threshold step.
        if envelope <= LEFT {
            return Ok(0.);
        }
        return finite((envelope / LEFT).ln() / s.slowed);
    }
    let mut seconds = 0.;
    for _ in 0..MAX_ROWS {
        if s.state(-way, speed, seconds)?[0].abs() < LEFT {
            return Ok(seconds);
        }
        seconds += 0.1;
    }
    Err(LIMIT.into())
}
pub(super) fn reach(v: &F, sin_cos: SinCos) -> Read<f64> {
    let spring = moving(v, sin_cos)?;
    let distance = get(v, "distance")?.abs();
    let threshold = get(v, "threshold")?;
    if threshold <= 0. {
        return Err("A spring needs a positive visibility threshold".into());
    }
    if distance == 0. {
        return Ok(0.);
    }
    let near = threshold / distance;
    let speed = get(v, "speed")?;
    let mut seconds = 0.;
    for _ in 0..MAX_ROWS {
        if spring.reach(speed, seconds)? < near {
            return Ok(seconds);
        }
        seconds += LOOK_SECONDS;
    }
    Err(LIMIT.into())
}
struct Trace {
    seconds: f64,
    steps: usize,
    goal: f64,
    place: f64,
    speed: f64,
    seen: f64,
}
fn trace(s: Spring, t: Trace) -> Read<F> {
    if t.steps >= MAX_ROWS {
        return Err(LIMIT.into());
    }
    let mut rows = Vec::with_capacity(t.steps + 1);
    for i in 0..t.steps {
        let time = i as f64 * t.seconds / t.steps as f64;
        rows.push([
            i as f64 / t.steps as f64,
            t.goal + s.state(t.place, t.speed, time)?[0],
        ]);
    }
    rows.push([1., t.goal]);
    let kept = rows::column(&rows, 1, t.seen)?;
    if kept.len() > MAX_FRAMES {
        return Err(LIMIT.into());
    }
    let points = kept
        .into_iter()
        .map(|i| {
            F::object([
                ("input", number(rows[i][0])),
                ("output", number(rows[i][1])),
            ])
        })
        .collect();
    let easing = F::object([("kind", text("points")), ("points", F::List(points))]);
    Ok(F::object([
        ("durationMs", number(t.seconds * 1000.)),
        ("easing", easing),
    ]))
}
pub(super) fn started(v: &F, sin_cos: SinCos) -> Read<F> {
    let seconds = reach(v, sin_cos)?.max(default(v, "atLeast", 0.)?);
    let steps = (seconds / LOOK_SECONDS).ceil().max(1.) as usize;
    trace(
        moving(v, sin_cos)?,
        Trace {
            seconds,
            steps,
            goal: 1.,
            place: -1.,
            speed: get(v, "speed")?,
            seen: 0.000005,
        },
    )
}
pub(super) fn resume(v: &F, sin_cos: SinCos) -> Read<F> {
    let s = v.at("spring");
    let ratio = get(s, "damping")? / (2. * (get(s, "stiffness")? * default(s, "mass", 1.)?).sqrt());
    if !ratio.is_finite() || ratio <= 0. || ratio > 1. + 1e-6 {
        return Err(gap("dampedDuration", ""));
    }
    let seconds = get(v, "seconds")?;
    let ratio = ratio.min(1.);
    let w = clocks::damped(seconds, ratio, 0., 0.001)?;
    let spring = Spring {
        sin_cos,
        frequency_squared: w * w,
        slowed: ratio * w,
    };
    let goal = if yes(v, "reversed") { 0. } else { 1. };
    let mut timing = trace(
        spring,
        Trace {
            seconds,
            steps: 400,
            goal,
            place: get(v, "shown")? - goal,
            speed: 0.,
            seen: 0.0005,
        },
    )?;
    timing.put("fill", text("both"));
    Ok(timing)
}

// Flutter's simulation compares the absolute discriminant with 1e-9,
// independently of the relative critical band used by the timing solver.
impl Spring {
    pub(super) fn simulation(
        &self,
        away: f64,
        speed: f64,
        t: f64,
        exp: fn(f64) -> f64,
    ) -> Read<f64> {
        let square = self.slowed * self.slowed - self.frequency_squared;
        if square.abs() < 1e-9 {
            return finite((away + (speed + self.slowed * away) * t) * exp(-self.slowed * t));
        }
        let root = square.abs().sqrt();
        let side = (speed + self.slowed * away) / root;
        if square < 0. {
            let (sin, cos) = (self.sin_cos)(root * t);
            return finite((away * cos + side * sin) * exp(-self.slowed * t));
        }
        finite(
            ((away + side) * exp((root - self.slowed) * t)
                + (away - side) * exp((-root - self.slowed) * t))
                / 2.,
        )
    }
}
