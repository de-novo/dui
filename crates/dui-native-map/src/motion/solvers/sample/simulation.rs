//! Flutter friction, spring and bounded simulations. A spring after a
//! boundary crossing starts between ticks of the original display clock.
use super::*;

struct Drag {
    exp: fn(f64) -> f64,
    start: f64,
    speed: f64,
    rate: f64,
    steady: f64,
    stop: f64,
    end: f64,
}

fn crossing(mut high: f64, passed: impl Fn(f64) -> bool) -> f64 {
    let mut low = 0.;
    for _ in 0..100 {
        let mid = (low + high) / 2.;
        if passed(mid) {
            high = mid;
        } else {
            low = mid;
        }
    }
    high
}

impl Drag {
    fn read(v: &F, math: Math) -> Read<Self> {
        let start = get(v, "position")?;
        let speed = get(v, "velocity")?;
        let read = |key| {
            finite(numeric(
                v.string("platform").unwrap_or_default(),
                v.at(key),
                key,
            )?)
        };
        let rate = -(math.log)(read("drag")?);
        if !rate.is_finite() || rate <= 0. {
            return Err("A friction that does not slow the movement has no end".into());
        }
        let loss = read("constantDeceleration")?;
        let mut drag = Self {
            exp: math.exp,
            start,
            speed,
            rate,
            steady: speed.signum() * loss,
            stop: f64::INFINITY,
            end: start + speed / rate,
        };
        if loss != 0. {
            drag.stop = crossing(finite((speed / loss).abs())?, |t| {
                drag.speed_at(t) * speed <= 0.
            });
            drag.end = drag.at(drag.stop);
        }
        finite(drag.end)?;
        Ok(drag)
    }
    fn at(&self, time: f64) -> f64 {
        let t = time.min(self.stop);
        self.start + self.speed / self.rate * (1. - (self.exp)(-self.rate * t))
            - self.steady * t * t / 2.
    }
    fn speed_at(&self, t: f64) -> f64 {
        if t >= self.stop {
            0.
        } else {
            self.speed * (self.exp)(-self.rate * t) - self.steady * t
        }
    }
}

struct Return {
    exp: fn(f64) -> f64,
    spring: Spring,
    away: f64,
    speed: f64,
    bound: f64,
}
impl Return {
    fn at(&self, t: f64) -> Read<f64> {
        finite(self.bound + self.spring.simulation(self.away, self.speed, t, self.exp)?)
    }
}

pub(super) struct Movement {
    drag: Option<Drag>,
    back: Option<Return>,
    start: f64,
    done: Option<f64>,
    end: f64,
    bounds: Vec<[f64; 2]>,
}

fn edge(x: f64, lo: f64, hi: f64) -> Option<f64> {
    if x < lo {
        Some(lo)
    } else if x > hi {
        Some(hi)
    } else {
        None
    }
}

