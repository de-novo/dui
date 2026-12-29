//! Values that the application starts, snaps, stops or seeks, and transitions that it drives by
//! changing a state (source model §9). The call and its arguments are in the source; what surrounds
//! it comes with the fact: `values` has the value before the call and the one it goes to (the two
//! states of a transition, the anchors of a draggable box, the offsets of a drawer), `startsAfterMs`
//! says when the application calls, `stopsAfterMs` when it stops the animation that `running` starts,
//! and `velocity` how fast the value moves when it starts, in its own units per second. The
//! `starts` table of rules/input/motion.v1.json says what each call does. Measured with
//! scripts/platforms/compose-host/src/main/kotlin/Started.kt.
use super::flings::{anchored_fling, decays_to, snap_fling};
use super::release::ballistic;
use super::solved::{momentum, opt_number};
use super::table::{Known, gap, gap_of, number_of, rule_of};
use super::timing::timing_of;
use super::tracks::tracks_of;
use super::value::{coerced, given, joins, named, rec, spelled, truth, way, with, without};
use super::visual::missing;
use super::{Cx, F, Read};
use crate::motion::solvers::Solver;

#[derive(Clone, Copy)]
struct Call<'a> {
    platform: &'a str,
    fact: &'a F,
    rule: &'a F,
}
impl<'a> Call<'a> {
    fn number(&self, value: Option<&F>, name: &str) -> Read<f64> {
        number_of(self.platform, value, name)
    }
    fn argument(&self, key: &str) -> Option<&'a F> {
        named(self.fact.at("arguments"), self.rule.at(key))
    }
    fn name(&self) -> Option<&'a F> {
        self.fact.field("call")
    }
    /// The ends of the change, which only the application has.
    fn ends(&self) -> Read<[f64; 2]> {
        let values = self.fact.at("values");
        let from = values.field("from").or_gap("startedValues")?;
        let to = values.field("to").or_gap("startedValues")?;
        Ok([
            self.number(Some(from), "from")?,
            self.number(Some(to), "to")?,
        ])
    }
    /// The spec that moves the value: an argument of the call, the spec of the animation that the
    /// call drives, or the call's own default.
    fn spec(&self) -> Read<F> {
        let written = self.argument("spec").filter(|v| *v != &F::Null);
        let spec = written
            .or_else(|| given(self.fact, "spec"))
            .or_else(|| given(self.rule, "default"));
        let Some(spec) = spec else {
            return gap_of(
                "The call needs an animation spec, which the source does not give",
                self.name(),
            );
        };
        Ok(if spec.text().is_some() {
            rec! {"type" => spec}
        } else {
            spec.clone()
        })
    }
    fn run(&self, timing: F, [from, to]: [f64; 2]) -> F {
        let property = self.fact.field("input");
        rec! {"timing" => timing, "property" => property, "from" => from, "to" => to}
    }
    /// The timing of a run that begins when the application calls.
    fn later(&self, timing: F) -> Read<F> {
        if self.fact.field("startsAfterMs").is_some_and(joins) {
            return missing("startsAfterMs");
        }
        let wait = coerced(given(&timing, "delayMs").or(Some(&F::Null)));
        let after = coerced(given(self.fact, "startsAfterMs").or(Some(&F::Null)));
        let delay = Some(wait + after).filter(|ms| *ms != 0. && !ms.is_nan());
        let mut timing = timing;
        timing.assign("delayMs", delay.map(F::numeric).as_ref());
        Ok(timing)
    }
}

