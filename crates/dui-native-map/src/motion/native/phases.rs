//! A view of SwiftUI that goes through phases (source model §9). The animation of a phase takes the
//! value there, and the next phase begins when its duration is over, whether a spring has come to
//! rest by then or not. Measured with scripts/platforms/motion-host-shared/Phases.swift.
use super::running::value_of;
use super::solved::{opt_number, spring_at, thinned};
use super::table::{Known, gap, list_of, rule_of};
use super::timing::timing_of;
use super::value::{rec, spelled, truth, with};
use super::{Cx, F, Read};

/// The steps in seconds in which SwiftUI moves a spring, and in which the way is looked at here.
const STEP: f64 = 1. / 300.;
/// The part of the way that no one sees.
const SEEN: f64 = 0.0005;
/// The most rounds until springs begin each one alike, and the most seconds until the last rests.
const ROUNDS: usize = 20;
const LONGEST: f64 = 10.;
const MAX_ROWS: f64 = 1_048_576.;

/// A spring that has moved for `seconds`, in SwiftUI's own steps where it takes them.
fn sprung(c: &Cx, spring: &F, [place, speed]: [f64; 2], seconds: f64) -> Read<[f64; 2]> {
    let step = opt_number(spring, "stepMs");
    if step.is_nan() || step == 0. {
        return spring_at(c, spring, place, speed, seconds);
    }
    let [stiffness, damping, mass] =
        ["stiffness", "damping", "mass"].map(|key| opt_number(spring, key));
    stepped([place, speed], seconds, step, [stiffness, damping, mass])
        .or_gap("The phase clock cannot advance")
}
fn stepped(
    [mut place, mut speed]: [f64; 2],
    seconds: f64,
    ms: f64,
    [stiffness, damping, mass]: [f64; 3],
) -> Option<[f64; 2]> {
    let step = ms / 1000.;
    let mut left = seconds + step * 1e-3;
    // A positive step can underflow in seconds. A clock that cannot advance has no sample.
    if !step.is_finite() || step <= 0. || !left.is_finite() {
        return None;
    }
    while left >= step {
        speed -= ((stiffness * place + damping * speed) / mass) * step;
        place += speed * step;
        let next = left - step;
        if next == left {
            return None;
        }
        left = next;
    }
    Some([place, speed])
}

/// How long a phase lasts in milliseconds: a spring has its duration, one undamped swing, for
/// which SwiftUI leaves out the mass of a spring that is given by its constants.
fn length_of(platform: &str, spec: &F, timing: &F) -> Read<f64> {
    let delay = timing.at("delayMs").number().unwrap_or(0.);
    let endless = timing.string("iterations") == Some("infinite");
    let iterations = timing.at("iterations").number().unwrap_or(1.);
    let easing = timing.at("easing");
    if easing.string("kind") != Some("spring") {
        return if endless {
            gap("A phase whose animation repeats without end has no next one")
        } else {
            Ok(delay + opt_number(timing, "durationMs") * iterations)
        };
    }
    if endless || iterations != 1. {
        return gap("springLength");
    }
    let rule = rule_of(platform, "timings", &spelled(spec.field("type")))?;
    let light = truth(rule.as_ref().and_then(|r| r.field("phaseWithoutMass")));
    let mass = if light {
        1.
    } else {
        opt_number(easing, "mass")
    };
    let swing = (mass / opt_number(easing, "stiffness")).sqrt();
    Ok(delay + 2000. * std::f64::consts::PI * swing)
}

/// A way to a phase, when it begins and how long it lasts in milliseconds.
struct Step {
    to: F,
    begin: f64,
    length: f64,
    timing: Option<F>,
}
/// The steps from phase to phase and the length of all of them.
struct Course {
    steps: Vec<Step>,
    length: f64,
}
fn course_of(c: &Cx, platform: &str, phases: &[F], animations: &[F], once: bool) -> Read<Course> {
    let mut steps = Vec::new();
    let mut begin = 0.;
    for index in 1..=phases.len() {
        let next = index % phases.len();
        let spec = animations.get(next).filter(|v| truth(Some(v)));
        let timing = spec
            .map(|spec| timing_of(c, platform, Some(spec)))
            .transpose()?
            .map(|run| run.at("timing").clone());
        let length = match (spec, &timing) {
            (Some(spec), Some(timing)) => length_of(platform, spec, timing)?,
            _ => 0.,
        };
        let to = phases.get(next).cloned().unwrap_or(F::Null);
        steps.push(Step {
            to,
            begin,
            length,
            timing,
        });
        begin += length;
    }
    if (begin == 0. || begin.is_nan()) && !once {
        return gap("Phases that follow each other at once have no end");
    }
    Ok(Course {
        steps,
        length: begin,
    })
}

