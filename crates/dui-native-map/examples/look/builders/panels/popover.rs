//! The arrow occupies the margin between a popover and the view it points at.
use super::bubble::{CORNER, POINTS, SHADOW, Side, glass};
use super::*;

pub(super) fn build(f: &impl Measurements) -> Read<F> {
    let surface = glass(f)?;
    let fill = F::object([("author", text("background")), ("else", surface.clone())]);
    let mut parts = Vec::new();
    let mut changes = Vec::new();
    for (side, variant, edge) in [
        (
            Side::Bottom,
            "!variant:below|left|right|bare",
            "marginBottom",
        ),
        (Side::Top, "variant:below", "marginTop"),
        (Side::Right, "variant:left", "marginEnd"),
        (Side::Left, "variant:right", "marginStart"),
    ] {
        parts.push(side.pointer(f, fill.clone(), &[variant, "!slot:background"])?);
        if !matches!(side, Side::Bottom) {
            changes.push(condition(
                &[variant],
                F::object([("marginBottom", number(0.)), (edge, number(POINTS))]),
            ));
        }
    }
    changes.extend([
        condition(&["variant:bare"], F::object([("marginBottom", number(0.))])),
        condition(
            &["styled:background"],
            F::object([("boxShadow", text(SHADOW))]),
        ),
        condition(
            &["slot:background"],
            F::object([
                ("background", text("#00000000")),
                ("boxShadow", text("none")),
            ]),
        ),
    ]);
    let mut style = extend(
        F::object([
            ("position", text("relative")),
            ("direction", text("column")),
            ("color", text("$label")),
            ("marginBottom", number(POINTS)),
        ]),
        corners(CORNER, CORNER),
    );
    style.put("background", surface);
    style.put(
        "boxShadow",
        text(&format!(
            "{}, {SHADOW}",
            rim(f, "popoverRim", "popover", "rim")?
        )),
    );
    parts.push(F::object([
        ("name", text("background")),
        ("only", words(&["slot:background"])),
        (
            "style",
            F::object([
                ("position", text("absolute")),
                ("left", number(0.)),
                ("top", number(0.)),
                ("right", number(0.)),
                ("bottom", number(0.)),
            ]),
        ),
        ("slot", text("background")),
    ]));
    let mut content = extend(
        F::object([
            ("position", text("relative")),
            ("direction", text("column")),
            ("grow", number(1.)),
        ]),
        corners(CORNER, CORNER),
    );
    content.put("overflow", text("hidden"));
    parts.push(slot("content", content));
    Ok(F::object([
        ("source", text("popover")),
        ("plain", words(&["above"])),
        (
            "open",
            list([
                gap(
                    &[],
                    "Where along its side the arrow stands follows the view it points at; it is drawn in the middle",
                ),
                gap(
                    &["variant:left|right"],
                    "On a page read from right to left the room for the arrow stands on the other side of the bubble",
                ),
                gap(&["variant:bare"], "How the glass blurs the view under it"),
            ]),
        ),
        (
            "root",
            F::object([
                ("name", text("popover")),
                ("source", text("measured")),
                ("style", style),
                ("when", F::List(changes)),
                ("parts", F::List(parts)),
            ]),
        ),
    ]))
}
