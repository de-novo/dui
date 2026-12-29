//! Sample the offline comparisons. The production sampler lives in dui-core and is checked
//! independently.
//!
//! `sin`, `cos` and `exp` differ by a bit between systems, and so do the samples. Compare them
//! within a tolerance, and write none of them into a recorded file without a check of that file.
use super::{projection as project, *};
use crate::playback::*;
use serde_json::Value as Json;

type Read<T> = Result<T, Js>;

fn number(v: Js, key: &str) -> f64 {
    as_number(v.field(key))
}
fn default(v: Js, rest: f64) -> f64 {
    if equal(v, NONE) || null(v) {
        rest
    } else {
        as_number(v)
    }
}
/// Stop when a record that must be there is not.
fn required(v: Js, field: &str) -> Read<()> {
    member(v, field).map(drop)
}
fn positive(time: f64) -> f64 {
    if time <= 0. { 0. } else { time }
}
fn spring(easing: Js, time: f64) -> f64 {
    let (mass, damping) = (number(easing, "mass"), number(easing, "damping"));
    let velocity = default(easing.field("velocity"), 0.);
    let seconds = time / 1000.;
    let frequency = (number(easing, "stiffness") / mass).sqrt();
    let slowed = damping / (2. * mass);
    let turn = (frequency.powi(2) - slowed.powi(2)).max(0.).sqrt();
    let swing = if turn > 1e-6 {
        let (sin, cos) = sin_cos(turn * seconds);
        cos + (slowed - velocity) / turn * sin
    } else {
        1. + (slowed - velocity) * seconds
    };
    1. - platform_exp(-slowed * seconds) * swing
}
fn ease(curve: Js, t: f64) -> Read<f64> {
    Ok(as_number(easing::eased(curve, numeric(t))?))
}
fn progress(timing: Js, time: f64) -> Read<f64> {
    let e = timing.field("easing");
    if e.is("kind", "spring") {
        Ok(spring(e, time))
    } else {
        let duration = number(timing, "durationMs");
        let share = time / duration;
        ease(
            e,
            if duration == 0. || share > 1. {
                1.
            } else {
                share
            },
        )
    }
}

struct Span {
    from: Js,
    to: Js,
    share: f64,
}
impl Span {
    fn sample(track: Js, timing: Js, time: f64) -> Read<Self> {
        required(track, "keyframes")?;
        required(timing, "durationMs")?;
        let frames = track.field("keyframes");
        let t = progress(timing, time)?;
        if !is_array(frames) {
            required(frames, "findIndex")?;
            return Err(type_error("keyframes.findIndex is not a function"));
        }
        if length(frames) < 2 {
            return Err(type_error(
                if length(frames) == 1 && (t < 1. || t.is_nan()) {
                    "Cannot read properties of undefined (reading 'offset')"
                } else {
                    "Cannot read properties of undefined (reading 'easing')"
                },
            ));
        }
        let end = if t >= 1. {
            length(frames) - 1
        } else {
            (0..length(frames))
                .find(|&i| number(at(frames, i), "offset") > t)
                .unwrap_or(1)
                .max(1)
        };
        let (from, to) = (at(frames, end - 1), at(frames, end));
        let share = ease(
            from.field("easing"),
            play_fraction(t, number(from, "offset"), number(to, "offset")),
        )?;
        Ok(Self { from, to, share })
    }
    fn mix(&self, read: impl Fn(Js) -> f64) -> f64 {
        play_mix(
            read(self.from.field("value")),
            read(self.to.field("value")),
            self.share,
        )
    }
}
fn alpha(value: Js) -> f64 {
    let color = string_value(value.field("value"));
    if color.len() == 9 {
        color
            .get(7..)
            .and_then(|s| u8::from_str_radix(s, 16).ok())
            .map_or(f64::NAN, |a| f64::from(a) / 255.)
    } else {
        1.
    }
}
fn length_of(v: Js, size: f64) -> f64 {
    let value = number(v, "value");
    if v.is("unit", "percent") {
        value / 100. * size
    } else {
        value
    }
}
fn moved(from: Js, to: Js, t: f64, [x, y, z, w]: project::Point, size: Js) -> Read<project::Point> {
    let a = if truth(from) { from } else { to };
    let b = if truth(to) { to } else { from };
    if null(a) || equal(a, NONE) {
        return Err(type_error("Cannot convert undefined or null to object"));
    }
    let key = at(keys(a), 0);
    if equal(key, NONE) {
        return Err(type_error(
            "undefined is not iterable (cannot read property Symbol(Symbol.iterator))",
        ));
    }
    let one = get(a, key);
    let other = get(b, at(keys(b), 0));
    let blend = |v, u| {
        // A side without this transform adds nothing.
        let part = |side: Js, share: f64| if truth(side) { share } else { 0. };
        v * part(from, 1. - t) + u * part(to, t)
    };
    let degrees = || blend(number(one, "degrees"), number(other, "degrees"));
    let width = number(size, "width");
    let height = number(size, "height");
    let point = [x, y, z, w];
    Ok(match string_value(key).as_str() {
        "perspective" => {
            let longer = default(one.field("longerSides"), 0.);
            let distance = if longer != 0. {
                longer * width.max(height)
            } else {
                length_of(one.field("distance"), f64::NAN)
            };
            project::depth(point, distance)
        }
        "scale" => {
            let scale = |v: Js, axis| default(v.field("scale").field(axis), 1.);
            let share = |axis| play_mix(scale(from, axis), scale(to, axis), t);
            project::scale(point, [share("x"), share("y")])
        }
        "translate" => {
            required(size, "width")?;
            for axis in ["x", "y", "z"] {
                if axis != "z" || one.yes(axis) {
                    required(one.field(axis), "value")?;
                    required(other.field(axis), "value")?;
                }
            }
            let axis = |k, s| blend(length_of(one.field(k), s), length_of(other.field(k), s));
            let z = if one.yes("z") { axis("z", height) } else { 0. };
            project::translate(point, [axis("x", width), axis("y", height), z])
        }
        "rotate" => project::rotate(point, degrees()),
        "rotate3d" => {
            project::rotate_about(point, degrees(), ["x", "y", "z"].map(|k| number(one, k)))
        }
        other => return Err(type_error(&format!("no such transform: {other}"))),
    })
}
fn projected(point: project::Point) -> Js {
    let [x, y] = project::flat(point);
    list(&[numeric(x), numeric(y)])
}
fn placed(spans: &[Span], mut point: project::Point, size: Js) -> Read<Js> {
    for span in spans {
        let ops = |v: Js| v.field("value").field("operations");
        let (a, b) = (ops(span.from), ops(span.to));
        for i in 0..length(a).max(length(b)) {
            point = moved(at(a, i), at(b, i), span.share, point, size)?;
        }
    }
    Ok(projected(point))
}

