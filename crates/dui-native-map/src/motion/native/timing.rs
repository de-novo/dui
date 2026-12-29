//! Animation specs of the platforms as the `timing` of a model animation (source model §9).
//! A result has `timing` and maybe `frames`: the values and curves a spec writes between the
//! two ends.
use super::table::{
    FINAL, Known, arguments_from, gap, gap_at, gap_of, list_of, number_of, plain_reply, prep,
    rule_of, solver_values,
};
use super::value::{
    each, given, is, is_node, is_record, named, plain, rec, spelled, tail, truth, with, without,
};
use super::{Cx, F, Read, keys, layers, running};
use crate::motion::{curves, prepare, solvers::Solver, solvers::sample, timing};

pub(super) fn curve_of(platform: &str, value: Option<&F>) -> Read<F> {
    curves::read(platform, &plain(value.cloned().unwrap_or(F::Null)), 0)
}
pub(super) fn flipped(easing: F) -> F {
    curves::flipped(easing)
}
/// A curve of the model, which leaves out the straight line.
pub(super) fn curved(easing: F) -> Option<F> {
    (easing.string("kind") != Some("linear")).then_some(easing)
}
pub(super) fn milliseconds(
    platform: &str,
    value: Option<&F>,
    unit: Option<&F>,
    what: &str,
) -> Read<f64> {
    let value = match value.and_then(F::number) {
        Some(n) if n == f64::INFINITY => Some(F::Text("infinite".into())),
        Some(n) if !n.is_finite() => None,
        _ => value.cloned(),
    };
    timing::milliseconds(
        platform,
        &plain(rec! {"value" => value, "unit" => unit, "what" => what}),
    )
}

/// What every kind of spec reads from: the rule and its arguments.
pub(super) struct Call<'a> {
    pub platform: &'a str,
    pub rule: &'a F,
    pub values: &'a F,
}
impl<'a> Call<'a> {
    /// The argument that the rule names under `key`.
    pub fn value(&self, key: &str) -> Option<&'a F> {
        named(self.values, self.rule.at(key))
    }
    pub fn name(&self, key: &str) -> &'a str {
        self.rule.string(key).unwrap_or_default()
    }
    pub fn number(&self, key: &str) -> Read<f64> {
        number_of(self.platform, self.value(key), self.name(key))
    }
    fn time(&self, key: &str) -> Read<Option<f64>> {
        let Some(value) = self.value(key) else {
            return Ok(None);
        };
        milliseconds(
            self.platform,
            Some(value),
            self.rule.field("unit"),
            self.name(key),
        )
        .map(Some)
    }
    fn delay(&self) -> Read<Option<f64>> {
        Ok(self.time("delay")?.filter(|ms| *ms != 0.))
    }
    fn curve(&self, key: &str) -> Read<Option<F>> {
        curve_of(self.platform, self.value(key)).map(curved)
    }
}

fn unit_ms(rule: &F) -> Option<f64> {
    match rule.string("unit") {
        Some("ms") => Some(1.),
        Some("s") => Some(1000.),
        _ => None,
    }
}
fn repeat_count(count: f64) -> F {
    if count == f64::INFINITY {
        F::Text("infinite".into())
    } else {
        F::numeric(count)
    }
}

fn faster(run: &F, speed: f64) -> Read<F> {
    let frames = run.field("frames").map(F::items);
    let reply = timing::faster(&plain(rec! {
        "timing" => run.field("timing"),
        "speed" => speed.is_finite().then_some(speed),
        "curves" => frames.map(|rows| {
            rows.iter().map(|row| row.at("easing").clone()).collect::<Vec<_>>()
        }),
    }))
    .map(plain_reply)?;
    let frames = frames.map(|rows| {
        rows.iter()
            .zip(reply.at("curves").items())
            .map(|(row, curve)| {
                let mut row = row.clone();
                row.assign("easing", Some(curve).filter(|c| *c != &F::Null));
                row
            })
            .collect::<Vec<_>>()
    });
    Ok(rec! {"timing" => reply.field("timing"), "frames" => frames})
}

