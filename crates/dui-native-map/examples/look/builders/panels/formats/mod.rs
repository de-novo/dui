//! The formatting sheet stands eight points inside a 402 point phone screen.
use super::*;
mod cells;
mod icons;
mod well;
const ID: &str = "text-format-panel";
const SCALE: f64 = 386. / 402.;
const GAP: f64 = 14. * SCALE;
const HIGH: f64 = 45. * SCALE;
const SIDE: f64 = 16. * SCALE;
const HEAD: f64 = 65.34;
const SPACING: f64 = -0.08;
fn small(v: f64) -> F {
    number(round(v * SCALE))
}
fn selected(key: &str) -> F {
    list([condition(
        &[key],
        F::object([("background", text("$tint")), ("color", text("#ffffff"))]),
    )])
}
fn holder(grow: f64) -> F {
    F::object([
        ("shrink", number(1.)),
        ("flexBasis", number(0.)),
        ("minWidth", number(0.)),
        ("height", number(HIGH)),
        ("grow", number(grow)),
    ])
}
fn component(f: &impl Measurements, key: &str, wide: bool) -> Read<F> {
    if key == "text-color" {
        let style = F::object([
            ("width", text("fill")),
            ("height", text("fill")),
            ("alignItems", text("center")),
            ("justifyContent", text("center")),
        ]);
        return Ok(F::object([
            ("name", text("color")),
            ("style", style),
            ("parts", list([well::build(f)?])),
        ]));
    }
    let style = F::object([
        ("grow", number(1.)),
        ("shrink", number(1.)),
        ("minWidth", number(0.)),
        ("height", text("fill")),
        ("marginX", number(round(GAP / 2.))),
        ("gap", number(round(SCALE))),
    ]);
    Ok(F::object([
        ("name", text("group")),
        ("style", style),
        ("parts", F::List(cells::build(f, key, wide)?)),
    ]))
}
pub(super) fn item(f: &impl Measurements) -> Read<F> {
    let open = list([
        F::object([
            (
                "what",
                text("The size that iOS picks for a component of automatic size"),
            ),
            ("if", words(&["!size:mini|small|regular|large|extra-large"])),
        ]),
        F::object([
            (
                "what",
                text("Which buttons a component shows in a size that the pictures do not hold"),
            ),
            (
                "if",
                words(&["size:mini|regular|large", "variant:font-attributes"]),
            ),
        ]),
    ]);
    let mut when = Vec::new();
    for (i, size) in ["mini", "small", "regular", "large", "extra-large"]
        .into_iter()
        .enumerate()
    {
        when.push(condition(
            &[&format!("size:{size}")],
            F::object([("grow", number((i + 1) as f64))]),
        ));
    }
    let mut parts = Vec::new();
    for key in [
        "text-color",
        "font-attributes",
        "font-picker",
        "font-size",
        "font-point-size",
        "text-alignment",
        "alignment-and-justification",
        "indentation",
        "line-height",
        "list-styles",
        "highlight",
        "highlight-picker",
    ] {
        let variant = format!("variant:{key}");
        if key == "font-attributes" {
            for (wide, size) in [
                (true, "size:large|extra-large"),
                (false, "!size:large|extra-large"),
            ] {
                let mut part = component(f, key, wide)?;
                part.put("only", words(&[&variant, size]));
                parts.push(part);
            }
        } else {
            let mut part = component(f, key, false)?;
            part.put("only", words(&[&variant]));
            parts.push(part);
        }
    }
    let root = F::object([
        ("name", text("place")),
        ("source", text("measured")),
        ("style", holder(3.)),
        ("when", F::List(when)),
        ("parts", F::List(parts)),
    ]);
    Ok(F::object([
        ("source", text("formats")),
        ("open", open),
        ("root", root),
    ]))
}