#[derive(Clone, Copy)]
struct Track {
    own: bool,
    timing: Js,
    track: Js,
}
impl Track {
    fn property(self, name: &str) -> bool {
        self.track.is("property", name)
    }
    fn sample(self, time: f64) -> Read<Span> {
        Span::sample(self.track, self.timing, time)
    }
}
fn filter(v: Js, kind: &str) -> Js {
    entries(v.field("operations"))
        .find(|op| op.is("kind", kind))
        .unwrap_or(NONE)
}
fn shown(animations: Js, time: f64, size: Js) -> Outcome {
    let mut tracks = Vec::new();
    for animation in entries(animations) {
        let timing = animation.field("timing");
        required(timing, "durationMs")?;
        let end = number(timing, "durationMs") + default(timing.field("delayMs"), 0.);
        if timing.is("fill", "both")
            || timing.is("fill", "forwards")
            || timing.yes("iterations")
            || time <= end
        {
            let own = animation.is("target", "card");
            if !is_array(animation.field("tracks")) {
                required(animation.field("tracks"), "map")?;
                return Err(type_error("all.map is not a function"));
            }
            tracks.extend(entries(animation.field("tracks")).map(|track| Track {
                own,
                timing,
                track,
            }));
        }
    }
    let own = || tracks.iter().copied().filter(|t| t.own);
    let mut opacity = 1.;
    for t in own().filter(|t| t.property("opacity")) {
        opacity *= t.sample(time)?.mix(|v| default(v.field("value"), 1.));
    }
    // The comparison uses the first card clock for all transform parts.
    let clock = own().next().map_or(NONE, |t| t.timing);
    let mut transforms: Vec<_> = own().filter(|t| t.property("transform")).collect();
    transforms.sort_by_key(|t| {
        ["functions", "scale", "rotate", "translate"]
            .iter()
            .position(|p| t.track.is("part", p))
    });
    let spans = transforms
        .iter()
        .map(|t| Span::sample(t.track, clock, time))
        .collect::<Read<Vec<_>>>()?;
    required(size, "width")?;
    let (x, y) = (number(size, "width") / 2., number(size, "height") / 2.);
    let corners = array();
    for (a, b) in [(-x, -y), (x, -y), (x, y), (-x, y)] {
        append(corners, placed(&spans, [a, b, 0., 1.], size)?);
    }
    let single = |key: &str, rest: f64, read: fn(Js) -> f64| -> Read<f64> {
        match own().find(|t| t.property(key)) {
            Some(t) => Ok(t.sample(time)?.mix(read)),
            None => Ok(rest),
        }
    };
    let blur = single("filter", 0., |v| {
        default(filter(v, "blur").field("radius").field("value"), 0.)
    })?;
    let light = single("filter", 1., |v| {
        default(filter(v, "brightness").field("amount"), 1.)
    })?;
    let cut = single("clipShape", 0., |v| {
        let clip = get(v.field("clips"), numeric(0.));
        default(
            clip.field("shape")
                .field("inset")
                .field("top")
                .field("value"),
            0.,
        ) / 100.
    })?;
    let shade = match tracks.iter().find(|t| t.property("background")) {
        Some(t) => t.sample(time)?.mix(alpha),
        None => 0.,
    };
    let out = object([
        ("corners", corners),
        ("opacity", numeric(opacity)),
        ("blur", numeric(blur)),
        ("brightness", numeric(light)),
        ("cut", numeric(cut * number(size, "height"))),
        ("shade", numeric(shade)),
    ]);
    if let Some(t) = own().find(|t| t.property("boxShadow")) {
        let shadow = at(t.track.field("keyframes"), 0)
            .field("value")
            .field("value");
        if truth(shadow) {
            set(out, text("shadow"), shadow)
        }
    }
    Ok(out)
}