impl Movement {
    fn returning(v: &F, from: f64, bound: f64, speed: f64, math: Math) -> Read<Self> {
        if let Some(reason) = v.string("springError") {
            return Err(reason.into());
        }
        let mut spec = v.at("spring").clone();
        if !spec.has("mass") {
            spec.put("mass", number(1.));
        }
        let spring = Spring::read(&spec, math.trig)?;
        let back = Return {
            exp: math.exp,
            spring,
            away: finite(from - bound)?,
            speed,
            bound,
        };
        Ok(Self {
            drag: None,
            back: Some(back),
            start: 0.,
            done: None,
            end: bound,
            bounds: vec![],
        })
    }
    fn path(v: &F, math: Math) -> Read<Self> {
        let speed = get(v, "velocity")?;
        if v.string("kind") == Some("spring") {
            return Self::returning(v, get(v, "start")?, get(v, "end")?, speed, math);
        }
        let start = get(v, "position")?;
        let limits = match v.string("kind") {
            Some("bouncing") => {
                let (lo, hi) = (get(v, "leadingExtent")?, get(v, "trailingExtent")?);
                if let Some(bound) = edge(start, lo, hi) {
                    return Self::returning(v, start, bound, speed, math);
                }
                Some((lo, hi))
            }
            Some("friction") => None,
            _ => return Err("The simulation is not known".into()),
        };
        let drag = Drag::read(v, math)?;
        if let Some(bound) = limits.and_then(|(lo, hi)| edge(drag.end, lo, hi)) {
            let stop = if drag.stop.is_finite() {
                drag.stop
            } else {
                60.
            };
            let time = crossing(stop, |t| {
                if speed > 0. {
                    drag.at(t) >= bound
                } else {
                    drag.at(t) <= bound
                }
            });
            let mut out = Self::returning(v, bound, bound, finite(drag.speed_at(time))?, math)?;
            out.start = time;
            out.drag = Some(drag);
            return Ok(out);
        }
        Ok(Self {
            end: drag.end,
            drag: Some(drag),
            back: None,
            start: 0.,
            done: None,
            bounds: vec![],
        })
    }
    fn local(&self, t: f64) -> Read<f64> {
        if let Some(back) = &self.back {
            return back.at(t);
        }
        finite(self.drag.as_ref().ok_or(INVALID)?.at(t))
    }
    fn before(&self, t: f64) -> Read<f64> {
        if t < self.start {
            return finite(self.drag.as_ref().ok_or(INVALID)?.at(t));
        }
        self.local(t - self.start)
    }
    pub(super) fn at(&self, t: f64) -> Read<f64> {
        if self.done.is_some_and(|done| t >= done) {
            return Ok(self.end);
        }
        let mut value = self.before(t)?;
        for &[lo, hi] in &self.bounds {
            value = value.max(lo).min(hi);
        }
        Ok(value)
    }
    fn settle(&mut self, tolerance: &F) -> Read<()> {
        let velocity = get(tolerance, "velocity")?;
        let distance = get(tolerance, "distance")?;
        let clock = if tolerance.has("frame") {
            let hz = finite(1. / get(tolerance, "frame")?)?;
            if hz <= 0. {
                return Err(INVALID.into());
            }
            Some((hz, (self.start * hz - 1e-9).ceil()))
        } else {
            None
        };
        for index in 0..MAX_ROWS {
            let i = index as f64;
            let t = clock.map_or(i * 1e-4, |(hz, first)| (first + i) / hz - self.start);
            if t * 1000. > LONGEST_MS {
                return Err(NO_REST.into());
            }
            let diff = self.local(t + 1e-6)? - self.local((t - 1e-6).max(0.))?;
            let speed = diff / if t > 1e-6 { 2e-6 } else { 1e-6 };
            if speed.abs() < velocity
                && (self.back.is_none() || (self.local(t)? - self.end).abs() < distance)
            {
                if self.back.is_none() {
                    self.end = self.local(t)?;
                }
                self.done = Some(self.start + t);
                return Ok(());
            }
        }
        Err(LIMIT.into())
    }
    pub(super) fn read(mut v: &F, math: Math) -> Read<Self> {
        let mut bounds = vec![];
        while v.string("kind") == Some("clamped") {
            let bound = |key| match v.string(key) {
                Some("-infinite") => Ok(f64::NEG_INFINITY),
                Some("infinite") => Ok(f64::INFINITY),
                _ => get(v, key),
            };
            bounds.push([bound("xMin")?, bound("xMax")?]);
            v = v.at("inner");
        }
        let mut path = Self::path(v, math)?;
        if let Some(tolerance) = v.field("tolerance") {
            path.settle(tolerance)?;
        }
        for [lo, hi] in bounds.into_iter().rev() {
            path.end = path.end.max(lo).min(hi);
            path.bounds.push([lo, hi]);
        }
        Ok(path)
    }
}

pub(super) fn run(v: &F, math: Math) -> Read<F> {
    let path = Movement::read(v, math)?;
    // An outer clamp observes the stopped inner trajectory and has no
    // independent end tick of its own.
    let series = if path.bounds.is_empty() {
        sample(|t| path.before(t), path.end, 0.05, path.done)?
    } else {
        sample(|t| path.at(t), path.end, 0.05, None)?
    };
    Ok(series.raw())
}