struct Again {
    alternate: bool,
    mirrored: bool,
    reversed_delay: bool,
}
fn repeated(run: &F, count: f64, how: Again) -> Read<F> {
    let clock = timing::repeated(&plain(rec! {
        "timing" => run.field("timing"),
        "count" => repeat_count(count),
        "alternate" => how.alternate,
        "mirrored" => how.mirrored,
        "reversedDelay" => how.reversed_delay,
        "frames" => run.has("frames"),
    }))
    .map(plain_reply)?;
    Ok(rec! {"timing" => clock, "frames" => run.field("frames")})
}

/// Compose, Android and Flutter name the mode; SwiftUI, UIKit and XAML have a switch.
fn alternates(call: &Call) -> Read<bool> {
    if truth(call.value("alternate")) {
        return Ok(true);
    }
    let Some(mode) = call.value("mode") else {
        return Ok(false);
    };
    let mode = spelled(Some(mode));
    Ok(crate::motion::table(call.platform)?
        .at("reverse")
        .items()
        .iter()
        .any(|name| name.text() == Some(&mode)))
}

/// The number of times the way is run: Android counts the repeats after the first, and in
/// XAML the way there and back is one.
fn legs(call: &Call, alternate: bool, duration: f64) -> Read<f64> {
    let value = call.value("count");
    let unit = call.rule.field("unit");
    if unit.and_then(F::text) == Some("timeSpan")
        && value.and_then(F::text).is_some_and(|s| s.contains(':'))
    {
        return Ok(milliseconds(call.platform, value, unit, call.name("count"))? / duration);
    }
    let endless = F::Text("infinite".into());
    let value = if value.and_then(F::number) == Some(-1.) {
        Some(&endless)
    } else {
        value
    };
    let count = number_of(call.platform, value, call.name("count"))?;
    Ok(match call.rule.string("counting") {
        Some("again") => count + 1.,
        Some("cycles") if alternate => count * 2.,
        _ => count,
    })
}

/// UIKit lists the curve and the repeat switches in one option set.
fn options_of(call: &Call) -> Read<F> {
    let list = listed(call.value("easing"))
        .into_iter()
        .map(|option| {
            let name = spelled(option);
            name.strip_prefix('.').unwrap_or(&name).to_owned()
        })
        .collect::<Vec<_>>();
    prep(
        prepare::Action::TimingOptions,
        rec! {"list" => list, "flags" => call.rule.field("flags"), "platform" => call.platform},
    )
}
/// One value or a list of them, as a list.
pub(super) fn listed(value: Option<&F>) -> Vec<Option<&F>> {
    if let Some(F::List(items)) = value {
        items.iter().map(Some).collect()
    } else {
        vec![value]
    }
}

pub(super) fn settling(c: &Cx, seconds: f64, ratio: f64) -> Read<F> {
    c.math.solve(
        Solver::Settle,
        rec! {"seconds" => seconds, "ratio" => ratio},
    )
}
pub(super) fn spring_of(c: &Cx, platform: &str, rule: &F, values: &F, seconds: f64) -> Read<F> {
    c.math.solve(
        Solver::Spring,
        rec! {
            "platform" => platform,
            "rule" => rule,
            "values" => solver_values(rule, values),
            "seconds" => seconds,
        },
    )
}