pub(super) fn row() -> F {
    let style = F::object([
        ("width", text("fill")),
        ("height", number(round(HIGH))),
        ("shrink", number(0.)),
        ("marginBottom", number(round(GAP))),
    ]);
    let root = F::object([
        ("name", text("row")),
        ("source", text("measured")),
        ("style", style),
        ("slot", text("content")),
    ]);
    F::object([("source", text("formats")), ("root", root)])
}
pub(super) fn style() -> F {
    let defaults = F::object([("font-size", number(17.)), ("font-weight", number(400.))]);
    let font_size = F::object([("times", text("font-size")), ("dp", number(SCALE))]);
    let style = F::object([
        ("position", text("relative")),
        ("left", number(round(GAP / 2.))),
        ("height", number(round(HIGH))),
        ("paddingX", small(17.)),
        ("borderRadius", number(round(HIGH / 2.))),
        ("alignItems", text("center")),
        ("shrink", number(0.)),
        ("fontSize", font_size),
        ("fontWeight", F::object([("times", text("font-weight"))])),
        ("letterSpacing", number(SPACING)),
        ("whiteSpace", text("nowrap")),
    ]);
    let root = F::object([
        ("name", text("style")),
        ("source", text("measured")),
        ("style", style),
        ("when", selected("selected")),
        ("slot", text("label")),
    ]);
    F::object([
        ("source", text("formats")),
        ("defaults", defaults),
        ("root", root),
    ])
}
fn header(f: &impl Measurements) -> Read<F> {
    let lower = value(&f.case(ID, &["lower"])?, "lower")?;
    let font = F::object([
        ("position", text("absolute")),
        ("left", number(round(SIDE))),
        ("top", number(round(22.59 - lower))),
        ("fontSize", small(21.)),
        ("letterSpacing", number(SPACING)),
        ("lineHeight", small(25.33)),
        ("fontWeight", number(600.)),
        ("whiteSpace", text("nowrap")),
        ("color", text("$formatInk")),
    ]);
    let title = F::object([
        ("name", text("title")),
        ("text", text("Format")),
        ("style", font),
    ]);
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(328.39)),
        ("top", number(round(13.63 - lower))),
        ("width", number(42.25)),
        ("height", number(42.25)),
        ("borderRadius", number(round(42.25 / 2.))),
        ("background", paint(f, "formatClose", ID, "close", None)?),
        (
            "color",
            paint(f, "formatCross", ID, "cross", Some("color"))?,
        ),
    ]);
    let mark = sample(f, ID, "cross")?;
    let cross = placed(
        f,
        "format-cross",
        &mark,
        shape(&mark, "cross")?,
        328.39,
        13.63,
    )?;
    let close = F::object([
        ("name", text("close")),
        ("style", style),
        ("parts", list([cross])),
    ]);
    let style = F::object([
        ("position", text("relative")),
        ("height", number(HEAD)),
        ("shrink", number(0.)),
    ]);
    Ok(F::object([
        ("name", text("header")),
        ("style", style),
        ("parts", list([title, close])),
    ]))
}
fn rows(f: &impl Measurements) -> Read<F> {
    let mut rows = Vec::new();
    for group in [
        &[("font-attributes", 5.), ("text-color", 1.)][..],
        &[
            ("font-picker", 3.),
            ("font-point-size", 2.),
            ("highlight", 1.),
        ],
        &[("text-alignment", 3.), ("list-styles", 3.)],
    ] {
        let mut parts = Vec::new();
        for &(key, grow) in group {
            let part = component(f, key, grow == 5.)?;
            parts.push(F::object([
                ("name", text("place")),
                ("style", holder(grow)),
                ("parts", list([part])),
            ]));
        }
        let style = F::object([
            ("height", number(round(HIGH))),
            ("marginBottom", number(round(GAP))),
        ]);
        rows.push(F::object([
            ("name", text("row")),
            ("only", words(&["!slot:content"])),
            ("style", style),
            ("parts", F::List(parts)),
        ]));
    }
    rows.push(F::object([
        ("name", text("given")),
        ("only", words(&["slot:content"])),
        ("style", column()),
        ("slot", text("content")),
    ]));
    let style = F::object([
        ("direction", text("column")),
        ("paddingX", number(round(SIDE - GAP / 2.))),
    ]);
    Ok(F::object([
        ("name", text("rows")),
        ("style", style),
        ("parts", F::List(rows)),
    ]))
}
pub(super) fn panel(f: &impl Measurements) -> Read<F> {
    apart(f, "formatInk", ID, "words.title")?;
    f.panel_color("formatGroup", ID, "group", None, true)?;
    apart(f, "formatSecond", ID, "discLines")?;
    apart(
        f,
        "formatSecondChosen",
        "text-format-panel-marked",
        "discLines",
    )?;
    apart(f, "formatArrow", ID, "open")?;
    let mut style = extend(
        F::object([("width", text("fill")), ("direction", text("column"))]),
        corners(38., 62.),
    );
    style.put("color", text("$formatInk"));
    style.put("paddingBottom", number(round(48. - GAP)));
    style.put("background", paint(f, "formatSheet", ID, "sheet", None)?);
    style.put("boxShadow", text(&rim(f, "formatRim", ID, "rim")?));
    let root = F::object([
        ("name", text("sheet")),
        ("source", text("measured")),
        ("style", style),
        ("parts", list([header(f)?, rows(f)?])),
    ]);
    let hands = words(&[
        "number:bold",
        "number:italic",
        "number:underline",
        "number:strikethrough",
        "number:alignment",
        "number:list",
    ]);
    let open = list([gap(
        &[],
        "The glass material: its blur and its shadow; one measured fill is drawn, with the light along its edge",
    )]);
    Ok(F::object([
        ("source", text("formats")),
        ("hands", hands),
        ("open", open),
        ("root", root),
    ]))
}
