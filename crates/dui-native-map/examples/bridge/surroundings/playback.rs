//! Sample the offline comparisons without serializing the caller's keyframes.
//! The production sampler lives in dui-core and is checked independently.
use super::*;
use crate::playback::*;
use crate::projection::*;

type Read<T> = Result<T, Js>;
type Point = [f64; 4];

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
fn error(message: &str) -> Js {
    let error = single(Js(3), text(message)).unwrap_or_else(|failure| failure.field("error"));
    object([("failed", boolean(true)), ("error", error)])
}
// Fail before an invalid object access can throw across a live Wasm frame.
fn required(v: Js, field: &str, destructured: bool) -> Read<()> {
    let missing = if null(v) {
        "null"
    } else if equal(v, NONE) {
        "undefined"
    } else {
        return Ok(());
    };
    Err(error(&if destructured {
        format!("Cannot destructure property '{field}' of '{missing}' as it is {missing}.")
    } else {
        format!("Cannot read properties of {missing} (reading '{field}')")
    }))
}
fn ease(curve: Js, t: f64) -> Read<f64> {
    Ok(as_number(around::moment("eased", curve, numeric(t), NONE)?))
}
fn progress(timing: Js, time: f64) -> Read<f64> {
    let e = timing.field("easing");
    if e.is("kind", "spring") {
        Ok(play_spring(
            number(e, "mass"),
            number(e, "stiffness"),
            number(e, "damping"),
            default(e.field("velocity"), 0.),
            time,
        ))
    } else {
        ease(e, play_share(time, number(timing, "durationMs")))
    }
}

