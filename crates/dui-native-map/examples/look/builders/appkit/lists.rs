//! List placement and section-level decoration come from the mounted list,
//! while the row contributes its own content, badge and background.
use super::*;
use geometry::{Layout, Styles};
use values::overlay;
mod geometry;
mod lines;
pub(super) use lines::corner;
mod row;
mod section;
const SIDEBAR: &str = "variant:sidebar";

pub(super) fn build(f: &impl Measurements, kind: &str) -> Read<F> {
    let layout = Layout::read(f)?;
    match kind {
        "list" => list_control(&layout, f),
        "list-section" => section::build(&layout, f),
        "list-row" => row::build(&layout, f),
        _ => Err(format!("unknown list control {kind}")),
    }
}
fn sample(f: &impl Measurements, id: &str, key: &str) -> Read<F> {
    let case = f.case(id, &[&format!("scenes/light/measured/{key}")])?;
    Ok(probe(&case, id, key)?.clone())
}
fn behind() -> F {
    F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("right", number(0.)),
        ("top", number(0.)),
        ("bottom", number(0.)),
    ])
}
fn background(color: &str) -> F {
    F::object([("background", text(color))])
}
fn place_style() -> F {
    F::object([
        ("position", text("relative")),
        ("direction", text("column")),
        ("width", text("fill")),
    ])
}
fn item() -> F {
    F::object([
        ("name", text("item")),
        (
            "style",
            F::object([
                ("position", text("relative")),
                ("direction", text("column")),
            ]),
        ),
        ("slot", text("item")),
    ])
}
fn control(source: &str, root: F, extra: &[&str]) -> F {
    let mut hands = vec!["variant:inset", "size", "focused", "inactive"];
    hands.extend_from_slice(extra);
    F::object([
        ("source", text(source)),
        ("hands", words(&hands)),
        ("plain", words(&["inset"])),
        ("root", root),
    ])
}

fn bands(f: &impl Measurements, height: f64) -> Read<(F, F)> {
    let inset = number(metric(&sample(f, "list-one", "chosen")?, "x")?);
    let ends = list([condition(
        &["!variant:plain|bordered"],
        F::object([
            ("left", inset.clone()),
            ("right", inset),
            ("borderRadius", lines::corner(f)?),
        ]),
    )]);
    let band = |tests: &[&str], style: F| {
        F::object([
            ("name", text("band")),
            ("source", text("measured")),
            ("only", words(tests)),
            ("style", overlay(style, &background("$tableBand"))),
            ("when", ends.clone()),
        ])
    };
    let odd = band(
        &["has:striped", "odd"],
        F::object([("position", text("absolute")), ("inset", number(0.))]),
    );
    let fill = list([
        band(&["has:striped", "odd", "!odd:content"], behind()),
        band(&["has:striped", "!odd", "odd:content"], behind()),
    ]);
    let place = F::object([
        ("name", text("place")),
        ("repeat", number(40.)),
        (
            "style",
            F::object([("position", text("relative")), ("height", number(height))]),
        ),
        ("when", list([])),
        ("parts", fill),
    ]);
    let style = F::object([
        ("direction", text("column")),
        ("grow", number(1.)),
        ("flexBasis", number(0.)),
        ("minHeight", number(0.)),
        ("overflow", text("hidden")),
    ]);
    let rest = F::object([
        ("name", text("rest")),
        ("only", words(&["has:striped"])),
        ("style", style),
        ("parts", list([place])),
    ]);
    Ok((odd, rest))
}

fn list_control(layout: &Layout, f: &impl Measurements) -> Read<F> {
    f.color_field("listLine", "list", "line", "color")?;
    let border = number(layout.places[3].border);
    let (band, rest) = bands(f, layout.places[0].row)?;
    let style = F::object([
        ("direction", text("column")),
        ("width", text("fill")),
        ("background", text("$textBackground")),
        ("color", text("$label")),
        ("overflow", text("hidden")),
    ]);
    let when = list([
        condition(&[SIDEBAR], background("$sidebar")),
        condition(
            &["variant:bordered"],
            F::object([("padding", border.clone())]),
        ),
    ]);
    let border_style = overlay(
        behind(),
        &F::object([
            ("border", border),
            (
                "borderColor",
                F::Text(f.color_field("listBorder", "list.bordered", "border", "color")?),
            ),
        ]),
    );
    let outline = F::object([
        ("name", text("border")),
        ("source", text("measured")),
        ("only", words(&["variant:bordered"])),
        ("style", border_style),
    ]);
    let mut margins = layout.margin(&["first", "!item:list-section"], |p| p.above)?;
    margins.extend(layout.margin(&["!first", "item:list-section"], |p| p.gap)?);
    margins.extend(layout.margin(&["previous:list-section", "!item:list-section"], |p| p.gap)?);
    let [chosen, joint] = lines::chosen(layout, f)?;
    let separator = lines::line(layout, f, "line", &["!item:list-section", "!last"], false)?;
    let place = F::object([
        ("name", text("place")),
        ("source", text("measured")),
        ("repeat", text("slot:content")),
        ("style", place_style()),
        ("when", F::List(margins)),
        ("parts", list([band, chosen, joint, separator, item()])),
    ]);
    let root = F::object([
        ("name", text("list")),
        ("style", style),
        ("when", when),
        ("parts", list([outline, place, rest])),
    ]);
    Ok(control("list", root, &["first", "last"]))
}