/// A property animator takes a spring in place of a curve. One with only a damping ratio
/// fits the animator's duration; any other keeps the length of its own.
fn animator_spring(c: &Cx, call: &Call, duration: f64) -> Read<Option<F>> {
    let Some(name) = call.rule.string("spring") else {
        return Ok(None);
    };
    let written = call.value("easing").filter(|v| is_node(Some(v)));
    let ratio = given(call.values, name)
        .or_else(|| written?.at("arguments").field(name))
        .or_else(|| call.values.field(name));
    if let Some(ratio) = ratio {
        let ratio = number_of(call.platform, Some(ratio), name)?;
        let spring = settling(c, duration / 1000., ratio)?;
        return Ok(Some(with(&rec! {"kind" => "spring"}, spring)));
    }
    let Some(written) = written else {
        return Ok(None);
    };
    let kind = rule_of(
        call.platform,
        "timings",
        written.string("type").unwrap_or_default(),
    )?;
    if kind.as_ref().and_then(|r| r.string("kind")) != Some("spring") {
        return Ok(None);
    }
    easing_of(c, call.platform, Some(written))
}
/// The easing of the timing of a spec.
pub(super) fn easing_of(c: &Cx, platform: &str, spec: Option<&F>) -> Read<Option<F>> {
    Ok(timing_of(c, platform, spec)?
        .at("timing")
        .field("easing")
        .cloned())
}

fn tween(c: &Cx, call: &Call) -> Read<F> {
    let (delay, duration) = (call.delay()?, call.time("duration")?);
    let duration = duration.or_gap("noDuration")?;
    if let Some(spring) = animator_spring(c, call, duration)? {
        return Ok(rec! {"timing" => rec!{"delayMs" => delay, "easing" => spring}});
    }
    let options = truth(call.rule.field("flags"))
        .then(|| options_of(call))
        .transpose()?;
    let written = if let Some(options) = &options {
        given(options, "curve").or_else(|| call.rule.at("defaults").field(call.name("easing")))
    } else {
        call.value("points")
            .filter(|v| *v != &F::Null)
            .or_else(|| call.value("easing"))
    };
    // A curve of the keyboard is a spring with a length of its own, whatever the application says.
    if let (Some(_), Some(name)) = (&options, written.and_then(F::text)) {
        let curve = rule_of(call.platform, "curves", name)?;
        if let Some(whole) = curve.as_ref().and_then(|r| given(r, "timing")) {
            let mut timing = timing_of(c, call.platform, Some(whole))?
                .at("timing")
                .clone();
            timing.assign("delayMs", delay.map(F::numeric).as_ref());
            return Ok(rec! {"timing" => timing});
        }
    }
    let easing = written
        .map(|curve| curve_of(call.platform, Some(curve)))
        .transpose()?
        .and_then(curved);
    let mut timing = rec! {"durationMs" => duration, "easing" => easing};
    if let Some(fill) = given(call.rule, "fill") {
        let on = |side: &str| {
            named(call.values, fill.at(side))
                .is_some_and(|v| v == &F::Bool(true) || v.text() == Some("true"))
        };
        let mode = match (on("after"), on("before")) {
            (true, true) => Some("both"),
            (true, false) => Some("forwards"),
            (false, true) => Some("backwards"),
            (false, false) => None,
        };
        timing.assign("fill", mode.map(|m| F::Text(m.into())).as_ref());
    }
    if truth(call.value("paused")) {
        timing.put("paused", F::Bool(true));
    }
    let alternate = match &options {
        Some(options) => truth(options.field("alternate")),
        None => alternates(call)?,
    };
    let count = match &options {
        Some(options) if truth(options.field("repeat")) => f64::INFINITY,
        Some(_) => 1.,
        None if call.rule.has("count") => legs(call, alternate, duration)?,
        None => 1.,
    };
    if count != 1. {
        let how = Again {
            alternate,
            mirrored: truth(call.rule.field("mirrored")),
            reversed_delay: false,
        };
        timing = repeated(&rec! {"timing" => timing}, count, how)?
            .at("timing")
            .clone();
    }
    let delay = rec! {"delayMs" => delay};
    // The delay stands before the repetition, whose clock has none of its own.
    Ok(rec! {"timing" => with(&delay, timing)})
}

