//! Edit widgets derive their line and button geometry from measured frames.
use super::*;
use buttons::{background, centered, when};
use facts::call;
fn word(name: &str, medium: bool, only: &str, color: Js) -> Outcome {
    let style = object([
        ("grow", numeric(1.)),
        ("shrink", numeric(1.)),
        ("minWidth", numeric(0.)),
    ]);
    if color != NONE {
        put(style, "color", color)
    }
    let item = views::apply(
        "view-text",
        text(name),
        if medium { text("medium") } else { NONE },
        style,
    )?;
    if !only.is_empty() {
        put(item, "only", list(&[text(only)]))
    }
    Ok(item)
}
fn underline(side: Js, below: f64, height: Js, focused: Js) -> Js {
    let dim = |n, unit| {
        object([
            ("kind", text("dimension")),
            ("value", numeric(n)),
            ("unit", text(unit)),
        ])
    };
    let terms = list(&[dim(100., "percent"), dim(-below, "dp")]);
    let sum = object([("kind", text("sum")), ("terms", terms)]);
    let top = object([("kind", text("lengthExpression")), ("expression", sum)]);
    let style = object([
        ("position", text("absolute")),
        ("left", side),
        ("right", side),
        ("top", top),
        ("height", height),
        ("background", text("$control")),
    ]);
    let states = list(&[
        when(
            ["focused"],
            object([("height", focused), ("background", text("$accent"))]),
        ),
        when(["error"], background(text("$error"))),
    ]);
    object([("name", text("line")), ("style", style), ("when", states)])
}
fn field(facts: Js, id: Js) -> Outcome {
    let id = if id == NONE { text("text-field") } else { id };
    let height = call(facts, "size", &[id])?.field("height");
    let frame = call(facts, "label", &[id])?.field("frame");
    let sample = |name, axis, color| call(facts, "run", &[name, text(axis), text(color)]);
    let line = sample(id, "column", "$control")?;
    let thick = sample(add(id, text("-focused")), "column", "$accent")?;
    let side = sample(id, "row", "$control")?.field("start");
    let below = as_number(height) - as_number(line.field("start"));
    let x = frame.field("x");
    let y = frame.field("y");
    let bottom = as_number(height) - as_number(y) - as_number(frame.field("height"));
    let style = object([
        ("alignItems", text("center")),
        ("padding", list(&[y, x, numeric(bottom), x])),
        ("minHeight", height),
        (
            "color",
            call(facts, "textColor", &[id, text("$textPrimary")])?,
        ),
    ]);
    let hint = call(
        facts,
        "textColor",
        &[text("text-field-hint"), text("$hint")],
    )?;
    let empty = object([
        ("name", text("empty")),
        (
            "only",
            list(&[text("!slot:text|content|placeholder|label")]),
        ),
        (
            "style",
            object([("grow", numeric(1.)), ("minHeight", frame.field("height"))]),
        ),
    ]);
    let parts = list(&[
        word("text", false, "", NONE)?,
        word("content", false, "", NONE)?,
        word("placeholder", false, "!slot:text|content", hint)?,
        word(
            "label",
            false,
            "!slot:text|content|placeholder",
            text("$hint"),
        )?,
        empty,
        underline(side, below, line.field("length"), thick.field("length")),
    ]);
    Ok(object([
        ("name", text("field")),
        ("type", text("medium")),
        ("style", style),
        ("parts", parts),
    ]))
}
fn glyph(name: &str, shape: &str, bounds: Js) -> Outcome {
    let style = spread(centered()?, bounds);
    put(style, "color", text("$control"));
    let picture = object([
        ("name", text("i")),
        ("style", object([("square", numeric(24.))])),
        ("glyph", text(shape)),
    ]);
    Ok(object([
        ("name", text(name)),
        ("style", style),
        ("parts", list(&[picture])),
    ]))
}
fn search(facts: Js) -> Outcome {
    let expanded = text("search-field-expanded");
    let query = text("search-field-query-expanded");
    let bar = call(facts, "size", &[expanded])?;
    let plate = call(
        facts,
        "view",
        &[expanded, text("LinearLayout"), numeric(2.)],
    )?;
    let icon = call(facts, "view", &[expanded, text("ImageView")])?;
    let label = call(facts, "label", &[expanded])?.field("frame");
    let typed = call(facts, "view", &[expanded, text("SearchAutoComplete")])?;
    let clear = call(facts, "view", &[query, text("ImageView"), numeric(1.)])?;
    let end = as_number(bar.field("width"))
        - as_number(plate.field("x"))
        - as_number(plate.field("width"));
    let height = bar.field("height");
    let style = object([
        ("alignItems", text("center")),
        ("minHeight", height),
        ("minWidth", height),
        (
            "color",
            call(facts, "textColor", &[query, text("$textPrimary")])?,
        ),
    ]);
    let collapsed = glyph("collapsed", "search", object([("square", height)]))?;
    put(
        collapsed,
        "only",
        list(&[text("!expanded"), text("!slot:text|placeholder")]),
    );
    let frame_style = object([
        ("alignItems", text("center")),
        ("grow", numeric(1.)),
        ("paddingStart", icon.field("x")),
        ("paddingEnd", numeric(end)),
        ("height", height),
    ]);
    let start = as_number(label.field("x")) - as_number(plate.field("x"));
    let bottom =
        as_number(height) - 2. * as_number(typed.field("y")) - as_number(typed.field("height"));
    let body = object([
        ("alignItems", text("center")),
        ("grow", numeric(1.)),
        ("height", height),
        ("paddingStart", numeric(start)),
        ("paddingBottom", numeric(bottom)),
    ]);
    let hint = call(facts, "textColor", &[expanded, text("$hint")])?;
    let clear = glyph(
        "clear",
        "clear",
        object([
            ("width", clear.field("width")),
            ("height", clear.field("width")),
        ]),
    )?;
    put(clear, "only", list(&[text("slot:text")]));
    let line_style = object([
        ("position", text("absolute")),
        ("left", numeric(0.)),
        ("right", numeric(0.)),
        ("bottom", numeric(0.4)),
        ("height", numeric(0.6)),
        ("background", text("$control")),
    ]);
    let line = object([
        ("name", text("line")),
        ("only", list(&[text("!part:surface")])),
        ("style", line_style),
        (
            "when",
            list(&[when(["focused"], background(text("$accent")))]),
        ),
    ]);
    let items = list(&[
        word("text", true, "slot:text", NONE)?,
        word("placeholder", true, "!slot:text", hint)?,
        clear,
        line,
    ]);
    let inner = object([("name", text("plate")), ("style", body), ("parts", items)]);
    let image = glyph(
        "icon",
        "search",
        object([
            ("width", icon.field("width")),
            ("height", icon.field("height")),
        ]),
    )?;
    let frame = object([
        ("name", text("frame")),
        ("only", list(&[text("slot:text|placeholder")])),
        ("style", frame_style),
        ("parts", list(&[image, inner])),
    ]);
    Ok(object([
        ("name", text("bar")),
        ("style", style),
        ("parts", list(&[collapsed, frame])),
    ]))
}
fn dropdown(facts: Js) -> Outcome {
    let id = text("drop-down-list");
    let frame = call(facts, "size", &[id])?;
    let label = call(facts, "label", &[id])?.field("frame");
    let arrow = call(facts, "probe", &[id, text("arrow")])?;
    let middle = as_number(frame.field("width"))
        - as_number(arrow.field("x"))
        - as_number(arrow.field("width")) / 2.;
    call(
        facts,
        "paint",
        &[
            text("drop-down-list-focused"),
            text("halo"),
            text("$highlight"),
        ],
    )?;
    let position = |size| {
        object([
            ("right", numeric(middle - size / 2.)),
            (
                "top",
                numeric((as_number(frame.field("height")) - size) / 2.),
            ),
        ])
    };
    let style = object([
        ("alignItems", text("center")),
        ("minHeight", frame.field("height")),
        (
            "color",
            call(facts, "textColor", &[id, text("$textPrimary")])?,
        ),
        ("paddingEnd", numeric(2. * middle)),
    ]);
    let words = |name| {
        views::apply(
            "view-text",
            text(name),
            text("subhead"),
            object([("paddingX", label.field("x"))]),
        )
    };
    let size = 2. * as_number(views::apply("view-reach", NONE, NONE, NONE)?);
    let halo = views::apply("view-halo", numeric(size), position(size), NONE)?;
    let caret = spread(object([("position", text("absolute"))]), position(24.));
    put(caret, "square", numeric(24.));
    put(caret, "color", text("$control"));
    let part = object([
        ("name", text("arrow")),
        ("style", caret),
        ("glyph", text("caret")),
    ]);
    Ok(object([
        ("name", text("spinner")),
        ("style", style),
        (
            "parts",
            list(&[halo, words("text")?, words("content")?, part]),
        ),
    ]))
}
pub(super) fn apply(op: &str, facts: Js, id: Js) -> Outcome {
    let root = match op {
        "field-text" => field(facts, id)?,
        "field-search" => search(facts)?,
        "field-dropdown" => dropdown(facts)?,
        _ => unreachable!(),
    };
    views::apply("view-look", root, NONE, NONE)
}
