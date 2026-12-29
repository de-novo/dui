use super::*;

fn heading(layout: &Layout, f: &impl Measurements, header: bool) -> Read<F> {
    let (name, slot, flag) = if header {
        ("header", "title", "!has:first")
    } else {
        ("footer", "footer", "!has:last")
    };
    let mut parts = vec![
        F::object([("name", text("text")), ("slot", text(slot))]),
        lines::line(layout, f, "line", &[flag], true)?,
    ];
    if header {
        parts.extend(lines::floating(layout, f)?);
    }
    let mut side = layout.styles(false, |p| {
        let ink = sample(f, &format!("{}-headers", p.id), "header")?;
        let end = if p.variant == SIDEBAR {
            2.
        } else {
            layout.row_end(f, p)?
        };
        Ok(F::object([
            ("height", number(p.header)),
            ("paddingStart", number(metric(&ink, "x")? - 1. - p.border)),
            ("paddingEnd", number(end)),
        ]))
    })?;
    let mut sidebar = F::object([(
        "color",
        F::Text(f.color_field(
            "sidebarListHeader",
            "list.sidebar-headers",
            "header",
            "color",
        )?),
    )]);
    if !header {
        sidebar.put("display", text("none"));
    }
    side.when.push(condition(&[SIDEBAR], sidebar));
    let base = F::object([
        ("position", text("relative")),
        ("alignItems", text("center")),
        ("whiteSpace", text("nowrap")),
        ("fontSize", number(11.)),
        ("fontWeight", number(600.)),
        (
            "color",
            F::Text(f.color_field("listHeader", "list-headers", "header", "color")?),
        ),
    ]);
    Ok(F::object([
        ("name", text(name)),
        ("source", text("measured")),
        ("only", words(&[&format!("slot:{slot}"), "!has:sections"])),
        ("style", overlay(base, &side.base)),
        ("when", F::List(side.when)),
        ("parts", F::List(parts)),
    ]))
}

pub(super) fn build(layout: &Layout, f: &impl Measurements) -> Read<F> {
    let card = values::forms::build(f, "card-section")?;
    let above = F::object([
        ("name", text("above")),
        ("source", text("measured")),
        ("only", words(&["has:first", SIDEBAR, "!has:sections"])),
        (
            "style",
            F::object([("height", number(layout.places[2].above))]),
        ),
    ]);
    let header = heading(layout, f, true)?;
    let mut when = layout.margin(&["has:first", "slot:title"], |p| p.after_first)?;
    when.extend(
        layout.margin(&["has:first", "!slot:title", "!variant:sidebar"], |p| {
            p.above
        })?,
    );
    let [chosen, joint] = lines::chosen(layout, f)?;
    let parts = list([
        chosen,
        joint,
        lines::line(layout, f, "line", &["!last"], false)?,
        lines::line(layout, f, "line-end", &["last", "!has:last"], false)?,
        lines::line(
            layout,
            f,
            "line-end",
            &["last", "has:last", "slot:footer"],
            false,
        )?,
        item(),
    ]);
    let place = F::object([
        ("name", text("place")),
        ("repeat", text("slot:content")),
        ("style", place_style()),
        ("parts", parts),
    ]);
    let rows = F::object([
        ("name", text("rows")),
        ("source", text("measured")),
        ("style", column()),
        ("when", F::List(when)),
        ("parts", list([place])),
        ("only", words(&["!has:sections"])),
    ]);
    let footer = heading(layout, f, false)?;
    let root = F::object([
        ("name", text("section")),
        (
            "style",
            F::object([("direction", text("column")), ("width", text("fill"))]),
        ),
        ("parts", list([card, above, header, rows, footer])),
    ]);
    Ok(control("section", root, &["number:sections"]))
}
