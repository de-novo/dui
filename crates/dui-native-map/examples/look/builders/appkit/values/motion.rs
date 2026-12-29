//! Interpret recorded Core Animation groups without flattening away the
//! enclosing repeat duration or changing the order of matching tracks.
use super::*;
#[derive(Clone, Copy)]
struct Track<'a> {
    animation: &'a F,
    period: f64,
}
fn collect<'a>(node: &'a F, period: f64, key: &str, out: &mut Vec<Track<'a>>) -> Read<()> {
    if let Some(children) = node.field("animations") {
        let repeat = node.at("repeats");
        let length = if repeat == &F::Bool(true)
            || repeat.number().is_some_and(|n| n != 0.)
            || repeat.text().is_some_and(|s| !s.is_empty())
        {
            value(node, "duration")?
        } else {
            period
        };
        for child in children.items() {
            collect(child, length, key, out)?
        }
    } else if node
        .string("key")
        .ok_or("Cannot read properties of undefined (reading 'replaceAll')")?
        .replace("sublayers.@index(0)", "")
        .replace('.', "")
        == key
    {
        out.push(Track {
            animation: node,
            period,
        });
    }
    Ok(())
}
fn tracks<'a>(case: &'a F, key: &str) -> Read<Vec<Track<'a>>> {
    let motion = case.at("motion").at("animation");
    let mut out = Vec::new();
    collect(motion, value(motion, "duration")?, key, &mut out)?;
    if out.is_empty() {
        return Err(format!("no motion of {key}"));
    }
    Ok(out)
}

fn moves(tracks: &[Track], only: &[&str], style: impl Fn(&F) -> Read<F>) -> Read<F> {
    let period = tracks.first().ok_or("missing motion track")?.period;
    let mut frames = Vec::new();
    for track in tracks {
        let a = track.animation;
        let begin = a.at("begin").number().unwrap_or(0.);
        let duration = value(a, "duration")?;
        let easing = if a.string("mode") == Some("discrete") {
            Some(F::object([
                ("kind", text("steps")),
                ("count", number(1.)),
                ("position", text("jumpEnd")),
            ]))
        } else if let Some(curve) = a.field("curve")
            && curve != &list([number(0.), number(0.), number(1.), number(1.)])
        {
            Some(F::object([
                ("kind", text("cubicBezier")),
                ("points", curve.clone()),
            ]))
        } else {
            None
        };
        let default = [number(0.), number(1.)];
        let times = a.field("times").map(F::items).unwrap_or(&default);
        for (i, v) in a.at("values").items().iter().enumerate() {
            let offset = times
                .get(i)
                .and_then(F::number)
                .map(|t| number(nearest((begin + t * duration) / period * 1e6) / 1e6))
                .unwrap_or(F::Null);
            let mut frame = F::object([("offset", offset), ("style", style(v)?)]);
            if let Some(easing) = &easing {
                frame.put("easing", easing.clone())
            }
            frames.push(frame)
        }
    }
    let mut out = F::object([]);
    if !only.is_empty() {
        out.put("only", words(only))
    }
    out.put(
        "timing",
        F::object([
            ("durationMs", number(round(period * 1000.))),
            ("iterations", text("infinite")),
        ]),
    );
    out.put("keyframes", F::List(frames));
    Ok(out)
}

