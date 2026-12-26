//! Transform operations in model order, including a separate container move
//! shared by every value on a track.
use super::*;

fn axes(v: &F) -> [&F; 2] {
    let coalesce = |key, other| {
        if v.at(key) == &F::Null {
            v.at(other)
        } else {
            v.at(key)
        }
    };
    if let F::List(items) = v {
        [
            items.first().unwrap_or(&F::Null),
            items.get(1).unwrap_or(&F::Null),
        ]
    } else if v.has("x") || v.has("dx") {
        [coalesce("x", "dx"), coalesce("y", "dy")]
    } else if v.has("width") {
        [v.at("width"), v.at("height")]
    } else {
        [v, v]
    }
}
fn transform(operations: Vec<F>) -> F {
    F::object([
        ("kind", text("transforms")),
        ("operations", F::List(operations)),
    ])
}
fn length(n: f64, unit: &str) -> F {
    F::object([("value", number(n)), ("unit", text(unit))])
}
fn distance(v: &F, platform: &str, input: &F) -> Read<F> {
    if yes(input.at("rule"), "fraction") {
        return Ok(length(
            finite(v.number().ok_or("A motion value is not known: distance")? * 100.)?,
            "percent",
        ));
    }
    if v.has("container") || v.at("fraction").number().is_some() {
        return Ok(length(
            finite(default(v, "fraction", 0.)? * 100.)?,
            "percent",
        ));
    }
    if let Some(n) = v.at("value").number() {
        let mut out = F::object([("value", number(n))]);
        out.assign("unit", v.field("unit"));
        return Ok(out);
    }
    let unit = match input.string("unit") {
        Some(u) => Some(u),
        None => table(platform)?.string("unit"),
    };
    let n = finite(numeric(platform, v, "distance")?)?;
    if unit.is_none_or(str::is_empty) && n != 0. {
        return Err(gap("noUnit", ""));
    }
    Ok(length(n, unit.unwrap_or("px")))
}
fn rotation(rule: &F, degrees: f64) -> Read<F> {
    if let Some(about) = rule.field("about") {
        let [x, y, z, ..] = about.items() else {
            return Err(INVALID.into());
        };
        let coords = F::object([
            ("x", number(scalar(x)?)),
            ("y", number(scalar(y)?)),
            ("z", number(scalar(z)?)),
            ("degrees", number(degrees)),
        ]);
        return Ok(F::object([("rotate3d", coords)]));
    }
    Ok(F::object([(
        "rotate",
        F::object([("degrees", number(degrees))]),
    )]))
}
fn operation(input: &F, v: &F) -> Read<F> {
    let platform = input.string("platform").unwrap_or_default();
    let rule = input.at("rule");
    let part = rule.string("part").unwrap_or_default();
    if part == "rotate" {
        let factor = if yes(rule, "radians") {
            180. / std::f64::consts::PI
        } else if yes(rule, "turns") {
            360.
        } else {
            1.
        };
        return rotation(rule, finite(numeric(platform, v, "angle")? * factor)?);
    }
    let translate = part == "translate";
    if !translate && part != "scale" {
        return Err(gap("The transform part is not known", part));
    }
    let one = |a: &F| {
        if translate {
            distance(a, platform, input)
        } else {
            finite(numeric(platform, a, part)?).map(number)
        }
    };
    let rest = || {
        if translate {
            length(0., "px")
        } else {
            number(1.)
        }
    };
    let [x, y] = axes(v);
    let axis = rule.string("axis");
    let mut coords = F::object([
        (
            "x",
            if matches!(axis, Some("y" | "z")) {
                rest()
            } else {
                one(x)?
            },
        ),
        (
            "y",
            if matches!(axis, Some("x" | "z")) {
                rest()
            } else {
                one(y)?
            },
        ),
    ]);
    if let Some(z) = if axis == Some("z") {
        Some(v)
    } else {
        v.items().get(2)
    } {
        coords.put("z", one(z)?);
    }
    Ok(F::object([(part, coords)]))
}
pub(super) fn part(input: &F) -> Read<F> {
    Ok(transform(vec![operation(input, input.at("value"))?]))
}
pub(super) fn track(input: &F) -> Read<F> {
    let frames = list(input.at("frames"))?;
    let container = input.at("rule").string("part") == Some("translate")
        && frames.iter().any(|f| {
            axes(f.at("value"))
                .iter()
                .any(|v| v.at("container").number().is_some_and(|x| x != 0.))
        });
    let mut last = None;
    let mut out = Vec::with_capacity(frames.len());
    for f in frames {
        if !yes(f, "previous") {
            last = f.field("value")
        }
        let Some(v) = last else {
            out.push(F::Null);
            continue;
        };
        let op = operation(input, v)?;
        let mut ops = Vec::new();
        if container {
            let [x, y] = axes(v);
            let share = |a: &F| finite(default(a, "container", 0.)? * 100.).map(number);
            ops.push(F::object([(
                "translateInContainer",
                F::object([("x", share(x)?), ("y", share(y)?)]),
            )]));
        }
        ops.push(op);
        out.push(transform(ops));
    }
    Ok(F::List(out))
}
pub(super) fn pivot(input: &F) -> Read<F> {
    let pair = |v: &F| match v.items() {
        [x, y, ..] => Ok([scalar(x)?, scalar(y)?]),
        _ => Err(INVALID.to_string()),
    };
    let [x, y] = pair(input.at("pivot"))?;
    let [ox, oy] = pair(input.at("origin"))?;
    let (x, y) = (finite(x - ox)?, finite(y - oy)?);
    if x == 0. && y == 0. {
        return Ok(F::Null);
    }
    let shift = |x: f64, s: &F| {
        Ok::<_, String>(F::object([(
            "fraction",
            number(finite(x * (1. - scalar(s)?))?),
        )]))
    };
    let mut out = Vec::new();
    for f in list(input.at("frames"))? {
        if yes(input, "rotate") {
            let moved = |sign: f64| -> Read<F> {
                let percent = |a: f64| finite(sign * a * 100.).map(|n| length(n, "percent"));
                Ok(F::object([(
                    "translate",
                    F::object([("x", percent(x)?), ("y", percent(y)?)]),
                )]))
            };
            out.push(transform(vec![
                moved(-1.)?,
                rotation(&F::Null, default(f, "value", 0.)?)?,
                moved(1.)?,
            ]));
        } else if let Some(v) = f.field("value") {
            let [sx, sy] = axes(v);
            out.push(F::List(vec![shift(x, sx)?, shift(y, sy)?]));
        } else {
            out.push(F::Null)
        }
    }
    Ok(F::List(out))
}
