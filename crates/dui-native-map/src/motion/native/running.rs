//! Animations of UIKit that the application holds, turns around or lets go on, and transitions
//! that a finger drives (source model §9). UIKit then starts the way anew, `shown` of it being
//! done: a curve goes on from where it has that value, and a spring takes the rest of the way. The
//! laws were measured with scripts/platforms/uikit-motion-host/Running.swift.
use super::table::{Known, gap, gap_at, gap_of, number_of, rule_of};
use super::timing::{Call, curve_of, timing_of};
use super::value::{given, is, is_node, last, named, rec, spelled, truth};
use super::{Cx, F, Read};
use crate::motion::solvers::Solver;

fn along(c: &Cx, a: f64, b: f64, t: f64) -> f64 {
    3. * a * t * (1. - t).powi(2) + 3. * b * t.powi(2) * (1. - t) + (c.math.pow)(t, 3.)
}
/// The output of a rising curve at `share`, or with `back` the share at which it has that output.
pub(super) fn value_of(c: &Cx, easing: Option<&F>, share: f64, back: bool) -> Read<f64> {
    let points = match easing.map(|e| e.string("kind")) {
        None | Some(Some("linear")) => [0., 0., 1., 1.],
        Some(Some("cubicBezier")) => {
            let points = easing.map(|e| e.at("points").items()).unwrap_or_default();
            [0, 1, 2, 3].map(|i| points.get(i).and_then(F::number).unwrap_or(f64::NAN))
        }
        Some(_) => return gap("runningCurve"),
    };
    let [x1, y1, x2, y2] = points;
    let (a, b, d, e) = if back {
        (y1, y2, x1, x2)
    } else {
        (x1, x2, y1, y2)
    };
    let (mut low, mut high) = (0., 1.);
    for _ in 0..50 {
        let mid = (low + high) / 2.;
        if along(c, a, b, mid) < share {
            low = mid;
        } else {
            high = mid;
        }
    }
    Ok(along(c, d, e, low))
}

/// A curve takes `whole` seconds from its start to its end, and a spring those that are `left`.
struct Rest {
    shown: f64,
    whole: f64,
    left: f64,
    reversed: bool,
}
fn goes_on(c: &Cx, easing: Option<&F>, rest: Rest) -> Read<F> {
    if easing.and_then(|e| e.string("kind")) == Some("spring") {
        return c.math.solve(
            Solver::Resume,
            rec! {
                "spring" => easing,
                "shown" => rest.shown,
                "seconds" => rest.left,
                "reversed" => rest.reversed,
            },
        );
    }
    let from = value_of(c, easing, rest.shown, true)?;
    let passed = if rest.reversed { 1. - from } else { from };
    Ok(rec! {
        "delayMs" => 0. - passed * rest.whole * 1000.,
        "durationMs" => rest.whole * 1000.,
        "easing" => easing,
        "direction" => rest.reversed.then_some("reverse"),
        "fill" => "both",
    })
}
fn held(share: f64, duration: f64, easing: Option<&F>) -> F {
    rec! {
        "delayMs" => 0. - share * duration,
        "durationMs" => duration,
        "easing" => easing,
        "fill" => "both",
        "paused" => true,
    }
}

/// A way that stands at a share the running application has: `progress` names it, or for a tilt
/// the axis of the device, where 0 is one looked at from the front.
pub(super) fn still(call: &Call) -> Read<F> {
    let share = if let Some(axes) = given(call.rule, "axes") {
        let axis = axes
            .field(&last(call.values.field("type")))
            .or_gap_at("A motion value is not known", "type")?;
        let zero = F::numeric(0.);
        let tilt = call
            .value("tilt")
            .and_then(|v| named(v, axis))
            .filter(|v| *v != &F::Null)
            .unwrap_or(&zero);
        (number_of(call.platform, Some(tilt), call.name("tilt"))? + 1.) / 2.
    } else {
        call.number("progress")?
    };
    let adds = truth(call.rule.field("adds")).then_some(true);
    Ok(rec! {"timing" => held(share, 1000., None), "additive" => adds})
}

