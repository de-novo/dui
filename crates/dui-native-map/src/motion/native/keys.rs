//! Keyframe tracks of SwiftUI, whose keyframes depend on their neighbours: a cubic keyframe takes
//! its speed from both sides, and a spring goes on at the speed it finds. The rules were read
//! from `KeyframeTimeline` (scripts/platforms/uikit-motion-host). Times here are in seconds.
use super::outlines::cubic_segment;
use super::solved::{creeps, resting_after, spring_at};
use super::table::{Known, gap, gap_of};
use super::timing::{Call, curve_of, curved, easing_of, milliseconds};
use super::value::{each, finite, given, named, rec, spelled, without};
use super::{Cx, F, Read};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Move,
    Linear,
    Cubic,
    Spring,
}
struct Step {
    kind: Kind,
    seconds: Option<f64>,
    to: f64,
    start_speed: Option<f64>,
    end_speed: Option<f64>,
    easing: Option<F>,
    spring: F,
}
/// How the keyframe before ended: a speed that some kinds only count when asked for.
struct Last {
    kind: Kind,
    goal: f64,
    seconds: f64,
    speed: Read<f64>,
}
struct Run {
    frames: Vec<F>,
    seconds: f64,
    end: f64,
    speed: Read<f64>,
}

/// The slope of a curve at its start or its end.
fn edge_speed(easing: Option<&F>, end: bool) -> Read<f64> {
    let Some(easing) = easing else { return Ok(1.) };
    if easing.string("kind") != Some("cubicBezier") {
        return gap("keyframeSpeed");
    }
    let points = easing.at("points").items();
    let [x1, y1, x2, y2] =
        [0, 1, 2, 3].map(|i| points.get(i).and_then(F::number).unwrap_or(f64::NAN));
    Ok(slope([x1, y1, x2, y2], end))
}
fn slope([x1, y1, x2, y2]: [f64; 4], end: bool) -> f64 {
    if !end {
        return if x1 == 0. && y1 == 0. { 1. } else { y1 / x1 };
    }
    // `UnitCurve.easeIn` has a defined final speed although its handles meet.
    if [x1, y1, x2, y2] == [0.42, 0., 1., 1.] {
        0.
    } else {
        (1. - y2) / (1. - x2)
    }
}
fn joint(from: f64, to: f64, before: f64, after: f64) -> f64 {
    (to - from) / (before + after)
}
fn steady(speed: f64) -> Read<f64> {
    speed.is_finite().then_some(speed).or_gap("keyframeSpeed")
}
const UNKNOWN: f64 = f64::NAN;

/// The speed at which a cubic keyframe arrives, from what comes after it.
fn arrival(step: &Step, next: Option<&Step>, from: f64) -> Read<f64> {
    if let Some(speed) = step.end_speed {
        return Ok(speed);
    }
    let Some(next) = next.filter(|next| next.kind != Kind::Move) else {
        return Ok(0.);
    };
    if let Some(speed) = next.start_speed {
        return Ok(speed);
    }
    let (length, after) = (
        step.seconds.unwrap_or(UNKNOWN),
        next.seconds.unwrap_or(UNKNOWN),
    );
    if next.kind == Kind::Linear {
        return Ok((next.to - step.to) / after * edge_speed(next.easing.as_ref(), false)?);
    }
    // A spring counts as long as the keyframe before it, whatever its own length.
    let after = if next.kind == Kind::Spring {
        length
    } else {
        after
    };
    Ok(joint(from, next.to, length, after))
}

/// The speed at which a cubic keyframe starts. After another cubic it is that between the
/// two, even if the one before was told to arrive at another. It counts from the `goal` before
/// them, which a spring that was cut short did not reach.
fn departure(step: &Step, last: &Last) -> Read<f64> {
    if let Some(speed) = step.start_speed {
        return Ok(speed);
    }
    if last.kind == Kind::Cubic {
        return Ok(joint(
            last.goal,
            step.to,
            last.seconds,
            step.seconds.unwrap_or(UNKNOWN),
        ));
    }
    last.speed.clone()
}

fn moves(from: f64) -> Run {
    Run {
        frames: vec![rec! {"at" => 0., "value" => from}],
        seconds: 0.,
        end: from,
        speed: Ok(0.),
    }
}
fn linear(step: &Step, from: f64) -> Run {
    let seconds = step.seconds.unwrap_or(UNKNOWN);
    Run {
        frames: vec![rec! {"at" => 0., "value" => from, "easing" => step.easing.clone()}],
        seconds,
        end: step.to,
        speed: edge_speed(step.easing.as_ref(), true)
            .map(|speed| (step.to - from) / seconds * speed),
    }
}
fn cubic(c: &Cx, step: &Step, next: Option<&Step>, last: &Last, from: f64) -> Read<Run> {
    let seconds = step.seconds.unwrap_or(UNKNOWN);
    let (start, end) = (departure(step, last)?, arrival(step, next, from)?);
    let (start, end) = (steady(start)?, steady(end)?);
    let segment = cubic_segment(
        c,
        &rec! {"offset" => 0., "value" => from},
        &rec! {"offset" => 1., "value" => step.to},
        [start * seconds, end * seconds],
    )?;
    let frames = segment
        .iter()
        .map(|frame| {
            let at = frame.at("offset").number().unwrap_or(UNKNOWN) * seconds;
            rec! {"at" => at, "value" => frame.field("value"), "easing" => frame.field("easing")}
        })
        .collect();
    Ok(Run {
        frames,
        seconds,
        end: step.to,
        speed: Ok(end),
    })
}
fn spring(c: &Cx, step: &Step, last: &Last, from: f64) -> Read<Run> {
    let way = step.to - from;
    let speed = steady(step.start_speed.map_or_else(|| last.speed.clone(), Ok)?)?;
    let seconds = step
        .seconds
        .map_or_else(|| resting_after(c, &step.spring, way, speed), Ok)?;
    if way == 0. && speed != 0. {
        return gap("A spring that leaves its goal and comes back has no form in the model");
    }
    let mut easing = without(&step.spring, &["stepMs"]);
    if speed != 0. {
        easing.put("velocity", F::numeric(speed / way));
    }
    let [place, arrives] = spring_at(c, &step.spring, -way, speed, seconds)?;
    let frames = if way == 0. {
        vec![rec! {"at" => 0., "value" => from}]
    } else {
        vec![
            rec! {"at" => 0., "value" => from, "easing" => easing},
            rec! {"at" => seconds, "value" => step.to},
        ]
    };
    // `Spring.velocity` counts the way as a speed where the spring creeps, and the next keyframe
    // starts from its answer.
    let speed = creeps(c, &step.spring).map(|creeps| arrives + if creeps { way } else { 0. });
    Ok(Run {
        frames,
        seconds,
        end: step.to + place,
        speed,
    })
}

