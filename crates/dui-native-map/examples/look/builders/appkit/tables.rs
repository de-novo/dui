//! AppKit tables and SwiftUI's filling columns share the same measured
//! header and cell alignment. The parent owns decoration across adjacent rows.
use super::*;
use values::{
    marks::{ink, note, placed, sample, shape},
    overlay,
};
mod columns;
mod header;
mod outline;
mod rows;
mod stripes;
const EDGE: &str = "!variant:plain|full-width";
const FLAT: &str = "variant:plain|full-width";
const SIDEBAR: &str = "variant:source-list";
const SOURCE: &str = "table.source-list";
const TREE: &str = "has:tree";
const FILLS: &str = "has:fills";
const PLAIN: &str = "table-columns";
const BORDERED: &str = "table.full-width-columns";
const OUTLINE: &str = "table.source-list-outline";
const CHOSEN: &str = "table.source-list-chosen";
fn parts(f: &impl Measurements, id: &str) -> Read<F> {
    Ok(f.case(id, &["parts"])?.at("parts").clone())
}
fn at<'a>(p: &'a F, key: &str, i: usize) -> Read<&'a F> {
    p.at(key)
        .items()
        .get(i)
        .ok_or_else(|| format!("missing table {key} entry {i}"))
}
fn label_x(p: &F, name: &str) -> Read<f64> {
    let label = p
        .at("labels")
        .items()
        .iter()
        .find(|v| v.at("text").text() == Some(name))
        .ok_or_else(|| format!("missing table label {name}"))?;
    value(label.at("frame"), "x")
}
fn bg(name: &str) -> F {
    F::object([("background", text(name))])
}
fn color(name: &str) -> F {
    F::object([("color", text(name))])
}
fn across(style: F) -> F {
    overlay(
        F::object([
            ("position", text("absolute")),
            ("left", number(0.)),
            ("right", number(0.)),
        ]),
        &style,
    )
}
fn grid() -> F {
    condition(&[SIDEBAR], bg("$sidebarGrid"))
}
fn relative() -> F {
    F::object([
        ("position", text("relative")),
        ("direction", text("column")),
    ])
}
fn height() -> F {
    F::object([("times", text("row-height"))])
}
fn defaults(f: &impl Measurements, p: &F, row: bool) -> Read<F> {
    let mut out = F::object([("row-height", p.at("rowHeight").clone())]);
    if row {
        out.put("depth", number(0.));
    }
    out.put(
        "per-level",
        parts(f, "table-outline")?.at("perLevel").clone(),
    );
    Ok(out)
}
fn above(p: &F) -> Read<f64> {
    let header = p.at("header");
    Ok(value(at(p, "rows", 0)?, "y")? - (value(header, "y")? + value(header, "height")?))
}

pub(super) fn build(f: &impl Measurements, kind: &str) -> Read<F> {
    let p = parts(f, "table")?;
    let room = columns::Room::read(&p)?;
    match kind {
        "table-column" => columns::title(f, &p, &room),
        "table-row" => rows::build(f, &p, &room),
        "table" => table(f, &p, &room),
        _ => Err(format!("unknown table control {kind}")),
    }
}
fn table(f: &impl Measurements, p: &F, room: &columns::Room) -> Read<F> {
    ink(f, "tableGrid", "table.plain-grid", "gridRow")?;
    ink(f, "sidebarGrid", "table.source-list-grid", "gridRow")?;
    let style = F::object([
        ("direction", text("column")),
        ("width", text("fill")),
        ("background", text("$textBackground")),
        ("color", text("$label")),
        ("overflow", text("hidden")),
    ]);
    let edge = F::object([
        ("border", sample(f, BORDERED, "edge")?.at("height").clone()),
        ("borderColor", ink(f, "tableEdge", BORDERED, "edge")?),
    ]);
    let when = list([
        condition(&[SIDEBAR], bg(&f.color("sidebar", SOURCE, "view")?)),
        condition(&["has:bordered"], edge),
    ]);
    let header = header::build(f, p, room)?;
    let mut behind = stripes::behind(f, room.side)?;
    behind.extend([
        columns::bare(f)?,
        stripes::line(f, &["!last"])?,
        stripes::line(f, &["last", FLAT])?,
        F::object([
            ("name", text("cells")),
            ("style", relative()),
            ("slot", text("item")),
        ]),
    ]);
    let row = F::object([
        ("name", text("row")),
        ("repeat", text("slot:content")),
        ("style", relative()),
        ("parts", F::List(behind)),
    ]);
    let padding = |n| F::object([("paddingTop", number(n))]);
    let rows = F::object([
        ("name", text("rows")),
        ("source", text("measured")),
        ("style", overlay(column(), &padding(above(p)?))),
        (
            "when",
            list([
                condition(&[FLAT], padding(0.)),
                condition(&[SIDEBAR], padding(above(&parts(f, SOURCE)?)?)),
            ]),
        ),
        ("parts", list([row])),
    ]);
    let [striped, lines] = stripes::rest(f, room.side, p.at("rowHeight"))?;
    let root = F::object([
        ("name", text("table")),
        ("style", style),
        ("when", when),
        ("parts", list([header, rows, striped, lines])),
    ]);
    let hands = words(&[
        "variant",
        "size",
        "focused",
        "inactive",
        "number:column-lines",
        "number:row-height",
        "number:fitted-rows",
        "number:fills",
        "number:bordered",
        "number:outline",
        "number:tree",
        "number:per-level",
        "number:arrows-at-start",
    ]);
    Ok(F::object([
        ("source", text("table")),
        ("defaults", defaults(f, p, false)?),
        ("hands", hands),
        ("plain", words(&["inset", "small", "medium", "large"])),
        ("root", root),
    ]))
}
