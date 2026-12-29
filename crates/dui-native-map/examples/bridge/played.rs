//! What an animation shows at a time, for the tests that compare it with what a toolkit shows. The
//! shipped sampler gives the keyframes around a time; the clocks and the mixing here are separate
//! from it.
use crate::android_proofs::{batch, known, list, num, with};
use serde_json::{Value as V, json};

const PLAY: &str = "scripts/platforms/play-motion.mts";

pub(crate) fn mix(a: f64, b: f64, share: f64) -> f64 {
    a + (b - a) * share
}
fn positive(time: f64) -> f64 {
    if time <= 0. { 0. } else { time }
}
fn field(fields: &V, name: &str, missing: f64) -> f64 {
    let value = &fields[name];
    if known(value) { num(value) } else { missing }
}

/// The two keyframes of a track around each time inside its run, and the share between them.
pub(crate) fn between(calls: &[(&V, &V, f64)]) -> Vec<(V, V, f64)> {
    let name = format!("{PLAY}#between");
    let steps = calls.iter().map(|args| json!([name, args]));
    let replies = batch(steps.collect()).into_iter();
    let parts = replies.map(|mut reply| {
        let share = num(&reply[2]);
        (reply[0].take(), reply[1].take(), share)
    });
    parts.collect()
}

/// How often a run repeats.
fn rounds(timing: &V) -> f64 {
    if timing["iterations"] == "infinite" {
        f64::INFINITY
    } else {
        field(timing, "iterations", 1.)
    }
}

/// Where one run of a started animation is at `time`, as a time inside that run: the clock of Web
/// Animations with delays, fractional iterations, directions and a paused start.
fn run_time(timing: &V, time: f64) -> f64 {
    let paused = timing["paused"] == true;
    let active = if paused { 0. } else { time } - field(timing, "delayMs", 0.);
    if !known(&timing["durationMs"]) {
        return positive(active);
    }
    if active <= 0. {
        return 0.;
    }
    let (duration, count) = (num(&timing["durationMs"]), rounds(timing));
    let runs = (active / duration).min(count);
    let index = if runs == count {
        runs.ceil() - 1.
    } else {
        runs.floor()
    };
    let share = runs - index;
    let direction = &timing["direction"];
    let back = direction == "reverse" || (direction == "alternate" && index % 2. == 1.);
    (if back { 1. - share } else { share }) * duration
}

fn number_in(value: &V) -> f64 {
    if value["kind"] == "number" || value["kind"] == "length" {
        num(&value["value"])
    } else {
        num(&value["operations"][0]["translate"]["x"]["value"])
    }
}

/// The value of the one track of a started animation at each time.
pub(crate) fn started_values(animation: &V, times: &[f64]) -> Vec<f64> {
    let (timing, track) = (&animation["timing"], &animation["tracks"][0]);
    let frames = list(&track["keyframes"]);
    let [first, last] =
        [frames.first(), frames.last()].map(|frame| number_in(&frame.expect("keyframe")["value"]));
    if timing["durationMs"] == 0 {
        let delay = field(timing, "delayMs", 0.);
        let at = |time: &f64| if *time < delay { first } else { last };
        return times.iter().map(at).collect();
    }
    // At the end of a run the last keyframe shows, also after two at the same offset.
    let duration = field(timing, "durationMs", f64::INFINITY);
    let ends = |local: f64| !known(&timing["iterations"]) && duration <= local;
    let locals: Vec<_> = times.iter().map(|time| run_time(timing, *time)).collect();
    let runs = locals.iter().filter(|local| !ends(**local));
    let calls: Vec<_> = runs.map(|local| (track, timing, *local)).collect();
    let mut shown = between(&calls).into_iter();
    let values = locals.iter().map(|local| {
        if ends(*local) {
            return last;
        }
        let (from, to, share) = shown.next().expect("a sample");
        mix(number_in(&from["value"]), number_in(&to["value"]), share)
    });
    values.collect()
}

/// Where a symbol effect is at a time, or nothing while it does not run.
pub(crate) fn symbol_time(timing: &V, time: f64) -> Option<f64> {
    let time = time - field(timing, "delayMs", 0.);
    let duration = num(&timing["durationMs"]);
    let end = duration * rounds(timing);
    if timing["fill"] != "both" && (time < -1e-6 || time >= end - 1e-6) {
        return None;
    }
    Some(if time >= end {
        duration
    } else {
        positive(time) % duration
    })
}

/// How far two values are apart. A symbol looks the same after half a turn.
pub(crate) fn difference(one: f64, other: f64, angle: bool) -> f64 {
    let apart = one - other;
    if angle {
        ((apart + 90.).rem_euclid(180.) - 90.).abs()
    } else {
        apart.abs()
    }
}

