//! Scrubber selection and arrow geometry measured outside the Touch Bar.
use super::*;
use dui_native_map::foundation::number::js_text;

const BACKED: &str = "carousel.outlined-backed";
const ARROWS: &str = "carousel.outlined-arrows";
const HAS_ARROWS: &str = "has:arrows";

fn dark<'a>(case: &'a F, name: &str) -> Read<&'a F> {
    case.at("scenes")
        .at("dark")
        .at("measured")
        .field(name)
        .ok_or_else(|| format!("{BACKED} has no {name} in dark"))
}
fn scalar(case: &F, name: &str) -> Read<f64> {
    dark(case, name)?
        .number()
        .map(round)
        .ok_or_else(|| format!("missing numeric field {name}"))
}

// Expand the mark to whole points without moving its path within the button.
fn mark_style(f: &impl Measurements, mark: &F, key: &str, side: &str, origin: f64) -> Read<F> {
    let mut shape = panels::directed_shape(mark, "sideChevron", side)?;
    let [x, w, dx, _] = crate::marks::whole(metric(mark, "x")? - origin, metric(mark, "width")?);
    let [y, h, dy, _] = crate::marks::whole(metric(mark, "y")?, metric(mark, "height")?);
    let view = [-dx, -dy, w, h].map(|n| js_text(round(n))).join(" ");
    shape.put("viewBox", text(&view));
    f.register_glyph(key, shape)?;
    Ok(F::object([
        ("position", text("absolute")),
        ("left", number(x)),
        ("top", number(y)),
        ("width", number(w)),
        ("height", number(h)),
        (
            "color",
            F::Text(f.color_field("scrubberMark", ARROWS, "arrowInk", "color")?),
        ),
    ]))
}

fn button(f: &impl Measurements, case: &F, line: &F, corner: f64, left: bool) -> Read<F> {
    let (side, edge, outer, key) = if left {
        ("left", "right", "Left", "arrowInk")
    } else {
        ("right", "left", "Right", "arrowEndInk")
    };
    let mark = probe(case, ARROWS, key)?;
    let width = metric(line, "width")?;
    let x = metric(line, "x")?;
    let origin = if left {
        0.
    } else {
        value(frame(case), "width")? - x - width
    };
    let base = |side: &str, w: f64, token: &str, name: &str| -> Read<F> {
        Ok(F::object([
            ("position", text("absolute")),
            (side, number(0.)),
            ("top", number(0.)),
            ("bottom", number(0.)),
            ("width", number(w)),
            (
                "background",
                F::Text(f.color_field(token, ARROWS, name, "color")?),
            ),
        ]))
    };
    let mut style = base(side, x + width, "scrubberButton", "arrow")?;
    for end in ["Top", "Bottom"] {
        style.put(&format!("border{end}{outer}Radius"), number(corner));
    }
    let line = F::object([
        ("name", text(&format!("{side}-line"))),
        ("source", text("measured")),
        ("style", base(edge, width, "scrubberLine", "arrowLine")?),
    ]);
    let glyph = format!("scrubber-{side}");
    let arrow = F::object([
        ("name", text(&format!("{side}-mark"))),
        ("source", text("measured")),
        ("glyph", text(&glyph)),
        ("style", mark_style(f, mark, &glyph, side, origin)?),
    ]);
    Ok(F::object([
        ("name", text(&format!("{side}-button"))),
        ("source", text("measured")),
        ("only", words(&[HAS_ARROWS])),
        ("style", style),
        ("parts", list([line, arrow])),
    ]))
}

