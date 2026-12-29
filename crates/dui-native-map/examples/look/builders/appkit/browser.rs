//! Column borders and branch marks use the measured row and separator origins.
use super::*;

const PLAIN: &str = "column-browser";
const CHOSEN: &str = "column-browser-chosen";
const TITLED: &str = "column-browser-titled";
const CELLS: &str = "variant:cells";
const LIT: &[&str] = &["selected", "focused", "!inactive"];

pub(super) fn browser(f: &impl Measurements) -> Read<F> {
    let case = f.case(TITLED, &["geometry/frame", "scenes/light/measured/line"])?;
    let line = probe(&case, TITLED, "line")?;
    let gap = round(
        (value(frame(&case), "width")? - 3. * (metric(line, "x")? + metric(line, "width")?)) / 2.,
    );
    let column = F::object([
        ("name", text("column")),
        (
            "style",
            F::object([
                ("grow", number(1.)),
                ("minWidth", number(0.)),
                ("direction", text("column")),
            ]),
        ),
        ("slot", text("item")),
        ("stretch", F::Bool(true)),
    ]);
    let columns = F::object([
        ("name", text("columns")),
        ("repeat", text("slot:content")),
        (
            "style",
            F::object([
                ("grow", number(1.)),
                ("flexBasis", number(0.)),
                ("minWidth", number(0.)),
                ("direction", text("row")),
                ("alignItems", text("stretch")),
            ]),
        ),
        ("parts", list([column])),
    ]);
    let style = F::object([
        ("width", text("fill")),
        ("height", text("fill")),
        ("background", text("$textBackground")),
        ("color", text("$controlText")),
    ]);
    let when = list([
        condition(
            &["has:titled"],
            F::object([("paddingTop", number(metric(line, "y")?))]),
        ),
        condition(
            &["has:titled|separated-columns"],
            F::object([("gap", number(gap))]),
        ),
    ]);
    let root = F::object([
        ("name", text("browser")),
        ("source", text("measured")),
        ("style", style),
        ("when", when),
        ("parts", list([columns])),
    ]);
    Ok(F::object([
        ("source", text("browser")),
        ("plain", words(&["cells"])),
        (
            "hands",
            words(&[
                "variant",
                "inactive",
                "number:titled",
                "number:separated-columns",
            ]),
        ),
        (
            "open",
            list([F::object([
                ("if", words(&["has:titled"])),
                (
                    "what",
                    text("The titles over the columns: AppKit keeps their room and writes none"),
                ),
            ])]),
        ),
        ("root", root),
    ]))
}

pub(super) fn column(f: &impl Measurements) -> Read<F> {
    let case = f.case(CHOSEN, &["scenes/light/measured/chosen"])?;
    let chosen = probe(&case, CHOSEN, "chosen")?;
    let x = metric(chosen, "x")?;
    let style = F::object([
        ("position", text("relative")),
        ("direction", text("column")),
        ("width", text("fill")),
        ("grow", number(1.)),
        (
            "paddingTop",
            number(metric(chosen, "y")? - metric(chosen, "height")?),
        ),
        ("paddingStart", number(x)),
        ("paddingEnd", number(x + 1.)),
    ]);
    let when = list([condition(
        &[CELLS],
        F::object([
            ("paddingTop", number(0.)),
            ("paddingStart", number(0.)),
            ("paddingEnd", number(0.)),
        ]),
    )]);
    // AppKit rounds the separator up just below half a point.
    let border = F::object([
        ("position", text("absolute")),
        ("top", number(0.)),
        ("bottom", number(0.)),
        ("right", number(-0.49)),
        ("width", number(1.)),
        (
            "background",
            text(&f.color_field("browserLine", PLAIN, "line", "color")?),
        ),
    ]);
    let hidden = condition(
        &["has:empty", "!has:titled|separated-columns"],
        F::object([("width", number(0.))]),
    );
    let line = F::object([
        ("name", text("line")),
        ("source", text("measured")),
        ("style", border),
        ("when", list([hidden])),
    ]);
    let rows = F::object([
        ("name", text("rows")),
        ("style", super::super::column()),
        ("slot", text("content")),
    ]);
    let root = F::object([
        ("name", text("column")),
        ("source", text("measured")),
        ("style", style),
        ("when", when),
        ("parts", list([line, rows])),
    ]);
    Ok(F::object([
        ("source", text("browser")),
        ("hands", words(&["variant", "focused", "inactive"])),
        ("root", root),
    ]))
}