fn spring(c: &Cx, call: &Call) -> Read<F> {
    let delay = call.delay()?;
    let seconds = unit_ms(call.rule).unwrap_or(1000.) / 1000.;
    let Some(inner) = call.value("nested") else {
        let easing = spring_of(c, call.platform, call.rule, call.values, seconds)?;
        return Ok(rec! {"timing" => rec!{"delayMs" => delay, "easing" => easing}});
    };
    // A `Spring` value has only the constants; how it moves is up to the animation.
    let inner = easing_of(c, call.platform, Some(inner))?.unwrap_or(F::Null);
    let velocity = call.value("velocity").filter(|v| truth(Some(v)));
    let easing = rec! {
        "kind" => "spring",
        "mass" => inner.field("mass"),
        "stiffness" => inner.field("stiffness"),
        "damping" => inner.field("damping"),
        "velocity" => velocity,
    };
    let easing = with(&easing, call.rule.at("fixed").clone());
    Ok(rec! {"timing" => rec!{"easing" => easing}})
}

fn keyframes(call: &Call) -> Read<F> {
    let easing = if call.rule.has("easing") {
        call.curve("easing")?
    } else {
        None
    };
    let (delay, duration) = (call.delay()?, call.time("duration")?);
    let frames = frames_of(
        call.platform,
        call.value("frames"),
        call.rule.string("framesUnit") == Some("spans"),
        duration,
    )?;
    Ok(rec! {
        "timing" => rec!{"delayMs" => delay, "durationMs" => duration, "easing" => easing},
        "frames" => frames,
        "smooth" => call.rule.field("smooth"),
    })
}

/// The values between the two ends. `ms` frames stand at a time, `spans` take a part of the
/// duration, and an `atFraction` is a share of it.
fn frames_of(platform: &str, list: Option<&F>, spans: bool, duration: Option<f64>) -> Read<Vec<F>> {
    let Some(F::List(list)) = list else {
        return gap("The keyframes are not known");
    };
    let easings = each(list, |row| {
        Ok(row
            .field("using")
            .map(|curve| curve_of(platform, Some(curve)))
            .transpose()?
            .and_then(curved))
    })?;
    let frames = list
        .iter()
        .map(|row| {
            rec! {
                "at" => row.field("at"),
                "atFraction" => row.field("atFraction"),
                "relativeStartTime" => row.field("relativeStartTime"),
                "relativeDuration" => row.field("relativeDuration"),
            }
        })
        .collect::<Vec<_>>();
    let offsets = prep(
        prepare::Action::Offsets,
        rec! {"frames" => frames, "spans" => spans, "durationMs" => duration},
    )?;
    Ok(offsets
        .items()
        .iter()
        .map(|plan| {
            let offset = plan.field("offset");
            if truth(plan.field("previous")) {
                return rec! {"offset" => offset, "previous" => plan.field("previous")};
            }
            let index = plan.at("index").number().unwrap_or_default() as usize;
            rec! {
                "offset" => offset,
                "value" => list.get(index).and_then(|row| row.field("value")),
                "easing" => easings.get(index).cloned().flatten().filter(|_| !spans),
            }
        })
        .collect())
}

fn samples(c: &Cx, call: &Call) -> Read<F> {
    let samples = list_of(call.values, call.name("samples"))?
        .iter()
        .map(|pair| {
            let at = |i: usize| pair.items().get(i).cloned().unwrap_or(F::Null);
            [at(0), at(1)]
        })
        .collect::<Vec<_>>();
    c.math.sample(
        sample::Action::Samples,
        rec! {"platform" => call.platform, "samples" => samples, "unit" => unit_ms(call.rule)},
    )
}
fn friction(call: &Call) -> F {
    rec! {
        "platform" => call.platform,
        "rule" => call.rule,
        "values" => solver_values(call.rule, call.values),
        "steady" => truth(call.value("steady")),
    }
}
fn fling(c: &Cx, call: &Call) -> Read<F> {
    let curve = curve_of(call.platform, call.rule.field("easing"))?;
    let run = c
        .math
        .solve(Solver::Fling, without(&friction(call), &["steady"]))?;
    let mut timing = run.at("timing").clone();
    if truth(run.field("moving")) {
        timing.put("easing", curve);
    }
    Ok(rec! {"timing" => timing, "distance" => run.field("distance")})
}