/// Keyframes of a way whose curves each end with their phase.
fn frames_of(first: &F, course: &Course) -> Vec<F> {
    let whole = course.length;
    let mut frames = vec![rec! {"offset" => 0., "value" => first}];
    for step in &course.steps {
        let timing = step.timing.as_ref().unwrap_or(&F::Null);
        let delay = timing.at("delayMs").number().unwrap_or(0.);
        if delay != 0. {
            let value = frames.last().and_then(|frame| frame.field("value"));
            let wait = rec! {"offset" => (step.begin + delay) / whole, "value" => value};
            frames.push(wait);
        }
        if let (Some(last), Some(easing)) = (frames.last_mut(), timing.field("easing")) {
            last.put("easing", easing.clone());
        }
        let end = (step.begin + step.length) / whole;
        frames.push(rec! {"offset" => end, "value" => &step.to});
    }
    frames
}

/// One of the movements that follow each other. Each goes on from the one before it.
enum Movement {
    Still(f64),
    /// A curve leads from the movement under it to the phase.
    Curve {
        to: f64,
        start: f64,
        duration: f64,
        easing: Option<F>,
    },
    /// A spring takes over the place and the speed of the movement under it.
    Spring {
        to: f64,
        start: f64,
        spring: F,
        from: [f64; 2],
    },
}
struct Movements<'a, 'b> {
    c: &'a Cx<'b>,
    all: Vec<Movement>,
}
impl Movements<'_, '_> {
    fn at(&self, index: usize, time: f64) -> Read<f64> {
        let Some(movement) = self.all.get(index) else {
            return gap("startedValues");
        };
        let under = || self.at(index.saturating_sub(1), time);
        match movement {
            Movement::Still(value) => Ok(*value),
            Movement::Curve {
                to,
                start,
                duration,
                easing,
            } => {
                let share = (time - start) * 1000. / duration;
                if share >= 1. {
                    return Ok(*to);
                }
                let from = under()?;
                if share <= 0. {
                    return Ok(from);
                }
                let share = value_of(self.c, easing.as_ref(), share, false)?;
                Ok(from + (to - from) * share)
            }
            Movement::Spring { start, .. } if time < *start => under(),
            Movement::Spring { .. } => self.state(index, time).map(|state| state[0]),
        }
    }
    fn state(&self, index: usize, time: f64) -> Read<[f64; 2]> {
        if let Some(Movement::Spring {
            to,
            start,
            spring,
            from,
        }) = self.all.get(index)
        {
            let [place, speed] = sprung(self.c, spring, *from, time - start)?;
            return Ok([to + place, speed]);
        }
        Ok([self.at(index, time)?, 0.])
    }
    /// The movement that goes on to a phase at the second `begin`.
    fn go(&mut self, step: &Step, begin: f64) -> Read<()> {
        let to = step.to.number().unwrap_or(f64::NAN);
        let movement = match &step.timing {
            None => Movement::Still(to),
            Some(timing) => {
                let delay = timing.at("delayMs").number().unwrap_or(0.);
                let start = begin + delay / 1000.;
                let easing = timing.field("easing");
                if easing.and_then(|e| e.string("kind")) == Some("spring") {
                    let [place, speed] = self.state(self.all.len() - 1, start)?;
                    Movement::Spring {
                        to,
                        start,
                        spring: easing.cloned().unwrap_or(F::Null),
                        from: [place - to, speed],
                    }
                } else {
                    Movement::Curve {
                        to,
                        start,
                        duration: opt_number(timing, "durationMs"),
                        easing: easing.cloned(),
                    }
                }
            }
        };
        self.all.push(movement);
        Ok(())
    }
    fn now(&self, time: f64) -> Read<f64> {
        self.at(self.all.len() - 1, time)
    }
}
fn counted(rows: f64) -> Read<usize> {
    if rows.is_nan() || rows > MAX_ROWS {
        return Err("The movement needs too many samples".into());
    }
    Ok(rows as usize)
}

/// The numbers of each round, a row for each step of time, until two rounds are alike.
fn rounds_of(c: &Cx, first: f64, course: &Course, near: f64) -> Read<Vec<Vec<f64>>> {
    let seconds = course.length / 1000.;
    let count = counted((seconds / STEP).ceil())?.max(1);
    let mut rounds: Vec<Vec<f64>> = Vec::new();
    let mut way = Movements {
        c,
        all: vec![Movement::Still(first)],
    };
    for round in 0..ROUNDS {
        let base = round as f64;
        let mut steps = course.steps.iter().peekable();
        let mut rows = Vec::with_capacity(count + 1);
        for row in 0..=count {
            let time = (base + row as f64 / count as f64) * seconds;
            // The last row of a round is the way as it was before the next one begins.
            while row < count
                && let Some(step) =
                    steps.next_if(|step| base * seconds + step.begin / 1000. <= time + 1e-9)
            {
                way.go(step, base * seconds + step.begin / 1000.)?;
            }
            rows.push(way.now(time)?);
        }
        let alike = rounds.last().is_some_and(|last| {
            let mut both = rows.iter().zip(last);
            both.all(|(value, old)| (value - old).abs() < near)
        });
        rounds.push(rows);
        if alike {
            return Ok(rounds);
        }
    }
    gap("The springs of the phases never begin two rounds alike")
}

