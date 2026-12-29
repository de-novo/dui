use super::*;
fn size(f: &impl Measurements, name: &str) -> Read<F> {
    let p = parts(f, &format!("table-{name}-rows"))?;
    Ok(condition(
        &[&format!("size:{name}")],
        F::object([("fontSize", p.at("font").at("pointSize").clone())]),
    ))
}
fn cell(f: &impl Measurements, room: &columns::Room) -> Read<F> {
    let base = F::object([
        ("position", text("relative")),
        ("alignItems", text("center")),
        ("alignSelf", text("stretch")),
        ("whiteSpace", text("nowrap")),
    ]);
    let (style, when) = room.column(f, base, false)?;
    let mut items = outline::arrows(f)?;
    items.push(F::object([
        ("name", text("content")),
        ("style", F::object([("alignItems", text("center"))])),
        ("when", outline::cell(f)?),
        ("slot", text("item")),
    ]));
    let line = F::object([
        ("position", text("absolute")),
        ("right", number(0.)),
        ("top", number(0.)),
        ("bottom", number(0.)),
        ("width", number(1.)),
        ("background", text("$tableGrid")),
    ]);
    items.push(F::object([
        ("name", text("line")),
        ("source", text("measured")),
        ("only", words(&["has:column-lines", "!last"])),
        ("style", line),
        ("when", list([grid()])),
    ]));
    Ok(F::object([
        ("name", text("cell")),
        ("repeat", text("slot:content")),
        ("style", style),
        ("when", when),
        ("parts", F::List(items)),
    ]))
}
fn groups(f: &impl Measurements, when: &mut Vec<F>) -> Read<Vec<F>> {
    for (id, variant) in [
        ("table", ""),
        ("table.plain", "variant:plain"),
        ("table.full-width", "variant:full-width"),
        (SOURCE, SIDEBAR),
    ] {
        let p = parts(f, &format!("{id}-group"))?;
        let mut tests = vec!["has:group"];
        if !variant.is_empty() {
            tests.push(variant);
        }
        let style = F::object([
            ("minHeight", at(&p, "rows", 0)?.at("height").clone()),
            ("paddingStart", number(label_x(&p, "Alpha")?)),
        ]);
        when.push(condition(&tests, style));
    }
    let heading = F::object([
        ("fontSize", number(11.)),
        ("fontWeight", number(600.)),
        ("color", ink(f, "tableGroup", "table-group", "groupInk")?),
    ]);
    when.push(condition(&["has:group"], heading));
    when.push(condition(
        &["has:group", SIDEBAR],
        F::object([(
            "color",
            ink(f, "sidebarGroup", "table.source-list-group", "groupInk")?,
        )]),
    ));
    let id = "table-group-floats";
    let p = parts(f, id)?;
    let top = value(p.at("header"), "height")? - value(at(&p, "rows", 0)?, "y")?;
    when.push(condition(
        &["has:floating"],
        F::object([("top", number(top))]),
    ));
    when.push(condition(
        &["has:floating", "variant:plain"],
        F::object([("top", number(0.))]),
    ));
    let mut lines = Vec::new();
    for (name, key, bottom) in [
        ("edge", "floatEdge", 0.5),
        ("edgeBelow", "floatEdgeBelow", 0.),
    ] {
        let style = across(F::object([
            ("bottom", number(bottom)),
            ("height", number(0.5)),
            ("background", F::Text(f.color(key, id, key)?)),
        ]));
        lines.push(F::object([
            ("name", text(name)),
            ("source", text("measured")),
            ("only", words(&["has:floating"])),
            ("style", style),
        ]));
    }
    Ok(lines)
}
pub(super) fn build(f: &impl Measurements, p: &F, room: &columns::Room) -> Read<F> {
    let font = p.at("font");
    let style = F::object([
        ("position", text("relative")),
        ("alignItems", text("center")),
        ("width", text("fill")),
        ("minHeight", p.at("rowHeight").clone()),
        ("color", text("$label")),
        ("fontSize", font.at("pointSize").clone()),
    ]);
    let mut when = room.leading().to_vec();
    let chosen = |token, id| ink(f, token, id, "chosenInk").map(|v| F::object([("color", v)]));
    when.extend([
        condition(&["has:row-height"], F::object([("minHeight", height())])),
        condition(&["has:fitted-rows"], F::object([("minHeight", number(0.))])),
        size(f, "small")?,
        size(f, "large")?,
        condition(
            &[SIDEBAR],
            F::object([("color", ink(f, "sidebarInk", SOURCE, "rowInk")?)]),
        ),
        condition(
            &[TREE, SIDEBAR],
            color(&f.color("sidebarRowIcon", "table.source-list-outline-icons", "icon0")?),
        ),
        condition(&["selected", "focused"], color("$onAccent")),
        condition(&["selected", "focused", "inactive"], color("$label")),
        condition(&[SIDEBAR, "selected"], chosen("sidebarChosenInk", CHOSEN)?),
        condition(
            &[SIDEBAR, "selected", "focused"],
            chosen(
                "sidebarChosenInkFocused",
                "table.source-list-chosen-focused",
            )?,
        ),
        condition(
            &[TREE, SIDEBAR, "selected", "focused"],
            color(&f.color(
                "sidebarChosenRowIcon",
                "table.source-list-outline-icons-chosen-focused",
                "icon0",
            )?),
        ),
    ]);
    let mut items = groups(f, &mut when)?;
    let margin = nearest(value(font, "ascender")?) - 11.;
    items.push(F::object([
        ("name", text("title")),
        ("only", words(&["has:group"])),
        (
            "style",
            F::object([
                ("whiteSpace", text("nowrap")),
                ("marginTop", number(margin)),
            ]),
        ),
        ("slot", text("content")),
    ]));
    items.push(cell(f, room)?);
    let root = F::object([
        ("name", text("row")),
        ("source", text("measured")),
        ("style", style),
        ("when", F::List(when)),
        ("parts", F::List(items)),
    ]);
    let hands = words(&[
        "inactive",
        "number:in-row=1",
        "number:in-sidebar-row=1 if variant:source-list",
        "number:on-accent=1 if selected focused",
    ]);
    Ok(F::object([
        ("source", text("row")),
        ("hands", hands),
        ("defaults", defaults(f, p, true)?),
        ("plain", words(&["inset", "medium"])),
        ("root", root),
    ]))
}
