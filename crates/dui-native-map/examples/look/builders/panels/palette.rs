//! Menu palette and small or medium action rows share the same content slots.
use super::*;
const ID: &str = "menu-palette";
const RAISED: f64 = 2.;
pub(super) fn palette(f: &impl Measurements) -> Read<F> {
    let width = value(frame(&f.case(ID, &["geometry/frame"])?), "width")?;
    let row = |side: f64, height: f64| {
        F::object([
            ("width", number(width - 2. * side)),
            ("height", number(height)),
            ("marginStart", number(side)),
            ("marginEnd", number(side)),
        ])
    };
    let mut style = row(18., 54.);
    style.put("alignItems", text("start"));
    let place = F::object([
        ("name", text("place")),
        (
            "style",
            F::object([
                ("grow", number(1.)),
                ("flexBasis", number(0.)),
                ("minWidth", number(0.)),
                ("justifyContent", text("center")),
            ]),
        ),
        ("repeat", text("slot:content")),
        ("slot", text("item")),
    ]);
    Ok(F::object([
        ("source", text("menu")),
        ("hands", words(&["number:small", "number:medium"])),
        (
            "open",
            list([gap(
                &["!has:small|medium"],
                "A palette with more pictures than its row has room for, which a finger moves along",
            )]),
        ),
        (
            "root",
            F::object([
                ("name", text("row")),
                ("source", text("measured")),
                ("style", style),
                (
                    "when",
                    list([
                        condition(&["has:small"], row(8., 31.67)),
                        condition(&["has:medium"], row(8., 57.)),
                    ]),
                ),
                ("parts", list([place])),
            ]),
        ),
    ]))
}

pub(super) fn swatch(f: &impl Measurements) -> Read<F> {
    let measured = f.case(ID, &["scenes/light/measured/swatch"])?;
    let side = round(value(probe(&measured, ID, "swatch")?, "height")?);
    let chosen = F::object([
        ("name", text("chosen")),
        ("only", words(&["checked", "!has:small|medium"])),
        (
            "style",
            F::object([
                ("position", text("absolute")),
                ("left", text("50%")),
                ("top", number(-RAISED)),
                ("marginStart", number(-side / 2.)),
                ("square", number(side)),
                ("borderRadius", number(8.3)),
                ("background", apart(f, "menuChosen", ID, "swatch")?),
            ]),
        ),
    ]);
    let top = |when: &str, at: f64| condition(&[when], F::object([("top", number(at))]));
    let icon = F::object([
        ("name", text("icon")),
        ("only", words(&["slot:icon"])),
        (
            "style",
            F::object([
                ("position", text("relative")),
                ("top", number(round(side / 2. - RAISED))),
                ("width", number(0.)),
                ("height", number(0.)),
                ("alignItems", text("center")),
                ("justifyContent", text("center")),
            ]),
        ),
        (
            "when",
            list([top("has:small", 16.), top("has:medium", 18.)]),
        ),
        ("slot", text("icon")),
    ]);
    let label = F::object([
        ("name", text("label")),
        ("only", words(&["has:medium"])),
        (
            "style",
            F::object([
                ("position", text("absolute")),
                ("left", number(0.)),
                ("right", number(0.)),
                ("top", number(34.)),
                ("justifyContent", text("center")),
                ("fontSize", number(12.)),
                ("lineHeight", number(16.)),
                ("fontWeight", number(500.)),
                ("whiteSpace", text("nowrap")),
                ("color", apart(f, "menuName", "menu-medium", "words.name")?),
            ]),
        ),
        ("slot", text("label")),
    ]);
    Ok(F::object([
        ("source", text("menu")),
        (
            "open",
            list([gap(
                &["pressed"],
                "A picture while it is touched: nothing touches the simulated screen",
            )]),
        ),
        (
            "root",
            F::object([
                ("name", text("swatch")),
                ("source", text("measured")),
                (
                    "style",
                    F::object([
                        ("position", text("relative")),
                        ("direction", text("column")),
                        ("alignItems", text("center")),
                        ("width", text("100%")),
                    ]),
                ),
                (
                    "when",
                    list([
                        condition(
                            &["variant:destructive"],
                            F::object([("color", text("$menuDestructive"))]),
                        ),
                        condition(&["disabled"], F::object([("color", text("$menuOff"))])),
                    ]),
                ),
                ("parts", list([chosen, icon, label])),
            ]),
        ),
    ]))
}