pub(super) fn strip(f: &impl Measurements) -> Read<F> {
    let arrows = f.case(
        ARROWS,
        &[
            "geometry/frame",
            "scenes/light/measured/arrowLine",
            "scenes/light/measured/arrowInk",
            "scenes/light/measured/arrowEndInk",
        ],
    )?;
    let line = probe(&arrows, ARROWS, "arrowLine")?;
    let inset = metric(line, "x")? + metric(line, "width")?;
    let chosen = f.case("carousel-chosen", &["geometry/frame"])?;
    let corner = nearest(scalar(
        &f.case(BACKED, &["scenes/dark/measured/corner"])?,
        "corner",
    )?);
    let style = F::object([
        ("position", text("relative")),
        ("overflow", text("hidden")),
        ("alignItems", text("stretch")),
        ("width", text("fill")),
        ("height", number(value(frame(&chosen), "height")?)),
    ]);
    let background = slot(
        "background",
        F::object([
            ("position", text("absolute")),
            ("left", number(0.)),
            ("top", number(0.)),
            ("right", number(0.)),
            ("bottom", number(0.)),
            ("overflow", text("hidden")),
            ("borderRadius", number(corner)),
        ]),
    );
    let when = list([
        condition(
            &["has:share"],
            F::object([("grow", number(1.)), ("minWidth", number(0.))]),
        ),
        condition(
            &[HAS_ARROWS],
            F::object([
                ("marginStart", number(inset)),
                ("marginEnd", number(inset)),
                ("overflow", text("hidden")),
            ]),
        ),
    ]);
    let items = F::object([
        ("name", text("items")),
        (
            "style",
            F::object([
                ("alignItems", text("stretch")),
                (
                    "gap",
                    F::object([("times", text("gap")), ("dp", number(1.))]),
                ),
            ]),
        ),
        ("when", when),
        ("slot", text("content")),
    ]);
    let parts = list([
        background,
        items,
        button(f, &arrows, line, corner, true)?,
        button(f, &arrows, line, corner, false)?,
    ]);
    let root = F::object([
        ("name", text("strip")),
        ("source", text("measured")),
        ("style", style),
        ("parts", parts),
    ]);
    let open = list([
        F::object([
            ("if", words(&[HAS_ARROWS])),
            (
                "what",
                text(
                    "The arrow of a button is our own drawing from plain geometry at the measured box and stroke; the symbol AppKit draws has its own curves",
                ),
            ),
        ]),
        F::object([(
            "what",
            text(
                "The strip of a scrubber that is not at its start is not modelled: its first item stands at the start",
            ),
        )]),
        F::object([
            ("if", words(&["variant:filled"])),
            (
                "what",
                text(
                    "AppKit draws nothing for a rounded selection background outside of the Touch Bar",
                ),
            ),
        ]),
    ]);
    Ok(F::object([
        ("source", text("scrubber")),
        (
            "hands",
            words(&["variant", "number:item-width", "number:share"]),
        ),
        ("plain", words(&["outlined"])),
        ("defaults", F::object([("gap", number(0.))])),
        ("open", open),
        ("root", root),
    ]))
}

pub(super) fn item(f: &impl Measurements) -> Read<F> {
    // The white border is only distinguishable in the dark scene.
    let case = f.case(
        BACKED,
        &[
            "scenes/dark/measured/ring",
            "scenes/dark/measured/ringInside",
            "scenes/dark/measured/ringOutside",
            "scenes/dark/measured/ringStart",
        ],
    )?;
    let white = dark(&case, "ring")?;
    let inside = dark(&case, "ringInside")?;
    let outside = dark(&case, "ringOutside")?;
    let width = metric(outside, "width")?;
    let radius = nearest(scalar(&case, "ringStart")? - (metric(outside, "x")? + width));
    let light = f.color_field("scrubberRing", BACKED, "ring", "color")?;
    let dark = f.color_field("scrubberRingEdge", BACKED, "ringInside", "color")?;
    let more = round(metric(white, "height")? - 1.);
    let inner = round(more + metric(inside, "height")?);
    let shadow = format!(
        "inset 0px 0px 0px {}px {light}, inset 0px 0px 0px {}px {dark}",
        js_text(more),
        js_text(inner)
    );
    let line = |name: &str, border: f64, inset: f64, color: &str, shadow: Option<&str>| {
        let mut style = F::object([
            ("position", text("absolute")),
            ("left", number(inset)),
            ("top", number(inset)),
            ("right", number(inset)),
            ("bottom", number(inset)),
            ("border", number(border)),
            ("borderColor", text(color)),
            ("borderRadius", number(radius - inset)),
        ]);
        if let Some(s) = shadow {
            style.put("boxShadow", text(s));
        }
        F::object([
            ("name", text(name)),
            ("source", text("measured")),
            ("only", words(&["variant:outlined", "selected"])),
            ("style", style),
        ])
    };
    let label = F::object([
        ("name", text("label")),
        ("style", F::object([("whiteSpace", text("nowrap"))])),
        ("slot", text("content")),
    ]);
    let parts = list([
        label,
        line("edge", width, -width, &dark, None),
        line("ring", 1., 0., &light, Some(&shadow)),
    ]);
    let style = F::object([
        ("position", text("relative")),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("height", text("fill")),
        (
            "width",
            F::object([("times", text("item-width")), ("dp", number(1.))]),
        ),
        ("color", text("$onAccent")),
        ("fontFamily", text(r#"".SF Compact", system-ui"#)),
        ("fontSize", number(15.)),
        ("lineHeight", text("normal")),
    ]);
    let when = list([condition(
        &["has:share"],
        F::object([
            (
                "width",
                F::object([("times", text("share")), ("percent", number(100.))]),
            ),
            ("shrink", number(0.)),
        ]),
    )]);
    let root = F::object([
        ("name", text("item")),
        ("source", text("measured")),
        ("style", style),
        ("when", when),
        ("parts", parts),
    ]);
    Ok(F::object([
        ("source", text("scrubber")),
        ("defaults", F::object([("item-width", number(50.))])),
        ("root", root),
    ]))
}