/// Applies the map that moves the first, second and fourth corner of a box around its middle to
/// where they show, after an earlier one.
fn after(earlier: [f64; 6], width: f64, height: f64, corners: &V) -> [f64; 6] {
    let corner = |index: usize| [0, 1].map(|axis| num(&corners[index][axis]));
    let ([x0, y0], [x1, y1], [x3, y3]) = (corner(0), corner(1), corner(3));
    let [a, b] = [x1 - x0, y1 - y0].map(|way| way / width);
    let [c, d] = [x3 - x0, y3 - y0].map(|way| way / height);
    let [p, q, r, s, t, u] = earlier;
    [
        a * p + c * q,
        b * p + d * q,
        a * r + c * s,
        b * r + d * s,
        a * t + c * u + x0 + width / 2.,
        b * t + d * u + y0 + height / 2.,
    ]
}

/// What a window shows at each time while the animations of a navigation run on it, as Android
/// measures a Transformation: the scale and the place of its corner in dp, its alpha, and how far
/// `edgeExtend` draws out its edges. The transforms apply in the order of the animations, as the
/// children of an Android set do.
pub(crate) fn window_values(animations: &V, times: &[f64], width: &V, height: &V) -> Vec<V> {
    let (across, down) = (num(width), num(height));
    let area = json!({"width": width, "height": height});
    let mut shown = vec![([1., 0., 0., 1., 0., 0.], 1., [0.; 4]); times.len()];
    for animation in list(animations) {
        let timing = &animation["timing"];
        let (delay, duration) = (field(timing, "delayMs", 0.), num(&timing["durationMs"]));
        let locals: Vec<_> = times
            .iter()
            .map(|time| (time - delay).max(0.).min(duration))
            .collect();
        let timing = with(timing.clone(), json!({"delayMs": 0}));
        let track = |name: &str| {
            let mut tracks = list(&animation["tracks"]).iter();
            tracks.find(|track| track["property"] == name)
        };
        let (moves, fades) = (track("transform").is_some(), track("opacity").is_some());
        if moves || fades {
            let own = with(
                animation.clone(),
                json!({"target": "card", "timing": timing}),
            );
            let name = format!("{PLAY}#shownAt");
            let steps = locals.iter().map(|time| json!([name, [[own], time, area]]));
            for ((map, alpha, _), frame) in shown.iter_mut().zip(batch(steps.collect())) {
                if moves {
                    *map = after(*map, across, down, &frame["corners"]);
                }
                if fades {
                    *alpha *= num(&frame["opacity"]);
                }
            }
        }
        if let Some(track) = track("filter") {
            let calls: Vec<_> = locals.iter().map(|time| (track, &timing, *time)).collect();
            for ((_, _, extension), (from, to, share)) in shown.iter_mut().zip(between(&calls)) {
                *extension = ["left", "top", "right", "bottom"].map(|side| {
                    let [from, to] = [&from, &to].map(|frame| {
                        let mut steps = list(&frame["value"]["operations"]).iter();
                        let extend = steps.find(|step| step["kind"] == "edgeExtend");
                        num(&extend.expect("edgeExtend")[side]["value"])
                    });
                    mix(from, to, share)
                });
            }
        }
    }
    let rows = shown.into_iter().map(|(map, alpha, extension)| {
        json!({"scaleX": map[0], "scaleY": map[3], "x": map[4], "y": map[5], "alpha": alpha, "extension": extension})
    });
    rows.collect()
}

#[test]
fn a_run_counts_delays_fractional_rounds_directions_and_a_paused_start() {
    let alternate =
        json!({"delayMs": 20, "durationMs": 100, "iterations": 1.25, "direction": "alternate"});
    assert_eq!(run_time(&alternate, 300.), 75.);
    let twice = json!({"durationMs": 100, "iterations": 2, "direction": "alternate"});
    assert_eq!(run_time(&twice, 200.), 0.);
    let paused = json!({"delayMs": -30, "durationMs": 100, "paused": true});
    assert_eq!(run_time(&paused, 250.), 30.);
}

#[test]
fn a_symbol_effect_ends_unless_it_fills_and_looks_the_same_after_half_a_turn() {
    let timing = json!({"durationMs": 100});
    assert_eq!(symbol_time(&timing, 100.), None);
    let holds = with(timing, json!({"fill": "both"}));
    assert_eq!(symbol_time(&holds, 100.), Some(100.));
    assert_eq!(difference(181., 0., true), 1.);
}

#[test]
fn a_scale_after_a_translation_scales_the_offset() {
    let corners = json!([[-5, -10], [15, -10], [15, 50], [-5, 50]]);
    let map = after([1., 0., 0., 1., 4., 5.], 10., 20., &corners);
    assert_eq!(map, [2., 0., 0., 3., 8., 15.]);
}