/// A zoom of a scroll view, whose length follows from how much larger or smaller it gets.
pub(super) fn zoom(c: &Cx, call: &Call, easing: F) -> Read<F> {
    let (from, to) = (call.number("from")?, call.number("to")?);
    if !(from > 0. && to > 0.) {
        return gap_at("A motion value is not known", call.name("to"));
    }
    let read = |key: &str| call.rule.at(key).number().unwrap_or(f64::NAN);
    let length = read("least") + read("each") * (c.math.log)(to / from).abs();
    let most = read("most");
    let length = if length.is_nan() || most.is_nan() {
        f64::NAN
    } else {
        length.min(most)
    };
    Ok(rec! {"timing" => rec!{"easing" => easing, "durationMs" => length}})
}

/// The curve or spring that an argument of the call names.
fn timing_from(c: &Cx, platform: &str, value: &F) -> Read<Option<F>> {
    if let Some(name) = value.string("type")
        && rule_of(platform, "timings", name)?.is_some()
    {
        return super::timing::easing_of(c, platform, Some(value));
    }
    curve_of(platform, Some(value)).map(Some)
}

/// The state of a `UIViewPropertyAnimator` as the application has set it, with its own `timing`:
/// that timing for one that only started.
pub(super) fn animator(c: &Cx, call: &Call, timing: F) -> Read<F> {
    let (platform, values) = (call.platform, call.values);
    let flag = |name: &str, default: bool| {
        values
            .field(name)
            .map_or(default, |value| truth(Some(value)))
    };
    let finish = values.field("finalPosition");
    let place = spelled(finish);
    if finish.is_some() && !place.ends_with("current") {
        return Ok(rec! {"timing" => rec!{
            "delayMs" => 0.,
            "durationMs" => 0.,
            "fill" => "both",
            "direction" => place.ends_with("start").then_some("reverse"),
        }});
    }
    let Some(fraction) = values.field("fractionComplete") else {
        return Ok(rec! {"timing" => timing});
    };
    let duration = timing.at("durationMs").number().or_gap("runningCurve")?;
    let share = number_of(platform, Some(fraction), "fractionComplete")?;
    let factor = match values.field("durationFactor") {
        None => 0.,
        factor => number_of(platform, factor, "durationFactor")?,
    };
    let linear = flag("scrubsLinearly", true);
    let easing = timing.field("easing");
    if !flag("isRunning", true) || finish.is_some() {
        let easing = easing.filter(|_| !linear);
        return Ok(rec! {"timing" => held(share, duration, easing)});
    }
    let reversed = flag("isReversed", false);
    let seconds = duration / 1000.;
    let rest = if reversed { share } else { 1. - share };
    let next = match values.field("timingParameters") {
        None => easing.cloned(),
        Some(written) => timing_from(c, platform, written)?,
    };
    let shown = if linear {
        share
    } else {
        value_of(c, easing, share, false)?
    };
    let rest = Rest {
        shown,
        whole: if factor == 0. || rest == 0. {
            seconds
        } else {
            factor * seconds / rest
        },
        left: if factor == 0. { rest } else { factor } * seconds,
        reversed,
    };
    Ok(rec! {"timing" => goes_on(c, next.as_ref(), rest)?})
}

const UNKNOWN: &str = "The animation of the transition is not known";