/// Keyframes that each say how long they take.
fn segments(c: &Cx, call: &Call) -> Read<F> {
    let list = list_of(call.values, call.name("segments"))?;
    let types = call.rule.at("types");
    let kind = |row: &F| types.field(&spelled(row.field("type")));
    if truth(call.rule.field("steps")) && list.iter().any(|row| kind(row).is_none()) {
        return keys::track_frames(c, call, list);
    }
    let mut lengths = Vec::new();
    let mut steps = Vec::new();
    for row in list {
        let args = row.at("arguments");
        let curve = kind(row);
        let Some(curve) = curve.filter(|v| *v != &F::Null) else {
            return gap_of("The keyframe kind is not known", row.field("type"));
        };
        if let Some(open) = curve.string("open") {
            return gap_of(open, row.field("type"));
        }
        let jump = curve.text() == Some("jump");
        lengths.push(if jump {
            0.
        } else {
            milliseconds(
                call.platform,
                named(args, call.rule.at("duration")),
                call.rule.field("unit"),
                call.name("duration"),
            )?
        });
        let easing = if jump {
            None
        } else {
            let written = named(args, call.rule.at("easing")).filter(|v| *v != &F::Null);
            curved(curve_of(call.platform, Some(written.unwrap_or(curve)))?)
        };
        steps.push((named(args, call.rule.at("value")), easing));
    }
    let clock = prep(prepare::Action::Durations, F::List(numbers(&lengths)))?;
    let mut frames = vec![rec! {"offset" => 0.}];
    for (index, (value, easing)) in steps.into_iter().enumerate() {
        if let (Some(easing), Some(last)) = (easing, frames.last_mut()) {
            last.put("easing", easing);
        }
        frames
            .push(rec! {"offset" => clock.at("offsets").items().get(index + 1), "value" => value});
    }
    Ok(rec! {"timing" => rec!{"durationMs" => clock.field("total")}, "frames" => frames})
}
fn numbers(values: &[f64]) -> Vec<F> {
    values.iter().map(|n| F::numeric(*n)).collect()
}

/// Tweens one after another, each with a share of the duration by its weight.
fn weights(call: &Call) -> Read<F> {
    let (delay, duration) = (call.delay()?, call.time("duration")?);
    let easing = call.curve("easing")?;
    let items = list_of(call.values, call.name("items"))?;
    let lengths = items
        .iter()
        .map(|item| item.at("weight").clone())
        .collect::<Vec<_>>();
    let clock = prep(prepare::Action::Durations, F::List(lengths))?;
    let offsets = clock.at("offsets").items();
    let mut frames = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let tween = item.at("tween");
        if !is_record(tween) {
            return gap_at("A motion value is not known", "tween");
        }
        let begin = tween.field("begin");
        let linear = F::Text("linear".into());
        let curve = curve_of(call.platform, Some(tween.field("curve").unwrap_or(&linear)))?;
        frames.push(rec! {"offset" => offsets.get(i), "value" => begin, "easing" => curved(curve)});
        frames.push(rec! {
            "offset" => offsets.get(i + 1),
            "value" => tween.field("end").or(begin),
        });
    }
    Ok(rec! {
        "timing" => rec!{"delayMs" => delay, "durationMs" => duration, "easing" => easing},
        "frames" => frames,
    })
}

