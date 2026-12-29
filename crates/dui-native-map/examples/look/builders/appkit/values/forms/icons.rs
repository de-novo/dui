//! Labels reserve an icon column in lists and inherit selection ink from rows.
use super::*;

fn column_style(f: &impl Measurements, id: &str, start: f64, gap: f64) -> Read<F> {
    let icon = sample(f, id, "icon0")?;
    let ink = sample(f, id, "words0")?;
    let width = round(2. * (metric(&icon, "topX")? - start));
    let end = round(metric(&ink, "x")? - metric(&ink, "bearing")? - start - width - gap);
    Ok(F::object([
        ("width", number(width)),
        ("shrink", number(0.)),
        ("marginEnd", number(end)),
        ("justifyContent", text("center")),
    ]))
}

fn in_row(f: &impl Measurements, gap: f64) -> Read<F> {
    let case = f.case("list-icons", &["parts/cells"])?;
    let cell = case
        .at("parts")
        .at("cells")
        .items()
        .first()
        .ok_or("missing icon cell")?;
    let start = value(cell, "x")?;
    let measured = |id, key| {
        let mut style = column_style(f, id, start, gap)?;
        style.put("color", F::Text(f.color_field(key, id, "icon0", "color")?));
        Ok::<_, String>(style)
    };
    let color = |value: &str| F::object([("color", text(value))]);
    Ok(list([
        condition(&["has:in-list"], measured("list-icons", "listIcon")?),
        condition(&["has:in-list", "has:monochrome"], color("$secondaryLabel")),
        condition(
            &["has:in-sidebar"],
            measured("list.sidebar-icons", "sidebarIcon")?,
        ),
        condition(
            &["has:in-sidebar", "size:small"],
            column_style(f, "list.sidebar-small-rows", start, gap)?,
        ),
        condition(
            &["has:in-sidebar", "size:large"],
            column_style(f, "list.sidebar-large-rows", start, gap)?,
        ),
        condition(&["has:in-row"], color("$secondaryLabel")),
        condition(
            &["has:in-sidebar-row"],
            color(&f.color("sidebarRowIcon", "table.source-list-outline-icons", "icon0")?),
        ),
        condition(
            &["has:in-sidebar-row", "has:on-accent"],
            color(&f.color(
                "sidebarChosenRowIcon",
                "table.source-list-outline-icons-chosen-focused",
                "icon0",
            )?),
        ),
        condition(&["has:on-accent", "!inactive"], color("$onAccent")),
    ]))
}

pub(super) fn icon_label(f: &impl Measurements) -> Read<F> {
    let id = "icon-label-swiftui-regular";
    let icon = sample(f, id, "icon")?;
    let ink = sample(f, id, "words")?;
    let mut font = sized(|size| {
        let case = f.case(&format!("text-label-{size}"), &["cell/font"])?;
        Ok(F::object([(
            "fontSize",
            number(value(case.at("cell").at("font"), "pointSize")?),
        )]))
    })?;
    let gap = round(
        metric(&ink, "x")?
            - metric(&ink, "bearing")?
            - metric(&icon, "x")?
            - metric(&icon, "width")?,
    );
    let style = overlay(
        F::object([("alignItems", text("center")), ("gap", number(gap))]),
        &font.regular,
    );
    font.entries.push(condition(
        &["!has:in-list", "!has:in-sidebar", "!has:in-row"],
        F::object([("color", text("$label"))]),
    ));
    let mut icon = slot("icon", F::object([("alignItems", text("center"))]));
    icon.put("when", in_row(f, gap)?);
    let parts = list([
        icon,
        label("label", F::object([])),
        label("content", F::object([])),
    ]);
    let root = F::object([
        ("name", text("row")),
        ("source", text("measured")),
        ("style", style),
        ("when", F::List(font.entries)),
        ("parts", parts),
    ]);
    Ok(F::object([("source", text("iconLabel")), ("root", root)]))
}
