//! SwiftUI form measurements are shared by standalone controls, list rows and sections.
use super::*;
mod fields;
mod icons;
mod radio;
mod tokens;
const CARDS: &str = "form.grouped-swiftui";
const SECTIONS: &str = "form.grouped-sections-swiftui";
const CARD: &str = "has:sections";
const GROUPED: &str = "variant:grouped";
fn sample(f: &impl Measurements, id: &str, name: &str) -> Read<F> {
    let case = f.case(id, &[&format!("scenes/light/measured/{name}")])?;
    Ok(probe(&case, id, name)?.clone())
}
fn inset(f: &impl Measurements) -> Read<f64> {
    Ok(metric(&sample(f, CARDS, "line")?, "x")? - metric(&sample(f, CARDS, "card")?, "x")?)
}
fn title(name: &str, key: &str, style: F, tests: &[&str]) -> F {
    F::object([
        ("name", text(name)),
        ("style", style),
        ("slot", text(key)),
        ("only", words(tests)),
    ])
}
fn stacked() -> F {
    F::object([
        ("direction", text("column")),
        ("alignItems", text("stretch")),
    ])
}

pub(in crate::builders::appkit) fn build(f: &impl Measurements, kind: &str) -> Read<F> {
    match kind {
        "form" => form(f),
        "icon-label" => icons::icon_label(f),
        "radio-group" => radio::group(f),
        "card-section" => section(f),
        "card-row" => Ok(F::object([
            (
                "row",
                condition(
                    &[CARD],
                    F::object([
                        ("minHeight", number(0.)),
                        ("paddingStart", number(0.)),
                        ("paddingEnd", number(0.)),
                        ("paddingY", number(inset(f)?)),
                    ]),
                ),
            ),
            (
                "content",
                condition(
                    &[CARD],
                    F::object([
                        ("grow", number(1.)),
                        ("minWidth", number(0.)),
                        ("direction", text("column")),
                        ("alignItems", text("stretch")),
                    ]),
                ),
            ),
            ("hand", text("number:sections")),
        ])),
        "card-switch" => switch(f),
        _ => Err(format!("unknown form part {kind}")),
    }
}

pub(in crate::builders::appkit) fn layer(
    f: &impl Measurements,
    kind: &str,
    mut look: F,
) -> Read<F> {
    let mut root = look.at("root").clone();
    match kind {
        "radio-item" => {
            radio::item(&mut root)?;
            look.put("source", text("radioGroup"));
        }
        "form-entry" => fields::entry(f, &mut root)?,
        "card-field" => fields::card(&mut root),
        "token-field" => tokens::apply(f, &mut root)?,
        _ => return Err(format!("unknown form layer {kind}")),
    }
    look.put("root", root);
    Ok(look)
}
fn form(f: &impl Measurements) -> Read<F> {
    let fields = "form-fields-swiftui";
    let title = sample(f, fields, "title")?;
    let field = sample(f, fields, "field")?;
    let card = sample(f, CARDS, "card")?;
    let fit = |id| {
        value(
            f.case(id, &["geometry/fittingSize"])?
                .at("geometry")
                .at("fittingSize"),
            "height",
        )
    };
    let gap = fit("form-swiftui")? - 2. * fit("checkbox.swiftui-swiftui-regular-checked")?;
    let style = F::object([
        ("direction", text("column")),
        ("alignItems", text("start")),
        ("gap", number(gap)),
        ("color", text("$label")),
    ]);
    let tracks = F::object([
        ("kind", text("tracks")),
        (
            "tracks",
            list([text("auto"), F::object([("fr", number(1.))])]),
        ),
    ]);
    let columns = F::object([
        ("display", text("grid")),
        ("width", text("fill")),
        ("alignItems", text("center")),
        ("alignContent", text("center")),
        ("gridTemplateColumns", tracks),
        (
            "columnGap",
            number(metric(&field, "x")? - metric(&title, "x")? - metric(&title, "width")?),
        ),
    ]);
    let grouped = F::object([
        ("width", text("fill")),
        ("alignItems", text("stretch")),
        ("paddingX", number(metric(&card, "x")?)),
        ("paddingY", number(metric(&card, "y")?)),
    ]);
    let first = sample(f, SECTIONS, "firstCard")?;
    let second = sample(f, SECTIONS, "secondCard")?;
    let mut flow = stacked();
    flow.put(
        "gap",
        number(nearest(
            metric(&second, "y")? - metric(&first, "y")? - metric(&first, "height")?,
        )),
    );
    let sections = F::object([
        ("name", text("sections")),
        ("only", words(&[GROUPED])),
        ("style", flow),
        ("slot", text("content")),
    ]);
    let row = F::object([
        ("name", text("row")),
        ("only", words(&["!variant:grouped"])),
        ("repeat", text("slot:content")),
        ("style", F::object([("minWidth", number(0.))])),
        (
            "when",
            list([
                condition(
                    &["has:titled", "!odd"],
                    F::object([("justifySelf", text("end"))]),
                ),
                condition(&["has:titled", "odd"], stacked()),
            ]),
        ),
        (
            "parts",
            list([F::object([("name", text("item")), ("slot", text("item"))])]),
        ),
    ]);
    let root = F::object([
        ("name", text("form")),
        ("source", text("measured")),
        ("style", style),
        (
            "when",
            list([
                condition(&["has:titled"], columns),
                condition(&[GROUPED], grouped),
            ]),
        ),
        ("parts", list([sections, row])),
    ]);
    Ok(F::object([
        ("source", text("form")),
        ("hands", words(&["number:sections"])),
        ("root", root),
    ]))
}

