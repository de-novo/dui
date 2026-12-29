//! Outline indentation can come from the row depth or a fixed sidebar step.
use super::*;
const SIDEBAR_TREE: [&str; 3] = [TREE, SIDEBAR, "!has:per-level"];
fn room(f: &impl Measurements, style: &str) -> Read<f64> {
    let x = |id: &str| label_x(&parts(f, id)?, "Beta");
    Ok(x(&format!("table{style}-outline"))? - x(&format!("table{style}"))?)
}
fn depth(plus: f64) -> F {
    F::object([
        ("times", words(&["depth", "per-level"])),
        ("plus", number(plus)),
    ])
}
fn sidebar(f: &impl Measurements, plus: f64) -> Read<F> {
    Ok(F::object([
        ("times", text("depth")),
        ("dp", parts(f, OUTLINE)?.at("perLevel").clone()),
        ("plus", number(plus)),
    ]))
}
fn margins(start: F, end: F) -> F {
    F::object([("marginStart", start), ("marginEnd", end)])
}
pub(super) fn title(f: &impl Measurements) -> Read<Vec<F>> {
    let n = room(f, "")?;
    let shift = |v: f64| margins(number(v), number(-v));
    Ok(vec![
        condition(
            &["has:outline", "first"],
            F::object([("marginStart", number(n))]),
        ),
        condition(&["first", TREE], shift(n)),
        condition(&["first", TREE, "variant:plain"], shift(10.)),
        condition(&["first", TREE, "is:per-level=0"], shift(0.)),
    ])
}
pub(super) fn cell(f: &impl Measurements) -> Read<F> {
    let n = room(f, "")?;
    let shift = |by: F| -> Read<F> {
        let end = F::object([
            ("times", by.at("times").clone()),
            ("dp", number(-by.at("dp").number().unwrap_or(1.))),
            ("plus", number(-value(&by, "plus")?)),
        ]);
        Ok(margins(by, end))
    };
    Ok(list([
        condition(
            &["first", "has:outline"],
            F::object([("marginStart", depth(n))]),
        ),
        condition(&["first", TREE], shift(depth(n))?),
        condition(
            &["first", TREE, "variant:plain"],
            shift(depth(room(f, ".plain")?))?,
        ),
        condition(
            &["first", TREE, SIDEBAR, "!has:per-level"],
            shift(sidebar(f, n)?)?,
        ),
        condition(
            &["first", TREE, "is:per-level=0"],
            margins(number(0.), number(0.)),
        ),
    ]))
}
pub(super) fn arrows(f: &impl Measurements) -> Read<Vec<F>> {
    let x = |id| value(&sample(f, id, "arrowOpen")?, "x");
    let plain = x("table.plain-outline")? - x("table.full-width-outline")?;
    let mut out = Vec::new();
    for (direction, id, probe, index, flag) in [
        (
            "right",
            "table-columns-closed",
            "arrowClosed",
            4,
            "!expanded",
        ),
        ("down", "table-columns-open", "arrowOpen", 1, "expanded"),
    ] {
        let mark = sample(f, id, "arrow")?;
        let p = parts(f, id)?;
        let glyph = format!("table-row-{direction}");
        let y = value(at(&p, "rows", 1)?, "y")?;
        let from = [value(at(&p, "columns", 0)?, "x")?, y];
        let mut style = placed(f, &glyph, &mark, shape(&mark, "chevron", direction)?, from)?;
        let left = value(&style, "left")?;
        let tree = sample(f, "table-outline", probe)?;
        let row = value(at(&parts(f, "table-outline")?, "rows", index)?, "y")?;
        let top = round(value(&style, "top")? + value(&tree, "y")? - row - value(&mark, "y")? + y);
        style.put("left", depth(left));
        style.put("color", ink(f, "outlineArrow", id, "arrow")?);
        let at = |n| F::object([("left", n)]);
        let when = list([
            condition(&[TREE], F::object([("top", number(top))])),
            condition(&[TREE, "variant:plain"], at(depth(round(left + plain)))),
            condition(&SIDEBAR_TREE, at(sidebar(f, left)?)),
            condition(
                &[TREE, SIDEBAR],
                F::object([("color", ink(f, "sidebarOutlineArrow", OUTLINE, probe)?)]),
            ),
            condition(
                &[TREE, "selected", "focused", "!inactive"],
                color("$onAccent"),
            ),
            condition(&["has:arrows-at-start"], at(number(left))),
            condition(
                &["has:arrows-at-start", "variant:plain"],
                at(number(round(left + plain))),
            ),
        ]);
        out.push(F::object([
            ("name", text("arrow")),
            ("source", text("measured")),
            ("only", words(&["has:children", "first", flag])),
            ("glyph", text(&glyph)),
            ("style", style),
            ("when", when),
        ]));
    }
    Ok(out)
}
