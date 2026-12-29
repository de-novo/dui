//! Font panel before the host supplies a selected family.
use super::*;
use values::overlay;
const ID: &str = "font-picker";
const WHITE: &str = "color-picker-white";

fn lights(f: &impl Measurements) -> Read<F> {
    let mut buttons = Vec::new();
    for name in ["close", "minimize", "zoom"] {
        let rim = f.color(&format!("{name}ToolRim"), WHITE, &format!("{name}Rim"))?;
        let color = f.color(&format!("{name}Tool"), WHITE, name)?;
        let style = F::object([
            ("square", number(10.)),
            ("borderRadius", number(5.)),
            ("background", F::Text(rim)),
            ("color", F::Text(color)),
        ]);
        buttons.push(F::object([
            ("name", text(name)),
            ("source", text("measured")),
            ("style", style),
            ("glyph", text("tool-button")),
        ]));
    }
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(12.)),
        ("top", number(14.)),
        ("gap", number(7.)),
    ]);
    Ok(F::object([
        ("name", text("window-buttons")),
        ("style", style),
        ("parts", F::List(buttons)),
    ]))
}
fn tools(f: &impl Measurements) -> Read<[F; 2]> {
    let base = F::object([
        ("position", text("absolute")),
        ("top", number(8.)),
        ("height", number(22.)),
        ("borderRadius", number(11.)),
        ("alignItems", text("center")),
        ("whiteSpace", text("nowrap")),
        ("background", F::Text(f.color("fontToolFill", ID, "pill")?)),
    ]);
    let mut capsule = overlay(
        base,
        &glass::lighting(f, "fontTool", ID, "pill", "pillRim")?,
    );
    capsule.put("boxShadow", glass::cast(f, ID, "shadow", 8., 30.)?);
    let when = list([condition(
        &["inactive"],
        F::object([("boxShadow", text("none"))]),
    )]);
    f.unique_glyph("font-magnifier",F::object([("viewBox",text("0 0 11 11")),("d",text("M4.3 .85A3.8 3.8 0 1 1 4.3 8.45A3.8 3.8 0 1 1 4.3 .85ZM7.05 7.65L9.6 10.2M7.3 7.4L9.85 9.95")),("source",text("drawn")),("stroke",number(1.15))]))?;
    let sizes = overlay(
        capsule.clone(),
        &F::object([
            ("textWidthRounding", text("none")),
            ("left", number(263.5)),
            ("width", number(27.5)),
            ("justifyContent", text("center")),
            ("fontSize", number(11.)),
            ("fontWeight", number(300.)),
            ("letterSpacing", number(0.4)),
            ("paddingStart", number(0.4)),
            ("lineHeight", number(14.)),
            ("color", ink(f, "fontToolInk", ID, "sizes")?),
        ]),
    );
    let letters = F::object([("name", text("letters")), ("text", text("Aa"))]);
    let sizes = F::object([
        ("name", text("sizes")),
        ("source", text("measured")),
        ("style", sizes),
        ("when", when.clone()),
        ("parts", list([letters])),
    ]);
    let search = overlay(
        capsule,
        &F::object([
            ("left", number(303.)),
            ("right", number(8.)),
            ("alignItems", text("start")),
            ("paddingStart", number(18.)),
            ("paddingTop", number(2.)),
            ("fontSize", number(13.)),
            ("fontWeight", number(500.)),
            ("lineHeight", number(16.)),
            ("color", ink(f, "fontSearchInk", ID, "words")?),
        ]),
    );
    let icon = F::object([
        ("position", text("absolute")),
        ("left", number(5.)),
        ("top", number(5.)),
        ("square", number(11.)),
        ("color", ink(f, "fontSearchMark", ID, "magnifier")?),
    ]);
    let mark = F::object([
        ("name", text("magnifier")),
        ("source", text("measured")),
        ("glyph", text("font-magnifier")),
        ("style", icon),
    ]);
    let words = F::object([("name", text("words")), ("text", text("Search"))]);
    let search = F::object([
        ("name", text("search")),
        ("source", text("measured")),
        ("style", search),
        ("when", when),
        ("parts", list([mark, words])),
    ]);
    Ok([sizes, search])
}

pub(in crate::builders::appkit) fn panel(f: &impl Measurements) -> Read<F> {
    let case = f.case(ID, &["geometry/frame"])?;
    let frame = frame(&case);
    let glass = glass::font_sheet(f)?;
    let style = F::object([
        ("position", text("relative")),
        ("direction", text("column")),
        ("alignItems", text("stretch")),
        ("width", frame.at("width").clone()),
        ("height", frame.at("height").clone()),
        ("paddingStart", number(243.)),
    ]);
    let wide = f.case("font-picker-accessory", &["geometry/frame"])?;
    let when = list([condition(
        &["slot:accessory"],
        F::object([("width", wide.at("geometry").at("frame").at("width").clone())]),
    )]);
    let hint = F::object([
        ("grow", number(1.)),
        ("height", number(0.)),
        ("paddingStart", number(4.)),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("color", text("$tertiaryLabel")),
        ("fontSize", number(13.)),
        ("lineHeight", number(16.)),
        ("whiteSpace", text("nowrap")),
    ]);
    let page = F::object([
        ("name", text("page")),
        ("style", hint),
        ("text", text("Please select a font.")),
    ]);
    let line = F::object([
        ("height", number(1.)),
        ("shrink", number(0.)),
        ("background", F::Text(f.color("panelLine", WHITE, "line")?)),
    ]);
    let line = F::object([
        ("name", text("line")),
        ("source", text("measured")),
        ("style", line),
        ("only", words(&["slot:accessory"])),
    ]);
    let flow = F::object([
        ("shrink", number(0.)),
        ("direction", text("column")),
        ("alignItems", text("stretch")),
    ]);
    let accessory = F::object([
        ("name", text("accessory")),
        ("only", words(&["slot:accessory"])),
        ("style", flow),
        ("slot", text("accessory")),
    ]);
    let place = F::object([
        ("position", text("absolute")),
        ("left", number(8.)),
        ("top", number(38.)),
        ("bottom", number(8.)),
        ("width", number(235.)),
    ]);
    let sheet = F::object([
        ("name", text("sheet")),
        ("source", text("measured")),
        ("style", overlay(place, glass.at("style"))),
        ("when", glass.at("when").clone()),
    ]);
    let lights = lights(f)?;
    let [sizes, search] = tools(f)?;
    let root = F::object([
        ("name", text("panel")),
        ("source", text("measured")),
        ("style", style),
        ("when", when),
        (
            "parts",
            list([page, line, accessory, sheet, lights, sizes, search]),
        ),
    ]);
    let open=list([text("The families of the machine, which AppKit puts into its list only on a screen, and the typefaces of a chosen one"),text("The glass of the list and of the tools: the content behind it that shows through"),note("The magnifier"),text("The letters of the button beside the search field, which AppKit has as a picture")].map(|what|F::object([("what",what)])));
    Ok(F::object([
        ("source", text("fontPanel")),
        ("open", open),
        ("root", root),
    ]))
}
