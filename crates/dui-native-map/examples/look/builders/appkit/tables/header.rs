use super::*;
fn below(name: &str, tests: &[&str], height: &F, key: &str, offset: f64) -> F {
    let style = F::object([
        ("position", text("absolute")),
        ("top", height.clone()),
        ("width", number(1.)),
        ("height", number(4000.)),
        ("background", text("$tableGrid")),
        (key, number(offset)),
    ]);
    F::object([
        ("name", text(name)),
        ("source", text("measured")),
        ("only", words(tests)),
        ("style", style),
        ("when", list([grid()])),
    ])
}
pub(super) fn build(f: &impl Measurements, p: &F, room: &columns::Room) -> Read<F> {
    let height = p.at("header").at("height");
    let line = sample(f, "table", "columnLine")?;
    let under = sample(f, "table", "headerLine")?;
    let fill = ink(f, "tableHeaderLine", "table", "headerLine")?;
    let sidebar = condition(
        &[SIDEBAR],
        F::object([(
            "background",
            ink(f, "sidebarHeaderLine", SOURCE, "headerLine")?,
        )]),
    );
    let divider = F::object([
        ("position", text("absolute")),
        ("top", line.at("y").clone()),
        ("width", line.at("width").clone()),
        ("height", line.at("height").clone()),
        ("background", fill.clone()),
    ]);
    let stroke = across(F::object([
        ("bottom", number(0.)),
        ("height", under.at("height").clone()),
        ("background", fill),
    ]));
    let shared = condition(
        &[FILLS],
        F::object([(
            "background",
            ink(f, "tableColumnsHeaderLine", PLAIN, "headerLine")?,
        )]),
    );
    let under = F::object([
        ("name", text("under")),
        ("source", text("measured")),
        ("style", stroke),
        ("when", list([sidebar.clone(), shared])),
    ]);
    let (style, when) = room.column(
        f,
        F::object([
            ("position", text("relative")),
            ("alignItems", text("center")),
        ]),
        true,
    )?;
    let mut margins = outline::title(f)?;
    margins.extend(room.title_end(f)?);
    let title = F::object([
        ("name", text("title")),
        ("when", F::List(margins)),
        ("slot", text("item")),
    ]);
    let last = condition(&[FILLS, "last"], F::object([("display", text("none"))]));
    let line = F::object([
        ("name", text("line")),
        ("source", text("measured")),
        (
            "style",
            overlay(divider.clone(), &F::object([("right", number(0.))])),
        ),
        ("when", list([sidebar.clone(), last])),
    ]);
    let before = F::object([
        ("name", text("line-before")),
        ("source", text("measured")),
        ("only", words(&[EDGE, "first", "item:selected"])),
        (
            "style",
            overlay(divider, &F::object([("left", number(-1.))])),
        ),
        ("when", list([sidebar])),
    ]);
    let content = list([
        title,
        line,
        before,
        below(
            "line-below",
            &["has:column-lines", "!last"],
            height,
            "right",
            0.,
        ),
        below(
            "line-start",
            &["has:column-lines", EDGE, "first"],
            height,
            "left",
            -1.,
        ),
    ]);
    let column = F::object([
        ("name", text("column")),
        ("repeat", text("slot:header")),
        ("style", style),
        ("when", when),
        ("parts", content),
    ]);
    let columns = F::object([
        ("name", text("columns")),
        ("style", F::object([("height", height.clone())])),
        ("when", list(room.leading())),
        ("parts", list([column])),
    ]);
    Ok(F::object([
        ("name", text("header")),
        ("source", text("measured")),
        ("only", words(&["slot:header"])),
        (
            "style",
            F::object([("position", text("relative")), ("height", height.clone())]),
        ),
        ("parts", list([under, columns])),
    ]))
}
