use super::*;
const AROUND: &str = "page-sidebar-around";
pub(super) fn view(f: &impl Measurements) -> Read<F> {
    let glass = sheet(f, shadow(f)?)?;
    let chosen = sample(f, PAGE, "chosen")?;
    let height = value(frame(&f.case(AROUND, &["geometry/frame"])?), "height")?;
    let line = sample(f, AROUND, "bottomLine")?;
    let style = F::object([
        ("height", text("100%")),
        ("padding", number(glass.inset)),
        ("paddingEnd", number(0.)),
        ("color", text("$label")),
    ]);
    let base = F::object([
        ("position", text("relative")),
        ("direction", text("column")),
        ("width", number(width(f)?)),
        ("overflow", text("hidden")),
        ("paddingTop", number(value(&chosen, "y")? - glass.inset)),
    ]);
    let mut parts = Vec::new();
    for (name, slot) in [
        ("header", "header"),
        ("rows", "content"),
        ("footer", "footer"),
    ] {
        let flow = F::object([
            ("direction", text("column")),
            ("marginX", number(value(&chosen, "x")? - glass.inset)),
        ]);
        parts.push(F::object([
            ("name", text(name)),
            ("only", words(&[&format!("slot:{slot}")])),
            ("style", flow),
            ("slot", text(slot)),
        ]));
    }
    let bottom = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("right", number(0.)),
        ("bottom", number(0.)),
        ("height", number(height - glass.inset - value(&line, "y")?)),
        ("direction", text("column")),
    ]);
    let stroke = F::object([
        ("height", line.at("height").clone()),
        (
            "background",
            ink(f, "tabSidebarLine", AROUND, "bottomLine")?,
        ),
    ]);
    let line = F::object([
        ("name", text("line")),
        ("source", text("measured")),
        ("style", stroke),
    ]);
    let bar = F::object([
        ("grow", number(1.)),
        ("alignItems", text("center")),
        ("paddingX", number(8.)),
        ("color", ink(f, "tabSidebarBar", AROUND, "bottom")?),
    ]);
    let bar = F::object([
        ("name", text("bar")),
        ("source", text("measured")),
        ("style", bar),
        ("slot", text("bottom-bar")),
    ]);
    parts.push(F::object([
        ("name", text("bottom-bar")),
        ("source", text("measured")),
        ("only", words(&["slot:bottom-bar"])),
        ("style", bottom),
        ("parts", list([line, bar])),
    ]));
    let panel = F::object([
        ("name", text("sheet")),
        ("source", text("measured")),
        ("style", overlay(base, &glass.style)),
        ("when", glass.when),
        ("parts", F::List(parts)),
    ]);
    let root = F::object([
        ("name", text("sidebar")),
        ("source", text("measured")),
        ("style", style),
        ("parts", list([panel])),
    ]);
    let open = list([F::object([(
        "what",
        text(
            "The glass of the sidebar: the content behind it that shows through, and the light that grows along its rim",
        ),
    )])]);
    Ok(F::object([
        ("source", text("tabView")),
        ("hands", words(&["focused", "inactive"])),
        ("open", open),
        ("root", root),
    ]))
}
pub(super) fn item(f: &impl Measurements) -> Read<F> {
    let chosen = sample(f, PAGE, "chosen")?;
    let focused = ["selected", "focused", "!inactive"];
    let style = F::object([
        ("alignItems", text("center")),
        ("width", text("fill")),
        ("height", chosen.at("height").clone()),
        ("paddingStart", number(6.)),
        ("paddingEnd", number(10.)),
        ("borderRadius", corner(f, PAGE, "chosen", 4., "light")?),
        ("whiteSpace", text("nowrap")),
        ("fontSize", number(13.)),
        ("color", ink(f, "tabSidebarInk", PAGE, "ink")?),
    ]);
    let when = list([
        condition(
            &["selected"],
            F::object([
                ("background", text("$unemphasizedSelectedContent")),
                ("color", ink(f, "tabSidebarChosenInk", PAGE, "chosenInk")?),
            ]),
        ),
        condition(
            &focused,
            F::object([
                ("background", text("$selectedContent")),
                ("color", text("$onAccent")),
            ]),
        ),
        condition(
            &["variant:section"],
            F::object([
                ("height", number(19.)),
                ("paddingBottom", number(1.)),
                ("marginTop", number(13.)),
                ("paddingStart", number(4.)),
                ("fontSize", number(11.)),
                ("fontWeight", number(600.)),
                ("color", ink(f, "tabSidebarHeading", PAGE, "heading")?),
            ]),
        ),
    ]);
    let icon = F::object([
        ("width", number(26.)),
        ("marginEnd", number(4.)),
        ("justifyContent", text("center")),
        ("alignItems", text("center")),
    ]);
    let icon = F::object([
        ("name", text("icon")),
        ("source", text("measured")),
        ("only", words(&["slot:icon"])),
        ("style", icon),
        ("slot", text("icon")),
    ]);
    let label = slot(
        "label",
        F::object([
            ("grow", number(1.)),
            ("shrink", number(1.)),
            ("minWidth", number(0.)),
        ]),
    );
    let badge = F::object([
        ("fontSize", number(10.)),
        ("fontWeight", number(600.)),
        ("color", ink(f, "tabSidebarBadge", PAGE, "badge")?),
    ]);
    let colors = list([
        condition(
            &["selected"],
            F::object([(
                "color",
                ink(
                    f,
                    "tabSidebarChosenBadge",
                    "page-sidebar-badge",
                    "chosenBadge",
                )?,
            )]),
        ),
        condition(&focused, F::object([("color", text("$onAccent"))])),
    ]);
    let badge = F::object([
        ("name", text("badge")),
        ("source", text("measured")),
        ("only", words(&["slot:badge"])),
        ("style", badge),
        ("when", colors),
        ("slot", text("badge")),
    ]);
    let plain = |name| F::object([("name", text(name)), ("slot", text(name))]);
    let root = F::object([
        ("name", text("row")),
        ("source", text("measured")),
        ("style", style),
        ("when", when),
        (
            "parts",
            list([icon, label, plain("content"), badge, plain("trailing")]),
        ),
    ]);
    Ok(F::object([("source", text("tabView")), ("root", root)]))
}
