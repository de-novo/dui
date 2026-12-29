use super::*;

pub(super) fn page(f: &impl Measurements) -> Read<F> {
    let covered = f
        .case("tab-sidebar", &["parts/covered"])?
        .at("parts")
        .at("covered")
        .clone();
    let page = f.case(
        "page.dots",
        &["geometry/frame", "scenes/light/measured/dots"],
    )?;
    let indicator = f.case(
        "page-indicator",
        &["geometry/frame", "scenes/light/measured/dot.0"],
    )?;
    let top = round(value(probe(&page, "page.dots", "dots")?, "y")?)
        - round(value(probe(&indicator, "page-indicator", "dot.0")?, "y")?);
    let bottom = round(value(frame(&page), "height")? - top - value(frame(&indicator), "height")?);
    let sidebar = words(&["slot:sidebar"]);
    let parts = list([
        slot("navigation-bar", column()),
        F::object([
            ("name", text("content")),
            ("type", text("body")),
            (
                "style",
                F::object([("direction", text("column")), ("grow", number(1.))]),
            ),
            ("slot", text("content")),
        ]),
        slot("tab-bar", column()),
        F::object([
            ("name", text("page-indicator")),
            ("only", words(&["slot:page-indicator"])),
            (
                "style",
                F::object([
                    ("position", text("absolute")),
                    ("left", number(0.)),
                    ("right", number(0.)),
                    ("bottom", number(bottom)),
                    ("justifyContent", text("center")),
                ]),
            ),
            ("slot", text("page-indicator")),
        ]),
        F::object([
            ("name", text("sidebar")),
            ("only", sidebar.clone()),
            (
                "style",
                F::object([
                    ("position", text("absolute")),
                    ("left", number(0.)),
                    ("top", number(0.)),
                    ("bottom", number(0.)),
                    ("direction", text("column")),
                ]),
            ),
            ("slot", text("sidebar")),
        ]),
    ]);
    let style = F::object([
        ("position", text("relative")),
        ("direction", text("column")),
        ("width", text("fill")),
        ("height", text("fill")),
        ("background", text("$systemBackground")),
        ("color", text("$label")),
    ]);
    let when = list([condition(
        &["slot:sidebar"],
        F::object([("paddingStart", covered)]),
    )]);
    let open = list([F::object([
        ("if", sidebar),
        (
            "what",
            text(
                "A page that tiles beside its sidebar, or draws under it on purpose; content stands beside it here",
            ),
        ),
    ])]);
    Ok(F::object([
        ("source", text("tabs")),
        ("open", open),
        (
            "root",
            F::object([
                ("name", text("page")),
                ("style", style),
                ("when", when),
                ("parts", parts),
            ]),
        ),
    ]))
}

pub(super) fn group(f: &impl Measurements) -> Read<F> {
    let id = "group-box";
    let one = f.case(id, &["scenes/light/measured"])?;
    let title = probe(&one, id, "words.label")?;
    let corner = probe(&one, id, "corner")?;
    let inset = round(value(corner, "x")?);
    let depth = value(corner.at("at"), "y")?;
    let radius = round(inset + depth + (2. * inset * depth).sqrt());
    let under = round(value(probe(&one, id, "content")?, "y")?);
    let bare = "group-box.bare";
    let padding = round(value(
        probe(
            &f.case(bare, &["scenes/light/measured/content"])?,
            bare,
            "content",
        )?,
        "y",
    )?);
    let line = value(
        f.case("button.filled-medium", &["parts/titleFrame"])?
            .at("parts")
            .at("titleFrame"),
        "height",
    )?;
    let style = F::object([
        ("direction", text("column")),
        ("alignItems", text("center")),
        ("padding", number(padding)),
        ("borderRadius", number(radius)),
        ("background", text(&f.color("groupFill", id, "fill")?)),
        ("color", text("$label")),
    ]);
    let mut font = F::object([("fontSize", number(round(value(title, "fontSize")?)))]);
    if let Ok(w) = weight(title.string("weight").unwrap_or_default()) {
        font.put("fontWeight", w)
    }
    font.put("lineHeight", number(line));
    let header = F::object([
        ("name", text("header")),
        ("only", words(&["slot:label"])),
        (
            "style",
            F::object([
                ("width", text("fill")),
                ("marginBottom", number(round(under - padding - line))),
            ]),
        ),
        ("parts", list([label("label", font)])),
    ]);
    let parts = list([header, slot("content", column())]);
    let open = list([F::object([(
        "what",
        text("The fill of a box inside another box, which the UIKit host has not measured"),
    )])]);
    Ok(F::object([
        ("source", text("groupBox")),
        ("open", open),
        (
            "root",
            F::object([
                ("name", text("box")),
                ("source", text("measured")),
                ("style", style),
                ("parts", parts),
            ]),
        ),
    ]))
}