fn section(f: &impl Measurements) -> Read<F> {
    let first = sample(f, SECTIONS, "firstCard")?;
    let pad = number(inset(f)?);
    let heading = sample(f, SECTIONS, "title")?;
    let footer = sample(f, SECTIONS, "footer")?;
    let y = metric(&sample(f, CARDS, "card")?, "y")?;
    let gap = round(metric(&first, "y")? - y - metric(&heading, "lineHeight")?);
    let corner = sample(f, CARDS, "cardCorner")?;
    let missing = metric(&corner, "width")? * metric(&corner, "height")? - metric(&corner, "area")?;
    let radius = nearest((missing / (1. - std::f64::consts::FRAC_PI_4)).sqrt());
    let heading = title(
        "card-title",
        "title",
        F::object([
            ("whiteSpace", text("nowrap")),
            ("paddingX", pad.clone()),
            ("fontWeight", number(600.)),
        ]),
        &["slot:title"],
    );
    let card_style = F::object([
        ("direction", text("column")),
        ("borderRadius", number(radius)),
        (
            "background",
            F::Text(f.color_field("formCard", CARDS, "card", "color")?),
        ),
    ]);
    let line = F::object([
        ("name", text("card-line")),
        ("only", words(&["!first"])),
        (
            "style",
            F::object([
                (
                    "height",
                    number(metric(&sample(f, CARDS, "line")?, "height")?),
                ),
                (
                    "background",
                    F::Text(f.color("formLine", CARDS, "lineColor")?),
                ),
            ]),
        ),
    ]);
    let item = F::object([
        ("name", text("card-item")),
        ("style", column()),
        ("slot", text("item")),
    ]);
    let row = F::object([
        ("name", text("card-row")),
        ("repeat", text("slot:content")),
        (
            "style",
            F::object([("direction", text("column")), ("paddingX", pad.clone())]),
        ),
        ("parts", list([line, item])),
    ]);
    let card = F::object([
        ("name", text("card")),
        ("style", card_style),
        ("parts", list([row])),
    ]);
    let footer = title(
        "card-footer",
        "footer",
        F::object([
            ("paddingX", pad),
            ("fontSize", number(metric(&footer, "fontSize")?)),
            (
                "color",
                F::Text(f.color_field("formFooter", SECTIONS, "footer", "color")?),
            ),
        ]),
        &["slot:footer"],
    );
    Ok(F::object([
        ("name", text("card-section")),
        ("source", text("measured")),
        ("only", words(&[CARD])),
        (
            "style",
            F::object([("direction", text("column")), ("gap", number(gap))]),
        ),
        ("parts", list([heading, card, footer])),
    ]))
}
fn switch(f: &impl Measurements) -> Read<F> {
    let y = metric(&sample(f, CARDS, "card")?, "y")?;
    let knob = sample(f, CARDS, "on")?;
    let line = metric(&sample(f, CARDS, "line")?, "y")?;
    let height = round(line - y - 2. * inset(f)?);
    let top = round(2. * (metric(&knob, "y")? + metric(&knob, "height")? / 2.) - y - line);
    Ok(F::object([
        (
            "row",
            condition(
                &[CARD],
                F::object([
                    ("width", text("fill")),
                    ("justifyContent", text("spaceBetween")),
                    ("height", number(height)),
                ]),
            ),
        ),
        (
            "track",
            condition(&[CARD], F::object([("marginTop", number(top))])),
        ),
    ]))
}
