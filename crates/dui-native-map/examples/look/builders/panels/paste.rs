//! Paste control geometry, including distinct icon spacing before the label.
use super::*;
const WHOLE: &str = "paste-button";
const ICON: &str = "paste-button-icon";
const SIDE: f64 = 12.;
const BEFORE: &[&str] = &["!variant:trailing|top|bottom", "!has:label-only|icon-only"];

// The card and folded sheet are drawn in screenshot pixels. Keep the original
// arithmetic for the inner contour and slot so their path text round-trips.
fn glyph() -> F {
    let slot = 19.4 + 1.45;
    let line = 3.55;
    let bend = 5. - line;
    let right = 30.65 - line;
    let bottom = 49.45 - line;
    let path = format!(
        concat!(
            "M9.4 9.75V5A5 5 0 0 1 14.4 0H35.1A5 5 0 0 1 40.1 5V34.5A5 5 0 0 1 35.1 39.5H30.9V28L14.75 9.75Z",
            "M{slot} 4.1A1.45 1.45 0 0 0 {slot} 7H28.55A1.45 1.45 0 0 0 28.55 4.1Z",
            "M5 10H14.5L30.65 28V44.45A5 5 0 0 1 25.65 49.45H5A5 5 0 0 1 0 44.45V15A5 5 0 0 1 5 10Z",
            "M5 13.55A{bend} {bend} 0 0 0 3.55 15V44.45A{bend} {bend} 0 0 0 5 {bottom}H25.65A{bend} {bend} 0 0 0 {right} 44.45V28.35H15.45A3 3 0 0 1 12.45 25.35V13.55Z",
            "M15.75 14V25.1H26.4Z"
        ),
        slot = slot,
        bend = bend,
        right = right,
        bottom = bottom
    );
    F::object([
        ("viewBox", text("0 0 40.1 49.45")),
        ("d", text(&path)),
        ("source", text("drawn")),
    ])
}
fn radii(changes: &mut Vec<F>, height: f64, only: &[&str]) {
    for (key, share) in [
        ("", 0.175),
        ("has:small-corners", 0.125),
        ("has:large-corners", 0.25),
        ("has:capsule", 0.5),
    ] {
        let mut terms = only.to_vec();
        if !key.is_empty() {
            terms.push(key);
        }
        if !terms.is_empty() {
            changes.push(condition(
                &terms,
                F::object([("borderRadius", number(round(height * share)))]),
            ));
        }
    }
}
fn variants(height: f64, upright: f64, faded: f64) -> F {
    let mut changes = Vec::new();
    radii(&mut changes, height, &[]);
    for (kind, dir) in [
        ("trailing", "row-reverse"),
        ("top", "column"),
        ("bottom", "column-reverse"),
    ] {
        changes.push(condition(
            &[&format!("variant:{kind}")],
            F::object([("direction", text(dir))]),
        ));
    }
    radii(&mut changes, upright, &["variant:top|bottom"]);
    changes.extend([
        condition(&["has:square"], F::object([("borderRadius", number(0.))])),
        condition(
            &["has:square", "has:radius"],
            F::object([("borderRadius", F::object([("times", text("radius"))]))]),
        ),
        condition(&["disabled"], F::object([("opacity", number(faded))])),
    ]);
    F::List(changes)
}
fn sign(f: &impl Measurements, mark: &F, room: f64, line: f64) -> Read<F> {
    let w = n(mark, "width")?;
    let put = |m: &F| -> Read<F> {
        let before = n(m, "x")? - SIDE;
        Ok(F::object([
            ("marginStart", number(round(before))),
            ("marginEnd", number(round(room - before - w))),
        ]))
    };
    let style = extend(
        F::object([
            ("shrink", number(0.)),
            ("width", number(w)),
            ("height", number(n(mark, "height")?)),
        ]),
        put(&sample(f, ICON, "icon")?)?,
    );
    let icon = F::object([
        ("name", text("icon")),
        ("glyph", text("paste")),
        ("style", style),
        ("when", list([condition(BEFORE, put(mark)?)])),
    ]);
    Ok(F::object([
        ("name", text("sign")),
        ("only", words(&["!has:label-only"])),
        (
            "style",
            F::object([
                ("height", number(line)),
                ("alignItems", text("center")),
                ("shrink", number(0.)),
            ]),
        ),
        ("parts", list([icon])),
    ]))
}
pub(super) fn build(f: &impl Measurements) -> Read<F> {
    let height = dimension(f, WHOLE, "height")?;
    let width = dimension(f, WHOLE, "width")?;
    let mark = sample(f, WHOLE, "icon")?;
    let room = dimension(f, ICON, "width")? - 2. * SIDE;
    let upright = dimension(f, "paste-button-top", "height")?;
    f.glyph("paste", glyph())?;
    let space = round(width - dimension(f, "paste-button-label", "width")? - room);
    let fill = |id| -> Read<[f64; 3]> {
        let case = f.case(id, &["scenes/light/measured/fill"])?;
        seen(&case, "light", "fill")
    };
    let faded = crate::marks::opacity(fill(WHOLE)?, fill("paste-button-disabled")?, [255.; 3]);
    let style = F::object([
        ("direction", text("row")),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("gap", number(space)),
        ("paddingTop", number(7.)),
        ("paddingBottom", number(7.)),
        ("paddingStart", number(SIDE)),
        ("paddingEnd", number(SIDE)),
        ("borderRadius", number(round(0.175 * height))),
        (
            "background",
            F::object([("author", text("accentColor")), ("else", text("$tint"))]),
        ),
        (
            "color",
            paint(f, "pasteInk", WHOLE, "words.label", Some("color"))?,
        ),
    ]);
    let early = |amount: f64| {
        F::object([
            ("marginStart", number(-amount)),
            ("marginEnd", number(amount)),
        ])
    };
    let label = F::object([
        ("name", text("label")),
        ("only", words(&["!has:icon-only"])),
        ("text", text("Paste")),
        (
            "style",
            extend(F::object([("whiteSpace", text("nowrap"))]), early(0.47)),
        ),
        ("when", list([condition(BEFORE, early(0.13))])),
    ]);
    let parts = list([sign(f, &mark, room, round(height - 14.))?, label]);
    let root = F::object([
        ("name", text("button")),
        ("source", text("measured")),
        ("style", style),
        ("when", variants(height, upright, faded)),
        ("parts", parts),
    ]);
    Ok(F::object([
        ("source", text("paste")),
        ("plain", words(&["leading"])),
        (
            "open",
            list([gap(
                &["pressed"],
                "The button while it is touched: another process draws it, and nothing touches the simulated screen",
            )]),
        ),
        ("root", root),
    ]))
}