/// The way through the phases once, and on until the last spring rests.
fn once_through(c: &Cx, first: f64, course: &Course, near: f64) -> Read<Vec<f64>> {
    let mut way = Movements {
        c,
        all: vec![Movement::Still(first)],
    };
    let mut begins = vec![0.];
    for step in &course.steps {
        let begin = step.begin / 1000.;
        way.go(step, begin)?;
        begins.push(begin);
    }
    let count = counted(((course.length / 1000. + LONGEST) / STEP).ceil())?;
    let mut rows = Vec::with_capacity(count);
    for row in 0..count {
        let time = row as f64 * STEP;
        let index = begins.iter().rposition(|begin| *begin <= time + 1e-9);
        rows.push(way.at(index.unwrap_or_default(), time)?);
    }
    let moving = rows.iter().rposition(|value| (value - first).abs() > near);
    let tail = moving.map_or(0, |index| index + 1);
    let end = tail.max(counted((course.length / 1000. / STEP).ceil())?);
    rows.truncate(end + 1);
    Ok(rows)
}

fn thin(c: &Cx, rows: &[f64], near: f64) -> Read<Vec<F>> {
    let last = rows.len() as f64 - 1.;
    let points = rows.iter().enumerate();
    let points = points.map(|(row, value)| vec![row as f64 / last, *value]);
    let points = points.collect::<Vec<_>>();
    let kept = thinned(c, &points, near)?;
    let frames = kept.into_iter().filter_map(|index| {
        let [offset, value] = points.get(index)?.as_slice() else {
            return None;
        };
        Some(rec! {"offset" => *offset, "value" => *value})
    });
    Ok(frames.collect())
}

/// The timings and keyframes of the value of a view that goes through `phases` with
/// `animations`, one for the way to each phase or null: without end, or `once` for a trigger.
pub(super) fn phase_motion(c: &Cx, platform: &str, fact: &F) -> Read<Vec<(F, Vec<F>)>> {
    let once = truth(fact.field("once"));
    let phases = list_of(fact, "phases")?;
    let [first, ..] = phases else {
        return Ok(vec![]);
    };
    if phases.len() < 2 {
        return Ok(vec![]);
    }
    let course = course_of(c, platform, phases, list_of(fact, "animations")?, once)?;
    let timing = |duration: f64, again: bool| {
        rec! {
            "durationMs" => duration,
            "iterations" => again.then_some("infinite"),
            "fill" => "none",
        }
    };
    let springs = course.steps.iter().any(|step| {
        let easing = step.timing.as_ref().map(|timing| timing.at("easing"));
        easing.and_then(|e| e.string("kind")) == Some("spring")
    });
    if !springs {
        return Ok(if course.length == 0. || course.length.is_nan() {
            vec![]
        } else {
            vec![(timing(course.length, !once), frames_of(first, &course))]
        });
    }
    let numbers = phases.iter().map(F::number).collect::<Option<Vec<_>>>();
    let numbers =
        numbers.or_gap("A spring that the next phase takes over needs values that are numbers")?;
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for value in &numbers {
        (low, high) = (low.min(*value), high.max(*value));
    }
    let near = SEEN * (high - low);
    let start = numbers.first().copied().unwrap_or(f64::NAN);
    if once {
        let rows = once_through(c, start, &course, near)?;
        let duration = (rows.len() as f64 - 1.) * STEP * 1000.;
        return Ok(vec![(timing(duration, false), thin(c, &rows, near)?)]);
    }
    let rounds = rounds_of(c, start, &course, near)?;
    let last = rounds.last().map(Vec::as_slice).unwrap_or_default();
    let again = thin(c, last, near)?;
    // The first rounds begin with springs that rest.
    let before = rounds.get(..rounds.len().saturating_sub(2));
    let before = before.unwrap_or_default();
    if before.is_empty() {
        return Ok(vec![(timing(course.length, true), again)]);
    }
    let duration = before.len() as f64 * course.length;
    let mut rows = Vec::new();
    for round in before {
        let rest = if rows.is_empty() { 0 } else { 1 };
        rows.extend_from_slice(round.get(rest..).unwrap_or_default());
    }
    let later = with(&rec! {"delayMs" => duration}, timing(course.length, true));
    Ok(vec![
        (timing(duration, false), thin(c, &rows, near)?),
        (later, again),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_non_advancing_phase_has_no_sample() {
        for (time, ms) in [(1., f64::from_bits(1)), (1., -1.), (f64::MAX, 1.)] {
            assert!(stepped([2., 0.], time, ms, [100., 1., 1.]).is_none());
        }
    }
    #[test]
    fn a_phase_hands_off_both_place_and_velocity() {
        let end = stepped([2., 0.], 0.01, 10., [100., 1., 1.]);
        assert_eq!(end, Some([1.98, -2.]));
    }
}
