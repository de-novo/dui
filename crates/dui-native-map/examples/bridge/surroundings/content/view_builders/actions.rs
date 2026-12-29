//! App bar actions share one highlight object, but still check the focus
//! sample of every button using it.
use super::*;
use buttons::{centered, slot};
use facts::call;
pub(super) fn spot() -> Outcome {
    let reach = views::apply("view-reach", NONE, NONE, NONE)?;
    let radius = as_number(reach);
    let style = object([
        ("position", text("absolute")),
        ("left", text("50%")),
        ("top", text("50%")),
        ("marginStart", numeric(-radius)),
        ("marginTop", numeric(-radius)),
        ("square", numeric(2. * radius)),
        ("borderRadius", reach),
    ]);
    Ok(object([
        ("name", text("halo")),
        ("style", style),
        ("when", views::apply("view-highlights", NONE, NONE, NONE)?),
    ]))
}
fn icon_style() -> Js {
    object([("square", numeric(24.))])
}
fn validate(facts: Js, id: &str) -> Outcome {
    call(
        facts,
        "paint",
        &[
            text(&format!("{id}-focused")),
            text("halo"),
            text("$highlight"),
        ],
    )?;
    Ok(Js(3).field("spot"))
}
fn toolbar(facts: Js) -> Outcome {
    let height = single_size(facts, "toolbar")?.field("height");
    let style = object([
        ("alignItems", text("center")),
        ("minHeight", height),
        ("color", text("$textPrimary")),
    ]);
    let items = object([
        ("name", text("items")),
        ("style", object([("alignItems", text("center"))])),
        ("slot", text("content")),
    ]);
    Ok(object([
        ("name", text("bar")),
        ("style", style),
        ("parts", list(&[items])),
    ]))
}
fn single_size(facts: Js, id: &str) -> Outcome {
    call(facts, "size", &[text(id)])
}
fn toolbar_button(facts: Js) -> Outcome {
    let size = single_size(facts, "toolbar-button-icon")?;
    let side = call(facts, "label", &[text("toolbar-button")])?
        .field("frame")
        .field("x");
    let color = |id| call(facts, "textColor", &[text(id), text("$textPrimary")]);
    color("toolbar-button-disabled")?;
    let style = spread(
        centered()?,
        object([
            ("minWidth", size.field("width")),
            ("minHeight", size.field("height")),
            ("paddingX", side),
            ("color", color("toolbar-button")?),
        ]),
    );
    let halo = validate(facts, "toolbar-button")?;
    let square = icon_style();
    put(square, "color", text("$control"));
    let label = slot("label", NONE)?;
    put(label, "only", list(&[text("!slot:icon")]));
    let parts = list(&[halo, slot("icon", square)?, label, slot("content", NONE)?]);
    Ok(object([
        ("name", text("button")),
        ("type", text("button")),
        ("style", style),
        ("parts", parts),
    ]))
}
fn menu(facts: Js) -> Outcome {
    let size = single_size(facts, "menu-button")?;
    let dots = call(
        facts,
        "drawable",
        &[
            text("menu-button"),
            text("OverflowMenuButton"),
            text("image"),
        ],
    )?;
    let style = object([
        ("alignItems", text("center")),
        ("width", size.field("width")),
        ("height", size.field("height")),
        ("paddingStart", dots.field("x")),
        ("color", text("$control")),
    ]);
    let place = spread(centered()?, object([("square", dots.field("width"))]));
    let glyph = object([
        ("name", text("i")),
        ("only", list(&[text("!slot:icon")])),
        ("style", icon_style()),
        ("glyph", text("more")),
    ]);
    let inner = list(&[
        validate(facts, "menu-button")?,
        glyph,
        slot("icon", icon_style())?,
    ]);
    let child = object([("name", text("place")), ("style", place), ("parts", inner)]);
    Ok(object([
        ("name", text("button")),
        ("style", style),
        ("parts", list(&[child])),
    ]))
}
fn back(facts: Js) -> Outcome {
    let size = single_size(facts, "back-button")?;
    let style = spread(
        centered()?,
        object([
            ("width", size.field("width")),
            ("height", size.field("height")),
            ("color", text("$control")),
        ]),
    );
    let glyph = object([
        ("name", text("i")),
        ("style", icon_style()),
        ("glyph", text("back")),
    ]);
    let parts = list(&[validate(facts, "back-button")?, glyph]);
    Ok(object([
        ("name", text("button")),
        ("style", style),
        ("parts", parts),
    ]))
}
pub(super) fn apply(op: &str, facts: Js) -> Outcome {
    let root = match op {
        "action-toolbar" => toolbar(facts)?,
        "action-toolbar-button" => toolbar_button(facts)?,
        "action-menu" => menu(facts)?,
        "action-back" => back(facts)?,
        "action-zoom" => object([
            ("name", text("button")),
            ("style", centered()?),
            ("parts", list(&[slot("content", NONE)?])),
        ]),
        _ => unreachable!(),
    };
    views::apply("view-look", root, NONE, NONE)
}
