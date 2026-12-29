//! AppKit paints determinate arcs by measured size and stroke. For an
//! indeterminate ring each spoke keeps its own sequence of opacity steps.
use super::*;
const REGULAR: &str = "progress-ring.determinate-regular";
const SPINNER: &str = "progress-ring-at-10-regular-indeterminate";
fn size_test(size: &str) -> String {
    format!("size:{}", crate::marks::size_name(size))
}
fn square(n: f64) -> F {
    F::object([("square", number(n))])
}

#[derive(Clone, Copy, PartialEq)]
struct Arc {
    size: f64,
    stroke: f64,
}
fn arcs(f: &impl Measurements, groups: &[(Arc, Vec<&str>)]) -> Read<Vec<F>> {
    let mut parts = Vec::new();
    for (arc, sizes) in groups {
        // A group containing regular also handles sizes with no explicit override.
        let tests = if sizes.contains(&"regular") {
            vec![
                groups
                    .iter()
                    .filter(|(_, names)| !names.contains(&"regular"))
                    .flat_map(|(_, names)| names)
                    .map(|name| text(&format!("!{}", size_test(name))))
                    .collect::<Vec<_>>(),
            ]
        } else {
            sizes
                .iter()
                .map(|name| vec![text(&size_test(name))])
                .collect()
        };
        for test in tests {
            let mut only = vec![text("!indeterminate")];
            only.extend(test);
            for (name, token, key, to) in [
                ("track", "ringRest", "rest", number(1.)),
                (
                    "filled",
                    "ringFilled",
                    "filled",
                    F::object([("times", text("value")), ("by", number(1.))]),
                ),
            ] {
                let style = F::object([
                    ("position", text("absolute")),
                    ("left", number(0.)),
                    ("top", number(0.)),
                    ("square", text("100%")),
                    ("color", text(&f.color(token, REGULAR, key)?)),
                ]);
                let path = F::object([
                    ("size", number(arc.size)),
                    ("stroke", number(arc.stroke)),
                    ("from", number(0.)),
                    ("round", F::Bool(true)),
                    ("to", to),
                ]);
                parts.push(F::object([
                    ("name", text(name)),
                    ("source", text("measured")),
                    ("only", F::List(only.clone())),
                    ("style", style),
                    ("arc", path),
                ]));
            }
        }
    }
    Ok(parts)
}
fn steps(frames: &[F], duration: f64) -> F {
    let timing = F::object([
        ("durationMs", number(duration * 1000.)),
        ("iterations", text("infinite")),
    ]);
    let easing = F::object([
        ("kind", text("steps")),
        ("count", number(1.)),
        ("position", text("jumpEnd")),
    ]);
    let frames = frames
        .iter()
        .enumerate()
        .map(|(i, opacity)| {
            let offset = nearest(i as f64 / frames.len() as f64 * 1e6) / 1e6;
            F::object([
                ("offset", number(offset)),
                ("style", F::object([("opacity", opacity.clone())])),
                ("easing", easing.clone()),
            ])
        })
        .collect();
    list([F::object([
        ("timing", timing),
        ("keyframes", F::List(frames)),
    ])])
}
fn spokes(motion: &F) -> Read<F> {
    let duration = value(motion, "duration")?;
    let rect = motion.at("spoke");
    let percent = |share: f64| text(&format!("{}%", nearest(share * 1e4) / 100.));
    let y = value(rect, "y")?;
    let height = value(rect, "height")?;
    let rows = motion.at("opacities").items();
    let mut parts = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let frames = row.items();
        let angle = i as f64 * 360. / rows.len() as f64;
        let style = F::object([
            ("position", text("absolute")),
            ("left", percent(value(rect, "x")?)),
            ("top", percent(y)),
            ("width", percent(value(rect, "width")?)),
            ("height", percent(height)),
            ("borderRadius", number(999.)),
            ("background", text("$spinnerInk")),
            ("transform", F::object([("rotate", number(angle))])),
            ("transformOriginY", percent((0.5 - y) / height)),
            ("opacity", frames.first().cloned().unwrap_or(F::Null)),
        ]);
        parts.push(F::object([
            ("name", text("spoke")),
            ("source", text("measured")),
            ("style", style),
            ("moves", steps(frames, duration)),
        ]));
    }
    Ok(F::List(parts))
}
fn spinner(f: &impl Measurements, case: &F) -> Read<F> {
    let motion = case.at("motion");
    let share = motion
        .at("opacities")
        .items()
        .first()
        .and_then(|row| row.items().first())
        .and_then(F::number)
        .ok_or("Cannot read properties of undefined (reading '0')")?;
    let red = |s: &str| f64::from(channels(s)[0]);
    let seen = |scheme: &str| {
        case.at("scenes")
            .at(scheme)
            .at("measured")
            .string("spoke")
            .map(red)
            .ok_or_else(|| format!("{SPINNER} has no spoke in {scheme}"))
    };
    let window = f.appkit_window()?;
    let ink = |scheme: &str, base: &str| -> Read<F> {
        let value = nearest((seen(scheme)? - red(base) * (1. - share)) / share).min(255.) as i32;
        let channel = if value < 0 {
            format!("-{:x}", -value)
        } else {
            format!("{value:02x}")
        };
        Ok(text(&format!("#{}", channel.repeat(3))))
    };
    f.add(
        "spinnerInk",
        F::object([
            ("light", ink("light", &window[0])?),
            ("dark", ink("dark", &window[1])?),
            ("source", text("measured")),
        ]),
    )?;
    let ground = red(&window[0]);
    let dim = round((ground - seen("light-inactive")?) / (ground - seen("light")?));
    let when = list([condition(
        &["inactive"],
        F::object([("opacity", number(dim))]),
    )]);
    Ok(F::object([
        ("name", text("spokes")),
        ("source", text("measured")),
        ("only", words(&["indeterminate"])),
        ("style", F::object([("inset", number(0.))])),
        ("when", when),
        ("parts", spokes(motion)?),
    ]))
}
pub(super) fn ring(f: &impl Measurements) -> Read<F> {
    let read = |id: &str| f.case(id, &["geometry/frame", "scenes/light/measured/stroke"]);
    let regular = read(REGULAR)?;
    let width = value(frame(&regular), "width")?;
    let mut cases = Vec::new();
    let mut when = Vec::new();
    let mut plain = Vec::new();
    for name in SIZES {
        let id = format!("progress-ring.determinate-{name}");
        let case = if name == "regular" {
            regular.clone()
        } else {
            read(&id)?
        };
        let size = value(frame(&case), "width")?;
        if size == width {
            plain.push(text(&crate::marks::size_name(name)))
        } else {
            when.push(condition(&[&size_test(name)], square(size)))
        }
        cases.push((name, id, case, size));
    }
    plain.push(text("determinate"));
    let mut groups: Vec<(Arc, Vec<&str>)> = Vec::new();
    for (name, id, case, size) in cases {
        let stroke = round(value(probe(&case, &id, "stroke")?, "height")?);
        let arc = Arc { size, stroke };
        if let Some((_, names)) = groups.iter_mut().find(|(other, _)| *other == arc) {
            names.push(name)
        } else {
            groups.push((arc, vec![name]))
        }
    }
    let mut parts = arcs(f, &groups)?;
    let spinning = f.case(SPINNER, &["geometry/frame", "motion", "scenes"])?;
    if value(frame(&spinning), "width")? != width {
        return Err("the spinner is not as large as the ring".into());
    }
    for name in SIZES {
        if name == "regular" {
            continue;
        }
        let case = f.case(
            &format!("progress-ring-at-10-{name}-indeterminate"),
            &["geometry/frame"],
        )?;
        let size = value(frame(&case), "width")?;
        if size != width {
            when.push(condition(
                &["indeterminate", &size_test(name)],
                square(size),
            ))
        }
    }
    parts.push(spinner(f, &spinning)?);
    let defaults = F::object([
        ("minimum", number(0.)),
        ("maximum", number(100.)),
        ("value", number(0.)),
    ]);
    let style = F::object([("position", text("relative")), ("square", number(width))]);
    Ok(F::object([
        ("source", text("progress")),
        ("defaults", defaults),
        ("plain", F::List(plain)),
        (
            "root",
            F::object([
                ("name", text("ring")),
                ("source", text("measured")),
                ("style", style),
                ("when", F::List(when)),
                ("parts", F::List(parts)),
            ]),
        ),
    ]))
}
