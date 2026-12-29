//! Repeat one measured interval in either direction from the ruler origin.
use super::*;

const UNITS: [(&str, f64, i32); 4] = [
    ("inches", 72., 1),
    ("points", 100., 100),
    ("centimeters", 56.7, 2),
    ("picas", 120., 10),
];
const THICKNESS: f64 = 17.;
const UNDER: f64 = 6.;

fn room(name: &str, dp: f64) -> F {
    F::object([("times", text(name)), ("dp", number(dp))])
}
fn offset(name: &str, dp: f64, plus: f64) -> F {
    let mut v = room(name, dp);
    v.put("plus", number(plus));
    v
}

// The host trims each fraction of the longest tick down to half a point.
fn tick(height: f64, mut left: F) -> Read<F> {
    let longest = THICKNESS - UNDER;
    let part = (1..=12)
        .map(f64::from)
        .find(|p| (p * longest / 6.).floor() / 2. == height)
        .ok_or_else(|| format!("no share of {longest} points is {height}"))?;
    left.put("floor", F::Bool(true));
    let style = F::object([
        ("position", text("absolute")),
        ("left", left),
        ("top", number(0.)),
        ("width", number(1.)),
        ("height", number(height)),
        ("background", text("$rulerLine")),
        ("pixelSnapping", text("none")),
    ]);
    let dynamic = offset("rule-thickness", part / 12., -UNDER * part / 12.);
    Ok(F::object([
        ("name", text("tick")),
        ("source", text("measured")),
        ("style", style),
        (
            "when",
            list([condition(
                &["has:rule-thickness"],
                F::object([("height", dynamic)]),
            )]),
        ),
    ]))
}

fn scale(f: &impl Measurements, (unit, step, by): (&str, f64, i32), before: bool) -> Read<F> {
    let default = unit == "inches";
    let id = if default {
        "ruler".to_owned()
    } else {
        format!("ruler.{unit}")
    };
    let case = f.case(
        &id,
        &["scenes/light/measured/ticks", "scenes/light/measured/digit"],
    )?;
    let ticks = probe(&case, &id, "ticks")?;
    let digit = probe(&case, &id, "digit")?;
    let F::List(ticks) = ticks else {
        return Err("ticks.filter is not a function".into());
    };
    let mut heights = Vec::new();
    for t in ticks {
        if value(t, "x")? < nearest(step) {
            heights.push(value(t, "height")? + 1.);
        }
    }
    let count = (2600. / step).ceil() as i32;
    let labels = (0..count)
        .map(|i| {
            let index = if before { -(i + 1) } else { i };
            text(&(index * by).to_string())
        })
        .collect();
    let from = if before { -step } else { 0. };
    let stride = if before { -step } else { step };
    let mut parts = Vec::new();
    for (index, height) in heights.iter().enumerate() {
        let x = from + index as f64 * step / heights.len() as f64 + 0.5;
        parts.push(tick(*height, offset("item", stride, round(x)))?);
    }
    let style = F::object([
        ("position", text("absolute")),
        (
            "left",
            offset("item", stride, round(from + metric(digit, "x")?.floor())),
        ),
        ("top", offset("rule-thickness", 1., 4. - THICKNESS)),
        ("whiteSpace", text("nowrap")),
        ("fontSize", number(9.)),
        ("lineHeight", number(12.)),
        ("color", text("$label")),
    ]);
    parts.push(F::object([
        ("name", text("number")),
        ("source", text("measured")),
        ("texts", F::List(labels)),
        ("style", style),
    ]));
    let mut only = Vec::new();
    if before {
        only.push(text("has:origin-offset"));
    }
    only.push(if default {
        text("!variant:points|centimeters|picas")
    } else {
        text(&format!("variant:{unit}"))
    });
    Ok(F::object([
        (
            "name",
            if before {
                text(&format!("{unit}-before"))
            } else {
                text(unit)
            },
        ),
        ("only", F::List(only)),
        ("repeat", number(count.into())),
        ("parts", F::List(parts)),
    ]))
}