/// A transition that the finger drove to `percentComplete`. When it lets go, `finishes` says
/// where to: a property animator keeps its curve or takes `timingCurve`; for any other animation
/// UIKit uses a spring without a swing or the `completionCurve`.
pub(super) fn driven(c: &Cx, call: &Call) -> Read<F> {
    let (platform, values) = (call.platform, call.values);
    let of = call
        .value("of")
        .filter(|v| *v != &F::Null)
        .or_gap(UNKNOWN)?;
    let run = timing_of(c, platform, Some(of))?;
    let timing = run.at("timing");
    let easing = timing.field("easing");
    let duration = timing.at("durationMs").number().or_gap("runningCurve")?;
    let animator = spelled(of.field("type")).ends_with(call.name("animator"));
    let share = number_of(platform, values.field("percentComplete"), "percentComplete")?;
    if !values.has("finishes") {
        let easing = easing.filter(|_| !animator);
        return Ok(rec! {"timing" => held(share, duration, easing)});
    }
    let reversed = is(values.field("finishes"), false);
    let pace = number_of(platform, values.field("completionSpeed"), "completionSpeed")?;
    let seconds = duration / 1000. / pace;
    let chosen = values.field(if animator {
        "timingCurve"
    } else {
        "completionCurve"
    });
    let next = match chosen {
        Some(chosen) => timing_from(c, platform, chosen)?,
        None if animator => easing.cloned(),
        None => Some(rec! {"kind" => "spring", "mass" => 1., "stiffness" => 1., "damping" => 2.}),
    };
    let shown = if animator {
        share
    } else {
        value_of(c, easing, share, false)?
    };
    let rest = Rest {
        shown,
        whole: seconds,
        left: if reversed { share } else { 1. - share } * seconds,
        reversed,
    };
    Ok(rec! {"timing" => goes_on(c, next.as_ref(), rest)?})
}

/// What the application animates beside a transition of the screen takes its timing: that of the
/// animation the application gives the transition, or of UIKit's own for the name of one.
pub(super) fn beside(c: &Cx, call: &Call) -> Read<F> {
    let transition = call
        .value("of")
        .filter(|v| *v != &F::Null)
        .or_gap(UNKNOWN)?;
    let own;
    let spec = if is_node(Some(transition)) {
        Some(transition)
    } else if let Some(spec) = named(call.rule.at("timings"), transition).filter(|v| *v != &F::Null)
    {
        Some(spec)
    } else {
        own = rule_of(call.platform, "transitions", &spelled(Some(transition)))?;
        own.as_ref()
            .and_then(|rule| given(rule.at("defaults"), "$spec"))
    };
    let Some(spec) = spec else {
        return gap_of(UNKNOWN, Some(transition));
    };
    let run = timing_of(c, call.platform, Some(spec))?;
    Ok(rec! {"timing" => run.field("timing")})
}

#[cfg(test)]
mod tests {
    use super::super::tests::with_cx;
    use super::*;
    #[test]
    fn a_curve_reads_the_same_in_either_direction() {
        let easing = rec! {"kind" => "cubicBezier", "points" => [0.42, 0., 0.58, 1.]};
        with_cx(|c| {
            for step in 0..=100 {
                let x = f64::from(step) / 100.;
                let y = value_of(c, Some(&easing), x, false).expect("output");
                let back = value_of(c, Some(&easing), y, true).expect("share");
                assert!((back - x).abs() < 1e-7);
            }
            let rest = |reversed| Rest {
                shown: 0.25,
                whole: 2.,
                left: 1.,
                reversed,
            };
            let back = goes_on(c, None, rest(true)).expect("back");
            assert!((back.at("delayMs").number().expect("delay") + 1500.).abs() < 1e-6);
            let on = goes_on(c, None, rest(false)).expect("on");
            assert_eq!(on.at("durationMs").number(), Some(2000.));
        });
    }
    #[test]
    fn a_zoom_takes_no_longer_than_the_most() {
        let rule = rec! {"from" => "a", "to" => "b", "least" => 10., "each" => 50., "most" => 80.};
        let read = |from: f64| {
            let values = rec! {"a" => from, "b" => 100.};
            let call = Call {
                platform: "iOS",
                rule: &rule,
                values: &values,
            };
            with_cx(|c| zoom(c, &call, F::Null))
        };
        let length = |from| read(from).map(|run| run.at("timing").at("durationMs").number());
        assert_eq!(length(1.), Ok(Some(80.)));
        assert_eq!(length(100.), Ok(Some(10.)));
        assert!(length(0.).is_err());
    }
}