/// Core Animation: a layer's own clock with a begin time, a speed and a repeat count that
/// counts the way there and back as one.
fn layer(c: &Cx, call: &Call) -> Read<F> {
    let (rule, values) = (call.rule, call.values);
    let number = |name: &str| number_of(call.platform, values.field(name), name);
    let (begin, offset) = (number("beginTime")?, number("timeOffset")?);
    if begin != 0. && offset != 0. {
        return gap("beginOffset");
    }
    let duration = call.time("duration")?;
    let spring = given(rule, "spring")
        .map(|spring| spring_of(c, call.platform, spring, values, 1.))
        .transpose()?;
    let along = call.value("along").filter(|v| truth(Some(v)));
    let layer = if rule.has("values") && along.is_none() {
        layers::layer_frames(call.platform, rule, values)?
    } else {
        rec! {}
    };
    let frames = layer.field("frames");
    let easing = if spring.is_some() {
        spring
    } else if (frames.is_some() || along.is_some()) && !values.has("timingFunction") {
        None
    } else {
        call.curve("easing")?
    };
    let alternate = is(values.field("autoreverses"), true);
    let repeat = number("repeatDuration")?;
    let written = if repeat != 0. {
        0.
    } else {
        number("repeatCount")?
    };
    let count = if repeat != 0. {
        let whole = duration.unwrap_or(f64::NAN) * if alternate { 2. } else { 1. };
        repeat * 1000. / whole
    } else if written == 0. {
        1.
    } else {
        written
    };
    let mut run = rec! {
        "timing" => rec!{"durationMs" => duration, "easing" => easing},
        "frames" => frames,
    };
    if count != 1. || alternate {
        let how = Again {
            alternate,
            mirrored: false,
            reversed_delay: false,
        };
        run = repeated(&run, count * if alternate { 2. } else { 1. }, how)?;
    }
    let speed = number("speed")?;
    let run = faster(&run, speed)?;
    let mode = spelled(values.field("fillMode"));
    let mode = tail(&mode);
    let fill = match mode {
        "removed" => "none",
        "forwards" | "backwards" | "both" => mode,
        _ => return gap_at("The fill mode is not known", mode),
    };
    let delay = begin * 1000. - offset * 1000. / speed;
    let mut timing = run.at("timing").clone();
    timing.assign(
        "delayMs",
        (delay != 0. && !delay.is_nan())
            .then(|| F::numeric(delay))
            .as_ref(),
    );
    timing.put("fill", F::Text(fill.into()));
    let along = along
        .map(|path| {
            if truth(call.value("curves")) {
                return gap("A curve for each part of a path has no form in the model");
            }
            Ok(rec! {
                "path" => path,
                "times" => call.value("times"),
                "paced" => spelled(call.value("mode")).ends_with("aced"),
                "rotationMode" => call.value("rotation"),
            })
        })
        .transpose()?;
    Ok(rec! {
        "timing" => timing,
        "frames" => run.field("frames"),
        "makes" => call.value("makes"),
        "smooth" => layer.field("smooth"),
        "additive" => is(call.value("additive"), true),
        "cumulative" => is(call.value("cumulative"), true),
        "along" => along,
    })
}

fn repeat(c: &Cx, call: &Call) -> Read<F> {
    let alternate = alternates(call)?;
    let inner = timing_of(c, call.platform, call.value("of"))?;
    let offset = call.value("offset");
    let shift = offset
        .and_then(|v| v.at("offsetMillis").number())
        .unwrap_or_default();
    let how = Again {
        alternate,
        mirrored: truth(inner.field("mirrored")),
        reversed_delay: truth(call.rule.field("reversedDelay")),
    };
    let mut again = repeated(&inner, legs(call, alternate, f64::NAN)?, how)?;
    if shift != 0. {
        let forward = offset
            .and_then(|v| v.string("offsetType"))
            .is_some_and(|kind| kind.ends_with("FastForward"));
        let mut timing = again.at("timing").clone();
        timing.put("delayMs", F::numeric(if forward { -shift } else { shift }));
        again.put("timing", timing);
    }
    Ok(again)
}
fn delay(c: &Cx, call: &Call) -> Read<F> {
    let mut inner = timing_of(c, call.platform, call.value("of"))?;
    let wait = milliseconds(
        call.platform,
        call.value("by"),
        call.rule.field("unit"),
        call.name("by"),
    )?;
    let mut timing = inner.at("timing").clone();
    let before = timing.at("delayMs").number().unwrap_or_default();
    timing.put("delayMs", F::numeric(before + wait));
    inner.put("timing", timing);
    Ok(inner)
}
fn speed(c: &Cx, call: &Call) -> Read<F> {
    let inner = timing_of(c, call.platform, call.value("of"))?;
    let run = faster(&inner, call.number("by")?)?;
    Ok(with(&inner, run))
}