struct Span {
    from: Js,
    to: Js,
    share: f64,
}
impl Span {
    fn sample(track: Js, timing: Js, time: f64) -> Read<Self> {
        required(track, "keyframes", true)?;
        required(timing, "durationMs", true)?;
        let frames = track.field("keyframes");
        let t = progress(timing, time)?;
        if !is_array(frames) {
            required(frames, "findIndex", false)?;
            return Err(error("keyframes.findIndex is not a function"));
        }
        if length(frames) < 2 {
            return Err(error(if length(frames) == 1 && (t < 1. || t.is_nan()) {
                "Cannot read properties of undefined (reading 'offset')"
            } else {
                "Cannot read properties of undefined (reading 'easing')"
            }));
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
    play_length(number(v, "value"), size, v.is("unit", "percent"))
}
fn moved(from: Js, to: Js, t: f64, [x, y, z, w]: Point, size: Js) -> Read<Point> {
    let a = if truth(from) { from } else { to };
    let b = if truth(to) { to } else { from };
    if null(a) || equal(a, NONE) {
        return Err(error("Cannot convert undefined or null to object"));
    }
    let key = at(keys(a), 0);
    if equal(key, NONE) {
        return Err(error(
            "undefined is not iterable (cannot read property Symbol(Symbol.iterator))",
        ));
    }
    let one = get(a, key);
    let other = get(b, at(keys(b), 0));
    let blend = |v, u| play_blend(v, u, truth(from), truth(to), t);
    let degrees = || blend(number(one, "degrees"), number(other, "degrees"));
    let width = number(size, "width");
    let height = number(size, "height");
    match string_value(key).as_str() {
        "perspective" => {
            let longer = default(one.field("longerSides"), 0.);
            let distance = if longer != 0. {
                0.
            } else {
                length_of(one.field("distance"), f64::NAN)
            };
            play_depth(x, y, z, w, distance, longer, width, height);
        }
        "scale" => {
            let scale = |v: Js, k| default(v.field("scale").field(k), 1.);
            play_scale(
                x,
                y,
                z,
                w,
                scale(from, "x"),
                scale(from, "y"),
                scale(to, "x"),
                scale(to, "y"),
                t,
            );
        }
        "translate" => {
            required(size, "width", false)?;
            for axis in ["x", "y", "z"] {
                if axis != "z" || one.yes(axis) {
                    required(one.field(axis), "value", true)?;
                    required(other.field(axis), "value", true)?;
                }
            }
            let axis = |k, s| blend(length_of(one.field(k), s), length_of(other.field(k), s));
            play_translate(
                x,
                y,
                z,
                w,
                axis("x", width),
                axis("y", height),
                if one.yes("z") { axis("z", height) } else { 0. },
            );
        }
        "rotate" => {
            play_rotate(x, y, z, w, degrees());
        }
        "rotate3d" => {
            let [u, v, r] = ["x", "y", "z"].map(|k| one.field(k));
            let norm = as_number(triple(Js(2), u, v, r)?);
            play_axis(
                x,
                y,
                z,
                w,
                degrees(),
                as_number(u),
                as_number(v),
                as_number(r),
                norm,
            );
        }
        _ => return Err(error("MOVES[name] is not a function")),
    }
    Ok(current_point())
}
fn projected([x, y, _, w]: Point) -> Js {
    play_project(x, y, w);
    let [a, b, ..] = current_point();
    list(&[numeric(a), numeric(b)])
}
fn placed(spans: &[Span], mut point: Point, size: Js) -> Read<Js> {
    for span in spans {
        let ops = |v: Js| v.field("value").field("operations");
        let (a, b) = (ops(span.from), ops(span.to));
        let count = |v| if is_array(v) { length(v) } else { 0 };
        let item = |v, i| if i < count(v) { at(v, i) } else { NONE };
        for i in 0..count(a).max(count(b)) {
            point = moved(item(a, i), item(b, i), span.share, point, size)?;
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
        required(timing, "durationMs", false)?;
        let end = number(timing, "durationMs") + default(timing.field("delayMs"), 0.);
        if timing.is("fill", "both")
            || timing.is("fill", "forwards")
            || timing.yes("iterations")
            || time <= end
        {
            let own = animation.is("target", "card");
            if !is_array(animation.field("tracks")) {
                required(animation.field("tracks"), "map", false)?;
                return Err(error("all.map is not a function"));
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
    required(size, "width", false)?;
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

fn sample() -> Outcome {
    let (a, b, c) = (Js(4), Js(5), Js(6));
    match string_value(Js(1)).as_str() {
        "between" => {
            let s = Span::sample(a, b, as_number(c))?;
            Ok(list(&[s.from, s.to, numeric(s.share)]))
        }
        "point" => {
            let mut point = [as_number(at(b, 0)), as_number(at(b, 1)), 0., 1.];
            for op in entries(a) {
                point = moved(op, op, 0., point, c)?;
            }
            Ok(projected(point))
        }
        "progress" => {
            let timing = a.field("timing");
            required(timing, "delayMs", false)?;
            let duration = number(timing, "durationMs");
            let local = play_progress(
                as_number(b),
                default(timing.field("delayMs"), 0.),
                duration,
                timing.yes("paused"),
                timing.is("direction", "reverse"),
            );
            Ok(numeric(if duration == 0. {
                local
            } else {
                progress(timing, local)?
            }))
        }
        "value" => {
            let timing = a.field("timing");
            required(timing, "iterations", false)?;
            let time = as_number(b);
            let local = if equal(timing.field("iterations"), NONE) {
                time
            } else {
                play_repeat(time, number(timing, "durationMs"))
            };
            let span = Span::sample(at(a.field("tracks"), 0), timing, local)?;
            let from = span.from.field("value");
            Ok(if from.is("kind", "length") {
                object([("length", numeric(span.mix(|v| number(v, "value"))))])
            } else if from.is("kind", "color") {
                object([("alpha", numeric(span.mix(alpha)))])
            } else {
                object([("start", from)])
            })
        }
        "shown" => shown(a, as_number(b), c),
        _ => Err(error("Unknown playback operation")),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn sample_motion() -> u32 {
    reply(sample())
}