fn arrow(f: &impl Measurements, row: Option<&F>) -> Read<F> {
    let color = |token, id, key| f.color_field(token, id, key, "color").map(F::Text);
    let (id, name, draw, variant, x, y, ink, when) = if let Some(row) = row {
        (
            CHOSEN,
            "browser-step",
            "sideChevron",
            "!variant:cells",
            metric(row, "x")?,
            metric(row, "y")?,
            color("browserArrow", PLAIN, "arrow")?,
            list([
                condition(
                    &["selected"],
                    F::object([("color", color("browserChosenArrow", CHOSEN, "chosenArrow")?)]),
                ),
                condition(LIT, F::object([("color", text("$onAccent"))])),
            ]),
        )
    } else {
        (
            "column-browser.cells",
            "browser-cell-step",
            "triangle",
            CELLS,
            0.,
            16.,
            color("browserInk", PLAIN, "ink")?,
            list([]),
        )
    };
    let case = f.case(
        id,
        &[
            "scenes/light/measured/chosenArrow",
            "scenes/light/measured/line",
        ],
    )?;
    let mark = probe(&case, id, "chosenArrow")?;
    f.register_glyph(name, panels::directed_shape(mark, draw, "right")?)?;
    let width = metric(mark, "width")?;
    let right = metric(probe(&case, id, "line")?, "x")? - metric(mark, "x")? - width - x;
    let style = F::object([
        ("position", text("absolute")),
        ("top", number(round(metric(mark, "y")? - y))),
        ("right", number(round(right))),
        ("width", number(width)),
        ("height", number(metric(mark, "height")?)),
        ("color", ink),
    ]);
    Ok(F::object([
        ("name", text("arrow")),
        ("source", text("measured")),
        ("glyph", text(name)),
        ("only", words(&["has:children", variant])),
        ("style", style),
        ("when", when),
    ]))
}

pub(super) fn row(f: &impl Measurements) -> Read<F> {
    let case = f.case(CHOSEN, &["scenes/light/measured/chosen"])?;
    let chosen = probe(&case, CHOSEN, "chosen")?;
    let h = metric(chosen, "height")?;
    let missing = metric(chosen, "width")? * h - metric(chosen, "area")?;
    let radius = round((missing / (4. - std::f64::consts::PI)).sqrt());
    let style = F::object([
        ("position", text("relative")),
        ("width", text("fill")),
        ("height", number(h)),
        ("paddingStart", number(8.)),
        ("whiteSpace", text("nowrap")),
        ("borderRadius", number(radius)),
        ("alignItems", text("start")),
        (
            "color",
            F::Text(f.color_field("browserInk", PLAIN, "ink", "color")?),
        ),
        ("fontSize", number(13.)),
    ]);
    let when = list([
        condition(
            &["selected"],
            F::object([
                ("background", text("$unemphasizedSelectedContent")),
                (
                    "color",
                    F::Text(f.color_field("browserChosenInk", CHOSEN, "chosenInk", "color")?),
                ),
            ]),
        ),
        condition(
            LIT,
            F::object([
                ("background", text("$selectedContent")),
                ("color", text("$onAccent")),
            ]),
        ),
        condition(
            &[CELLS],
            F::object([
                ("height", number(16.)),
                ("paddingStart", number(0.)),
                ("borderRadius", number(0.)),
                ("alignItems", text("center")),
            ]),
        ),
    ]);
    let icon = F::object([
        ("name", text("icon")),
        ("source", text("measured")),
        ("only", words(&["slot:icon"])),
        (
            "style",
            F::object([("marginEnd", number(2.)), ("alignSelf", text("center"))]),
        ),
        ("slot", text("icon")),
    ]);
    let label = slot(
        "label",
        F::object([
            ("shrink", number(1.)),
            ("minWidth", number(0.)),
            ("overflow", text("hidden")),
        ]),
    );
    let parts = list([icon, label, arrow(f, Some(chosen))?, arrow(f, None)?]);
    let root = F::object([
        ("name", text("row")),
        ("source", text("measured")),
        ("style", style),
        ("when", when),
        ("parts", parts),
    ]);
    Ok(F::object([("source", text("browser")), ("root", root)]))
}