/// The timing of the way back. A controller that runs backwards reads its curve from the end
/// to the start, so the way from the end is the curve turned around.
fn timing_back(c: &Cx, platform: &str, spec: &F, rule: &F) -> Read<F> {
    let values = arguments_from(rule, spec)?;
    let back = rule.at("back");
    let either = |key: &str| {
        named(&values, back.at(key))
            .filter(|v| *v != &F::Null)
            .or_else(|| named(&values, rule.at(key)))
    };
    let mut way = rec! {rule.string("duration").unwrap_or_default() => either("duration")};
    way.put(
        rule.string("easing").unwrap_or_default(),
        F::Text("linear".into()),
    );
    let straight = rec! {"type" => spec.field("type"), "arguments" => way};
    let mut timing = timing_of(c, platform, Some(&straight))?
        .at("timing")
        .clone();
    let easing = curved(flipped(curve_of(platform, either("easing"))?));
    timing.assign("easing", easing.as_ref());
    Ok(rec! {"timing" => timing})
}

/// The timing of a change in the direction it runs.
pub(super) fn change_timing(
    c: &Cx,
    platform: &str,
    spec: Option<&F>,
    backwards: Option<bool>,
) -> Read<F> {
    if let Some(spec) = spec
        && let Some(name) = spec.string("type")
        && let Some(rule) = rule_of(platform, "timings", name)?
        && truth(rule.field("back"))
        && backwards.or_gap("direction")?
    {
        return timing_back(c, platform, spec, &rule);
    }
    timing_of(c, platform, spec)
}

/// The timing of a spec: a name such as `default`, or a call with its arguments.
pub(super) fn timing_of(c: &Cx, platform: &str, spec: Option<&F>) -> Read<F> {
    if let Some(open) = spec.and_then(|s| s.string("open")) {
        return gap(open);
    }
    let name = spec
        .and_then(|s| s.string("type").or_else(|| s.text()))
        .or_gap("The animation is not known")?;
    let rule = rule_of(platform, "timings", name.strip_prefix('.').unwrap_or(name))?
        .or_gap_at("The animation is not known", name)?;
    if let Some(open) = rule.string("open") {
        return gap_at(open, name);
    }
    let values = arguments_from(&rule, spec.unwrap_or(&F::Null))?;
    let call = Call {
        platform,
        rule: &rule,
        values: &values,
    };
    let mut result = match rule.string("kind").unwrap_or_default() {
        "tween" => tween(c, &call),
        "spring" => spring(c, &call),
        "keyframes" => keyframes(&call),
        "running" => running::animator(c, &call, tween(c, &call)?.at("timing").clone()),
        "driven" => running::driven(c, &call),
        "beside" => running::beside(c, &call),
        "still" => running::still(&call),
        "zoomed" => {
            let easing = curve_of(platform, rule.field("easing"))?;
            running::zoom(c, &call, easing)
        }
        "samples" => samples(c, &call),
        "decay" => c.math.solve(Solver::Decay, friction(&call)),
        "fling" => fling(c, &call),
        "segments" => segments(c, &call),
        "weights" => weights(&call),
        "repeat" => repeat(c, &call),
        "delay" => delay(c, &call),
        "speed" => speed(c, &call),
        "layer" => layer(c, &call),
        kind => gap_at(FINAL, kind),
    }?;
    if truth(rule.field("mirrored")) {
        result.put("mirrored", F::Bool(true));
    }
    if rule.has("path") {
        result.assign("path", call.value("path"));
    }
    Ok(result)
}