pub(super) fn ruler(f: &impl Measurements) -> Read<F> {
    let case = f.case("ruler", &["scenes/light/measured/edge"])?;
    let edge = metric(probe(&case, "ruler", "edge")?, "height")?;
    let line = |name: &str, side: &str, height: f64, token: &str| -> Read<F> {
        let color = f.color_field(token, "ruler", name, "color")?;
        Ok(F::object([
            ("name", text(name)),
            ("source", text("measured")),
            (
                "style",
                F::object([
                    ("position", text("absolute")),
                    ("left", number(0.)),
                    ("right", number(0.)),
                    (side, number(0.)),
                    ("height", number(height)),
                    ("background", text(&color)),
                ]),
            ),
        ]))
    };
    let top = line("line", "top", 1., "rulerLine")?;
    let bottom = line("edge", "bottom", edge, "rulerEdge")?;
    let mut scales = Vec::new();
    for before in [false, true] {
        for unit in UNITS {
            scales.push(scale(f, unit, before)?);
        }
    }
    let scale = F::object([
        ("name", text("scale")),
        (
            "style",
            F::object([
                ("position", text("absolute")),
                ("top", number(0.)),
                ("left", room("origin-offset", 1.)),
            ]),
        ),
        ("parts", F::List(scales)),
    ]);
    let view = F::object([
        ("name", text("view")),
        (
            "style",
            F::object([
                ("direction", text("column")),
                ("alignItems", text("stretch")),
            ]),
        ),
        ("slot", text("accessory")),
        ("stretch", F::Bool(true)),
    ]);
    let accessory = F::object([
        ("name", text("accessory")),
        (
            "style",
            F::object([
                ("width", text("fill")),
                ("minHeight", room("accessory-room", 1.)),
                ("direction", text("column")),
                ("alignItems", text("stretch")),
            ]),
        ),
        ("parts", list([view])),
    ]);
    let marks = F::object([
        ("name", text("marks")),
        (
            "style",
            F::object([("position", text("absolute")), ("inset", number(0.))]),
        ),
        ("slot", text("markers")),
    ]);
    let band = |name| {
        F::object([
            ("position", text("relative")),
            ("width", text("fill")),
            ("height", room(name, 1.)),
        ])
    };
    let markers = F::object([
        ("name", text("markers")),
        ("style", band("marker-room")),
        ("parts", list([marks])),
    ]);
    let rule = F::object([
        ("name", text("rule")),
        ("source", text("measured")),
        ("style", band("rule-thickness")),
        ("parts", list([top, bottom, scale])),
    ]);
    let root = F::object([
        ("name", text("ruler")),
        ("source", text("measured")),
        (
            "style",
            F::object([
                ("direction", text("column")),
                ("width", text("fill")),
                ("overflow", text("hidden")),
            ]),
        ),
        ("parts", list([accessory, markers, rule])),
    ]);
    Ok(F::object([
        ("source", text("ruler")),
        (
            "defaults",
            F::object([
                ("rule-thickness", number(THICKNESS)),
                ("marker-room", number(15.)),
                ("accessory-room", number(0.)),
                ("origin-offset", number(0.)),
            ]),
        ),
        (
            "open",
            list([
                note(
                    "has:vertical",
                    "A vertical ruler: its numbers are turned, and it counts from the end where its view begins",
                ),
                note(
                    "slot:markers",
                    "The room for markers grows with a picture that is higher than it",
                ),
            ]),
        ),
        ("root", root),
    ]))
}
fn note(test: &str, what: &str) -> F {
    F::object([("if", words(&[test])), ("what", text(what))])
}

pub(super) fn marker() -> F {
    let mut left = room("location", 1.);
    left.put(
        "plus",
        F::object([("times", text("origin")), ("by", number(-1.))]),
    );
    let icon = F::object([
        ("name", text("icon")),
        ("only", words(&["has:location"])),
        ("slot", text("icon")),
    ]);
    let root = F::object([
        ("name", text("marker")),
        ("source", text("measured")),
        (
            "style",
            F::object([
                ("position", text("absolute")),
                ("bottom", room("lift", -1.)),
            ]),
        ),
        (
            "when",
            list([condition(&["has:location"], F::object([("left", left)]))]),
        ),
        ("parts", list([icon])),
    ]);
    F::object([
        ("source", text("ruler")),
        (
            "defaults",
            F::object([("origin", number(0.)), ("lift", number(0.))]),
        ),
        (
            "open",
            list([note(
                "!has:location",
                "The place of a marker unless the app gives one",
            )]),
        ),
        ("root", root),
    ])
}
