//! Android and Flutter draw a slice of an ellipse. The chord spans
//! thirty degrees on each side of its center; the glow recedes in 600 ms.
use super::*;
use crate::motion::curves;
use bars::{absolute, amount, pixels, property, scale};

fn percent(n: f64) -> F {
    obj([
        ("kind", text("length")),
        ("value", number(100. * n)),
        ("unit", text("percent")),
    ])
}
fn ellipse(radius: f64, depth: f64, across: bool, far: bool) -> F {
    let share = |n| obj([("value", number(n * 100.)), ("unit", text("percent"))]);
    let middle = if far { 1. / depth } else { 1. - 1. / depth };
    let (rx, ry, cx, cy) = if across {
        (1. / depth, radius, middle, 0.5)
    } else {
        (radius, 1. / depth, 0.5, middle)
    };
    let align = |n| obj([("alignment", number(n))]);
    let center = obj([("x", align(cx)), ("y", align(cy))]);
    let ellipse = obj([
        ("radiusX", share(rx)),
        ("radiusY", share(ry)),
        ("center", center),
    ]);
    let clip = obj([("shape", obj([("ellipse", ellipse)]))]);
    obj([("kind", text("clipShape")), ("clips", F::List(vec![clip]))])
}

fn slice(v: &F, across: bool, far: bool) -> Read<F> {
    let side = v.string("side").ok_or(INVALID)?;
    let radius = get(v.at("glow"), "radius")?;
    let depth = 1. - 3_f64.sqrt() / 2.;
    let reach = radius * depth;
    if reach <= 0. {
        return Err(INVALID.into());
    }
    let color = obj([("kind", text("color")), ("value", v.at("color").clone())]);
    let style = vec![
        absolute(),
        property(side, pixels(default(v, "inset", 0.)?)),
        property(if across { "top" } else { "left" }, pixels(0.)),
        property(if across { "height" } else { "width" }, percent(1.)),
        property(
            "aspectRatio",
            amount(if across { reach } else { finite(1. / reach)? }),
        ),
        property(
            if across { "maxWidth" } else { "maxHeight" },
            percent(reach),
        ),
        property("background", color),
        property("clipShape", ellipse(radius, depth, across, far)),
        property(
            if across {
                "transformOriginX"
            } else {
                "transformOriginY"
            },
            percent(if far { 1. } else { 0. }),
        ),
        property("opacity", amount(0.)),
    ];
    Ok(obj([
        ("id", text(&format!("glow-{side}"))),
        ("place", text("inside")),
        ("style", F::List(style)),
    ]))
}

pub(super) fn run(v: &F) -> Read<F> {
    let (axis, sign) = edges::edge(v)?;
    let across = axis == "x";
    let rule = v.at("glow");
    let speed = get(v, "velocity")?.abs().clamp(100., 10000.);
    let exact = 0.15 + 0.02 * speed;
    let ms = if yes(rule, "wholeMs") {
        exact.round()
    } else {
        exact
    };
    let [least, most] = rule.at("opacity").items() else {
        return Err(INVALID.into());
    };
    let (least, most) = (scalar(least)?, scalar(most)?);
    let easing = curves::read(
        v.string("platform").unwrap_or_default(),
        rule.at("curve"),
        0,
    )?;
    let track = |name, values: [F; 3]| {
        let frames = [0., ms / (ms + 600.), 1.]
            .into_iter()
            .zip(values)
            .map(|(offset, value)| {
                let mut key = obj([("offset", number(offset)), ("value", value)]);
                if offset < 1. {
                    key.put("easing", easing.clone());
                }
                key
            })
            .collect();
        obj([("property", text(name)), ("keyframes", F::List(frames))])
    };
    let size = (0.025 + 7.5e-7 * speed * speed).min(1.);
    let resize = |n| if across { scale(n, 1.) } else { scale(1., n) };
    let tracks = vec![
        track("transform", [resize(0.), resize(size), resize(0.)]),
        track(
            "opacity",
            [
                amount(least),
                amount((speed * 0.00006).max(least).min(most)),
                amount(0.),
            ],
        ),
    ];
    Ok(obj([
        ("part", slice(v, across, sign < 0.)?),
        ("timing", timing(ms + 600., "none")),
        ("tracks", F::List(tracks)),
    ]))
}