/// The timing of a change from one value to another, with the end of a spring where Compose ends it:
/// once the reach of its swing is within a threshold of the goal, as the share of the way it has done
/// (SpringEstimation.kt,
/// <https://android.googlesource.com/platform/frameworks/support/+/androidx-main/compose/animation/animation-core/src/commonMain/kotlin/androidx/compose/animation/core/SpringEstimation.kt>).
fn change_timing(c: &Cx, call: &Call, [from, to]: [f64; 2]) -> Read<F> {
    let spec = call.spec()?;
    let run = timing_of(c, call.platform, Some(&spec))?;
    if run.has("frames") {
        return gap("startedFrames");
    }
    let timing = run.at("timing");
    let distance = to - from;
    let easing = timing.at("easing");
    let velocity = call.fact.field("velocity").filter(|v| truth(Some(v)));
    if easing.string("kind") != Some("spring") {
        return if velocity.is_some() {
            gap("startedVelocity")
        } else {
            Ok(timing.clone())
        };
    }
    let threshold =
        given(spec.at("arguments"), "visibilityThreshold").or_else(|| call.rule.field("threshold"));
    let speed = velocity.map(|v| coerced(Some(v)) / distance);
    let Some(threshold) = threshold.filter(|_| distance != 0.) else {
        let mut easing = easing.clone();
        easing.assign("velocity", speed.map(F::numeric).as_ref());
        return Ok(with(timing, rec! {"easing" => easing}));
    };
    let near = call.number(Some(threshold), "visibilityThreshold")?;
    let rest = c.math.solve(
        Solver::Started,
        rec! {
            "spring" => easing,
            "distance" => distance,
            "speed" => speed.unwrap_or(0. / distance),
            "threshold" => near,
            "atLeast" => together(c, call, easing, near)?,
        },
    )?;
    Ok(with(timing, rest))
}

/// The values that one animation moves together end with the last of them: Compose ends a value
/// of several dimensions when each of them is within the threshold (VectorizedSpringSpec,
/// <https://android.googlesource.com/platform/frameworks/support/+/androidx-main/compose/animation/animation-core/src/commonMain/kotlin/androidx/compose/animation/core/VectorizedAnimationSpec.kt>).
/// `together` has the distances of all of them, which the call's arguments give.
fn together(c: &Cx, call: &Call, spring: &F, near: f64) -> Read<f64> {
    let Some(reason) = call.rule.string("together") else {
        return Ok(0.);
    };
    let F::List(all) = call.fact.at("together") else {
        return gap_of(reason, call.name());
    };
    for name in call.rule.at("specs").items() {
        if named(call.fact.at("arguments"), name).is_some() {
            return gap_of("together", Some(name));
        }
    }
    let mut distances = Vec::new();
    for distance in all {
        distances.push(call.number(Some(distance), "together")?.abs());
    }
    let mut longest = 0_f64;
    for distance in distances.into_iter().filter(|distance| *distance > 0.) {
        let rest = c.math.solve(
            Solver::Reach,
            rec! {
                "spring" => spring,
                "distance" => distance,
                "speed" => 0.,
                "threshold" => near,
            },
        )?;
        longest = longest.max(rest.number().unwrap_or(f64::NAN));
    }
    Ok(longest)
}

/// The value goes to its new one by the spec.
fn goes(c: &Cx, call: &Call) -> Read<F> {
    goes_between(c, call, call.ends()?)
}
fn goes_between(c: &Cx, call: &Call, ends: [f64; 2]) -> Read<F> {
    let timing = change_timing(c, call, ends)?;
    let timing = call.later(with(&timing, rec! {"fill" => "both"}))?;
    Ok(call.run(timing, ends))
}

/// A pager goes to a page by the spec, from a page at most as many pages away as show at once:
/// a page three or more away out of view is first jumped to that distance
/// (PagerState.animateScrollToPage,
/// <https://android.googlesource.com/platform/frameworks/support/+/androidx-main/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/pager/PagerState.kt>).
/// `values` are pages, `pageSize` is a page with its spacing in the unit of the input and
/// `visiblePages` how many show.
fn pages(c: &Cx, call: &Call) -> Read<F> {
    let [from, to] = call.ends()?;
    let fact = call.fact;
    if !fact.has("pageSize") || !fact.has("visiblePages") {
        return gap("pagerLayout");
    }
    let size = call.number(fact.field("pageSize"), "pageSize")?;
    let visible = call.number(fact.field("visiblePages"), "visiblePages")?;
    let zero = F::numeric(0.);
    let fraction = call.argument("fraction").filter(|v| *v != &F::Null);
    let name = call.rule.string("fraction").unwrap_or_default();
    let fraction = call.number(Some(fraction.unwrap_or(&zero)), name)?;
    let jump = coerced(call.rule.field("jumpsFrom"));
    let start = page_before(from, to, visible, jump);
    goes_between(c, call, [start * size, (to + fraction) * size])
}
/// The page that a jump leads to before the way begins.
fn page_before(from: f64, to: f64, visible: f64, jump: f64) -> f64 {
    let first = from.floor();
    let last = first + visible - 1.;
    let forward = to > first;
    let away = (if forward { to > last } else { to < first }) && (to - first).abs() >= jump;
    if !away {
        from
    } else if forward {
        (to - visible).max(first)
    } else {
        (to + visible).min(first)
    }
}