/// A keyframe of the source as a step: its kind, its value `to`, its length in seconds and
/// what the source says of its speeds.
fn step_of(c: &Cx, call: &Call, row: &F) -> Read<Step> {
    let (platform, rule) = (call.platform, call.rule);
    let known = rule
        .at("steps")
        .field(&spelled(row.field("type")))
        .filter(|v| *v != &F::Null);
    let Some(known) = known else {
        return gap_of("The keyframe kind is not known", row.field("type"));
    };
    let kind = match known.string("kind") {
        Some("move") => Kind::Move,
        Some("linear") => Kind::Linear,
        Some("spring") => Kind::Spring,
        _ => Kind::Cubic,
    };
    let args = row.at("arguments");
    let read = |key: &str| named(args, rule.at(key));
    let length = read("duration");
    if length.is_none() && !matches!(kind, Kind::Move | Kind::Spring) {
        return gap("noDuration");
    }
    let seconds = length
        .map(|length| {
            milliseconds(
                platform,
                Some(length),
                rule.field("unit"),
                call.name("duration"),
            )
        })
        .transpose()?
        .map(|ms| ms / 1000.);
    let speed = |key: &str| read(key).map(|v| v.number().unwrap_or(UNKNOWN));
    let mut step = Step {
        kind,
        seconds,
        to: finite(read("value")).unwrap_or(UNKNOWN),
        start_speed: speed("startSpeed"),
        end_speed: speed("endSpeed"),
        easing: None,
        spring: F::Null,
    };
    let written = |key: &str| read(key).filter(|v| *v != &F::Null);
    match kind {
        Kind::Spring => {
            let own = rec! {"type" => known.field("spring")};
            let spec = written("spring").unwrap_or(&own);
            step.spring = easing_of(c, platform, Some(spec))?.unwrap_or(F::Null);
        }
        Kind::Linear => {
            let curve = written("easing").or_else(|| known.field("curve"));
            step.easing = curved(curve_of(platform, curve)?);
        }
        Kind::Move | Kind::Cubic => {}
    }
    Ok(step)
}

/// The keyframes of a track from its first value.
pub(super) fn track_frames(c: &Cx, call: &Call, list: &[F]) -> Read<F> {
    let steps = each(list, |row| step_of(c, call, row))?;
    let initial = finite(call.value("initial")).unwrap_or(UNKNOWN);
    if initial.is_nan() || steps.iter().any(|step| step.to.is_nan()) {
        return gap("trackValues");
    }
    let (mut time, mut from) = (0., initial);
    let mut last = Last {
        kind: Kind::Move,
        goal: initial,
        seconds: 0.,
        speed: Ok(0.),
    };
    let mut frames = Vec::new();
    for (index, step) in steps.iter().enumerate() {
        if step.kind != Kind::Move && step.seconds == Some(0.) {
            return gap("noDuration");
        }
        // A move shows the value before it until its own takes over.
        let run = match step.kind {
            Kind::Move => Run {
                end: step.to,
                ..moves(from)
            },
            Kind::Linear => linear(step, from),
            Kind::Cubic => cubic(c, step, steps.get(index + 1), &last, from)?,
            Kind::Spring => spring(c, step, &last, from)?,
        };
        frames.extend(run.frames.into_iter().map(|mut frame| {
            let at = frame.at("at").number().unwrap_or(UNKNOWN);
            frame.put("at", F::numeric(time + at));
            frame
        }));
        let before = index.checked_sub(1).and_then(|i| steps.get(i));
        last = Last {
            kind: step.kind,
            goal: before.map_or(initial, |step| step.to),
            seconds: run.seconds,
            speed: run.speed,
        };
        time += run.seconds;
        from = run.end;
    }
    frames.push(rec! {"at" => time, "value" => from});
    if time == 0. || !time.is_finite() {
        return gap("noDuration");
    }
    let frames = frames
        .iter()
        .map(|frame| {
            let at = frame.at("at").number().unwrap_or(UNKNOWN);
            rec! {
                "offset" => (at / time).min(1.),
                "value" => frame.field("value"),
                "easing" => given(frame, "easing"),
            }
        })
        .collect::<Vec<_>>();
    Ok(rec! {"timing" => rec!{"durationMs" => time * 1000.}, "frames" => frames})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neighbours_give_a_keyframe_its_speeds() {
        assert_eq!(slope([0.42, 0., 1., 1.], true), 0.);
        assert!(slope([0.3, 0., 1., 1.], true).is_nan());
        assert_eq!(slope([0., 0., 1., 1.], false), 1.);
        assert_eq!(joint(1., 7., 1., 2.), 2.);
    }
}