fn scaled(v: &F) -> Read<F> {
    let scale = F::object([("x", v.at("scaleX").clone()), ("y", v.at("scaleY").clone())]);
    Ok(F::object([(
        "transform",
        F::object([
            ("kind", text("transforms")),
            ("operations", list([F::object([("scale", scale)])])),
        ]),
    )]))
}
fn gradient(glow: &F, opacity: &F) -> Read<F> {
    let mut stops = Vec::new();
    for i in 0..2 {
        let amount = opacity
            .items()
            .get(i)
            .and_then(F::number)
            .ok_or("missing glow opacity")?;
        let pos = glow
            .at("stops")
            .items()
            .get(i)
            .and_then(F::number)
            .ok_or("missing glow stop")?;
        let start = F::object([("value", number(pos * 100.)), ("unit", text("percent"))]);
        stops.push(F::object([
            ("color", text(&format!("$progressFilled/{amount}"))),
            ("start", start),
        ]));
    }
    let paint = F::object([
        ("kind", text("linearGradient")),
        ("angle", number(270.)),
        ("stops", F::List(stops)),
    ]);
    Ok(F::object([(
        "fillLayers",
        F::object([
            ("kind", text("fillLayers")),
            ("layers", list([F::object([("paint", paint)])])),
        ]),
    )]))
}
fn first(v: &F) -> Read<&F> {
    v.items()
        .first()
        .ok_or_else(|| "missing animation value".into())
}
fn across(case: &F, only: &[&str]) -> Read<F> {
    let pos = tracks(case, "positionx")?[0];
    let end = pos.animation.at("values").items().get(1);
    moves(&[pos], only, |v| {
        let left = if Some(v) == end {
            let offset =
                round(v.number().ok_or("missing position")? - value(frame(case), "width")?);
            F::object([("percent", number(100.)), ("plus", number(offset))])
        } else {
            v.clone()
        };
        Ok(F::object([("left", left)]))
    })
}
fn read(f: &impl Measurements, name: &str) -> Read<F> {
    let extent = if name == "regular" { 60 } else { 350 };
    f.case(
        &format!("progress-bar-at-{extent}-{name}-indeterminate"),
        &["geometry/frame", "motion"],
    )
}
fn position(case: &F) -> Read<&F> {
    Ok(tracks(case, "positionx")?[0].animation.at("values"))
}

pub(super) fn moving(f: &impl Measurements, place: &Sized) -> Read<F> {
    let regular = read(f, "regular")?;
    let pill = first(regular.at("motion").at("layers"))?;
    let glow = first(pill.at("layers"))?;
    let start = sized(|size| {
        let case = read(f, size)?;
        Ok(F::object([("left", first(position(&case)?)?.clone())]))
    })?;
    let width = tracks(&regular, "boundssizewidth")?;
    let colors = tracks(&regular, "colors")?;
    let mut transforms = tracks(&regular, "transform")?;
    transforms.sort_by(|a, b| b.period.total_cmp(&a.period));
    let [mirror, shape, ..] = transforms.as_slice() else {
        return Err("Cannot read properties of undefined (reading 'values')".into());
    };
    let mut pill_moves = vec![moves(&[*shape], &[], scaled)?];
    let mut other = None;
    let mut names = Vec::new();
    let usual = position(&regular)?;
    for size in SIZES {
        let case = read(f, size)?;
        if position(&case)? != usual {
            names.push(crate::marks::size_name(size));
            other.get_or_insert(case);
        }
    }
    if let Some(case) = other {
        let test = format!("size:{}", names.join("|"));
        pill_moves.push(across(&regular, &[&format!("!{test}")])?);
        pill_moves.push(across(&case, &[&test])?);
    } else {
        pill_moves.push(across(&regular, &[])?)
    }
    let fill = |v: &F| gradient(glow, v);
    let glow_style = overlay(
        F::object([
            ("position", text("absolute")),
            ("top", number(0.)),
            ("bottom", number(0.)),
            ("left", number(0.)),
            ("width", glow.at("width").clone()),
            ("borderRadius", text("inherit")),
        ]),
        &fill(first(colors[0].animation.at("values"))?)?,
    );
    let glow_moves = list([
        moves(&width, &[], |v| Ok(F::object([("width", v.clone())])))?,
        moves(&colors, &[], fill)?,
    ]);
    let shine = F::object([
        ("name", text("glow")),
        ("source", text("measured")),
        ("style", glow_style),
        ("moves", glow_moves),
    ]);
    let pill_style = F::object([
        ("position", text("absolute")),
        ("top", number(0.)),
        ("bottom", number(0.)),
        ("width", pill.at("width").clone()),
        ("borderRadius", text("inherit")),
        ("transformOriginX", text("0%")),
    ]);
    let style = overlay(
        overlay(pill_style, &scaled(first(shape.animation.at("values"))?)?),
        &start.regular,
    );
    let part = F::object([
        ("name", text("pill")),
        ("source", text("measured")),
        ("style", style),
        ("when", F::List(start.entries)),
        ("moves", F::List(pill_moves)),
        ("parts", list([shine])),
    ]);
    Ok(F::object([
        ("name", text("way")),
        ("source", text("measured")),
        ("only", words(&["indeterminate"])),
        ("style", hidden(place)),
        ("when", F::List(place.entries.clone())),
        ("moves", list([moves(&[*mirror], &[], scaled)?])),
        ("parts", list([part])),
    ]))
}