/// The value has its new one at once.
fn snaps(call: &Call) -> Read<F> {
    let ends = call.ends()?;
    let timing = call.later(rec! {"durationMs" => 0., "fill" => "both"})?;
    Ok(call.run(timing, ends))
}

/// The animation that `running` starts stops after `stopsAfterMs` and holds the value it has then.
fn stops(c: &Cx, call: &Call) -> Read<F> {
    let running = call.fact.at("running");
    if !running.is_object() {
        return gap_of(
            "The animation that the call stops is not known",
            call.name(),
        );
    }
    let end = call.fact.field("stopsAfterMs").or_gap("startedStop")?;
    let input = rec! {"platform" => call.platform, "input" => call.fact.field("input")};
    let run = started_run(c, &with(&input, running.clone()))?;
    let timing = run.at("timing");
    let duration = timing
        .at("durationMs")
        .number()
        .or_gap("A spring that the application stops needs the threshold where it would end")?;
    let delay = timing.at("delayMs").number().unwrap_or(0.);
    let done = stopped(coerced(Some(end)), delay, duration);
    if done >= 1. {
        return Ok(run);
    }
    let timing = with(timing, rec! {"iterations" => done, "fill" => "both"});
    Ok(with(&run, rec! {"timing" => timing}))
}
/// The share of the way that is done when it stops.
fn stopped(at: f64, delay: f64, duration: f64) -> f64 {
    let share = (at - delay) / duration;
    if share <= 0. { 0. } else { share }
}
/// How long ago a way began that is held at a share of it.
fn seek_time(share: f64, duration: f64) -> f64 {
    -share * duration
}
const SOUGHT: &str = "A spring that the application seeks needs the threshold where it would end";

/// A transition the application holds at `fraction` of its way.
fn seeks(c: &Cx, call: &Call) -> Read<F> {
    let fraction = call.argument("fraction").filter(|v| *v != &F::Null);
    let name = call.rule.string("fraction").unwrap_or_default();
    let fraction = call.number(Some(fraction.or_gap("startedFraction")?), name)?;
    let fact = without(call.fact, &["startsAfterMs"]);
    let run = goes(
        c,
        &Call {
            fact: &fact,
            ..*call
        },
    )?;
    let timing = run.at("timing");
    let duration = timing.at("durationMs").number().or_gap(SOUGHT)?;
    let held = rec! {"delayMs" => seek_time(fraction, duration), "paused" => true};
    Ok(with(&run, rec! {"timing" => with(timing, held)}))
}

/// A held transition goes on from `fraction` of its way, by its own clock, or with `animationSpec`
/// as the fraction of the way by that spec.
fn seeks_on(c: &Cx, call: &Call) -> Read<F> {
    let fraction = given(call.fact, "fraction").or_gap("startedFraction")?;
    let fraction = call.number(Some(fraction), "fraction")?;
    let fact = without(call.fact, &["startsAfterMs"]);
    let rule = without(call.rule, &["spec"]);
    let own = Call {
        platform: call.platform,
        fact: &fact,
        rule: &rule,
    };
    let run = goes(c, &own)?;
    let timing = run.at("timing");
    let duration = timing.at("durationMs").number().or_gap(SOUGHT)?;
    let Some(along) = call.argument("spec").filter(|v| *v != &F::Null) else {
        let begun = rec! {"delayMs" => seek_time(fraction, duration)};
        let timing = call.later(with(timing, begun))?;
        return Ok(with(&run, rec! {"timing" => timing}));
    };
    if timing.has("easing") {
        return gap("A transition that seeks on by a spec of its own has a curve inside a curve");
    }
    let along = timing_of(c, call.platform, Some(along))?;
    let timing = along.at("timing");
    if timing.at("easing").string("kind") == Some("spring") {
        return gap("A transition that seeks on by a spring has a curve inside a curve");
    }
    let (from, to) = (opt_number(&run, "from"), opt_number(&run, "to"));
    let from = from + (to - from) * fraction;
    let timing = call.later(with(timing, rec! {"fill" => "both"}))?;
    Ok(with(&run, rec! {"from" => from, "timing" => timing}))
}