/// The two keyframes of a track around a time inside its run, and the share between them.
pub(crate) fn between(track: &Json, timing: &Json, time: f64) -> Result<Json, String> {
    let made = run(&[track, timing], |args| {
        let span = Span::sample(args[0], args[1], time)?;
        Ok(list(&[span.from, span.to, numeric(span.share)]))
    })?;
    Ok(made.json())
}
/// Where a list of transforms moves a point.
pub(crate) fn point_at(operations: &Json, point: [f64; 2], size: &Json) -> Result<Json, String> {
    let made = run(&[operations, size], |args| {
        let mut point = [point[0], point[1], 0., 1.];
        for op in entries(args[0]) {
            point = moved(op, op, 0., point, args[1])?;
        }
        Ok(projected(point))
    })?;
    Ok(made.json())
}
/// How far an animation is on its way at a time on its clock.
pub(crate) fn progress_at(animation: &Json, time: f64) -> Result<f64, String> {
    let made = run(&[animation], |args| {
        let timing = args[0].field("timing");
        required(timing, "delayMs")?;
        let duration = number(timing, "durationMs");
        let back = timing.is("direction", "reverse");
        let passed = if timing.yes("paused") { 0. } else { time };
        let passed = positive(passed - default(timing.field("delayMs"), 0.));
        Ok(numeric(if duration == 0. {
            f64::from(u8::from(!back))
        } else {
            let local = if back {
                positive(duration - passed)
            } else {
                passed
            };
            progress(timing, local)?
        }))
    })?;
    // The converter gives a number and nothing else.
    made.json()
        .as_f64()
        .ok_or_else(|| "the progress is not a number".into())
}
/// The value of the first track at a time, as far as the comparisons read it.
pub(crate) fn value_at(animation: &Json, time: f64) -> Result<Json, String> {
    let made = run(&[animation], |args| {
        let timing = args[0].field("timing");
        required(timing, "iterations")?;
        let local = if timing.field("iterations") == NONE {
            time
        } else {
            time % number(timing, "durationMs")
        };
        let span = Span::sample(at(args[0].field("tracks"), 0), timing, local)?;
        let from = span.from.field("value");
        Ok(if from.is("kind", "length") {
            object([("length", numeric(span.mix(|v| number(v, "value"))))])
        } else if from.is("kind", "color") {
            object([("alpha", numeric(span.mix(alpha)))])
        } else {
            object([("start", from)])
        })
    })?;
    Ok(made.json())
}
/// How the card of these animations looks at a time.
pub(crate) fn shown_at(animations: &Json, time: f64, size: &Json) -> Result<Json, String> {
    Ok(run(&[animations, size], |args| shown(args[0], time, args[1]))?.json())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_delay_counts_back_from_the_end() {
        let timing = json!({"durationMs":100,"delayMs":20,"direction":"reverse"});
        assert_eq!(progress_at(&json!({"timing":timing}), 10.), Ok(1.));
        let still = json!({"durationMs":0,"direction":"reverse"});
        assert_eq!(progress_at(&json!({"timing":still}), 10.), Ok(0.));
    }
    #[test]
    fn what_is_not_there_is_an_error() {
        let timing = json!({"durationMs":100});
        for (track, wanted) in [
            (json!(null), "reading 'keyframes'"),
            (json!({}), "reading 'findIndex'"),
            (json!({"keyframes":{}}), "findIndex is not a function"),
            (json!({"keyframes":[]}), "reading 'easing'"),
            (json!({"keyframes":[{"offset":0}]}), "reading 'offset'"),
            (
                json!({"keyframes":[{"offset":0,"easing":{"kind":"new"}},{"offset":1}]}),
                "no such easing: new",
            ),
        ] {
            let error = between(&track, &timing, 50.).expect_err(wanted);
            assert!(error.contains(wanted), "{error}");
        }
        assert!(between(&json!({"keyframes":[]}), &json!(null), 0.).is_err());
        assert!(progress_at(&json!({}), 0.).is_err());
        assert!(shown_at(&json!([{}]), 0., &json!({})).is_err());
        assert!(shown_at(&json!([]), 0., &json!(null)).is_err());
    }
}