/// A fling goes on from the speed of the finger by the decay of the spec, and the decay says how
/// far it goes.
fn flings(c: &Cx, call: &Call) -> Read<F> {
    let velocity = call.fact.field("velocity").or_gap("flingSpeed")?;
    let from = call.fact.at("values").field("from");
    let from = from.or_gap("startedValues")?;
    let spec = call.spec()?;
    let args = with(spec.at("arguments"), rec! {"initialVelocity" => velocity});
    let decay = with(&spec, rec! {"arguments" => args});
    let run = timing_of(c, call.platform, Some(&decay))?;
    let Some(distance) = run.at("distance").number() else {
        return gap_of("The spec of a fling is not a decay", spec.field("type"));
    };
    let from = call.number(Some(from), "from")?;
    let timing = call.later(with(run.at("timing"), rec! {"fill" => "both"}))?;
    Ok(call.run(timing, [from, from + distance]))
}

fn started_run(c: &Cx, fact: &F) -> Read<F> {
    let platform = fact.string("platform").unwrap_or_default();
    let name = fact.field("call");
    const UNKNOWN: &str = "The call is not known";
    let Some(rule) = rule_of(platform, "starts", &spelled(name))? else {
        return gap_of(UNKNOWN, name);
    };
    if let Some(open) = rule.string("open") {
        return gap_of(open, name);
    }
    if let Some(applied) = rule.string("applied").filter(|_| !fact.has("input")) {
        return gap_of(applied, name);
    }
    let in_view = super::value::is(fact.field("inView"), true);
    if let Some(reason) = rule.string("inView").filter(|_| !in_view) {
        return gap_of(reason, name);
    }
    let call = Call {
        platform,
        fact,
        rule: &rule,
    };
    match rule.string("moves").unwrap_or_default() {
        "goes" => goes(c, &call),
        "snaps" => snaps(&call),
        "stops" => stops(c, &call),
        "seeks" => seeks(c, &call),
        "seeksOn" => seeks_on(c, &call),
        "flings" => flings(c, &call),
        "pages" => pages(c, &call),
        "snapFling" => snap_fling(c, platform, fact, &rule),
        "anchoredFling" => anchored_fling(c, platform, fact, &rule),
        "decaysTo" => decays_to(c, platform, fact, &rule),
        "momentum" => momentum(c, fact, &rule),
        "ballistic" => ballistic(c, platform, fact, &rule),
        _ => gap_of(UNKNOWN, name),
    }
}

/// The animation of one started value.
pub(super) fn started_motion(c: &Cx, fact: &F) -> Read<F> {
    let run = started_run(c, fact)?;
    let frames = match run.field("frames") {
        Some(frames) => frames.items().to_vec(),
        None => way(run.field("from"), run.field("to")),
    };
    let mut inner = fact.clone();
    inner.assign("input", run.field("property"));
    let trigger = given(fact, "trigger").cloned();
    Ok(rec! {
        "trigger" => trigger.unwrap_or_else(|| rec!{"kind" => "change"}),
        "timing" => run.field("timing"),
        "tracks" => tracks_of(c, &inner, frames, false)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages_jump_only_outside_the_visible_window() {
        assert_eq!(page_before(0.5, 3., 4., 3.), 0.5);
        assert_eq!(page_before(5., 1., 2., 3.), 3.);
    }
    #[test]
    fn seeking_keeps_signed_zero_and_a_stop_clamps_it() {
        assert_eq!(seek_time(0., 100.).to_bits(), (-0_f64).to_bits());
        assert_eq!(stopped(-1., 0., 100.).to_bits(), 0_f64.to_bits());
        assert!(stopped(0., 0., 0.).is_nan());
    }
}
