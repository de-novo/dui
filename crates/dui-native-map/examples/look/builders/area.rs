use super::*;
pub(super) fn area(f: &impl Measurements) -> Read<F> {
    let view = f.case("text-area", &["parts/font", "parts/padding", "parts/inset"])?;
    let editor = f.case("text-area.borderless", &["parts/font", "parts/lines"])?;
    let body = f.case("text-area.body", &["parts/lines"])?;
    let view = view.at("parts");
    let editor = editor.at("parts");
    let first = |parts: &F| {
        parts
            .at("lines")
            .items()
            .first()
            .cloned()
            .ok_or("missing text-area line")
    };
    let wide = first(body.at("parts"))?;
    let plain = first(editor)?;
    let size = value(editor.at("font"), "pointSize")?;
    let length = wide
        .string("text")
        .ok_or("missing text-area string")?
        .encode_utf16()
        .count();
    let wider = (value(wide.at("frame"), "width")? - value(plain.at("frame"), "width")?)
        / length as f64
        / size;
    let font = view.at("font");
    let inset = view.at("inset");
    let style = F::object([
        ("alignItems", text("start")),
        ("width", text("fill")),
        ("paddingX", view.at("padding").clone()),
        ("paddingTop", inset.at("top").clone()),
        ("paddingBottom", inset.at("bottom").clone()),
        ("background", text("$systemBackground")),
        ("color", text("$label")),
        ("fontFamily", font.at("family").clone()),
        ("fontSize", font.at("pointSize").clone()),
        ("lineHeight", text("normal")),
        ("letterSpacing", number(0.)),
        (
            "leadingDistribution",
            F::object([("kind", text("number")), ("value", number(0.))]),
        ),
    ]);
    let when = list([
        condition(
            &["!variant:borderless", "styled:fontSize|fontFamily"],
            F::object([("letterSpacing", text(&format!("{wider:.4}em")))]),
        ),
        condition(
            &["variant:borderless", "!styled:fontFamily"],
            F::object([("fontFamily", text("system-ui"))]),
        ),
        condition(
            &["variant:borderless", "!styled:fontSize"],
            F::object([
                ("fontSize", number(size)),
                (
                    "lineHeight",
                    number(round(value(plain.at("frame"), "height")?)),
                ),
                ("letterSpacing", number(0.)),
            ]),
        ),
    ]);
    selection(f)?;
    let words_style = wrap_style();
    let mut content = slot("text", words_style.clone());
    content.put("when", list([focus()]));
    let parts = list([content, slot("content", words_style)]);
    let open = list([F::object([
        ("if", words(&["focused"])),
        (
            "what",
            text("The text cursor, which blinks, and the handles at the ends of a selection"),
        ),
    ])]);
    Ok(F::object([
        ("source", text("textView")),
        ("open", open),
        (
            "root",
            F::object([
                ("name", text("area")),
                ("source", text("measured")),
                ("style", style),
                ("when", when),
                ("parts", parts),
            ]),
        ),
    ]))
}

pub(super) fn selection(f: &impl Measurements) -> Read<()> {
    f.add(
        "selectionTint",
        F::object([
            ("light", text("#0054a6")),
            ("dark", text("#0054a6")),
            ("source", text("selection")),
            ("author", text("accentColor")),
        ]),
    )?;
    f.add(
        "selectedText",
        F::object([
            ("light", text("$selectionTint/0.2")),
            ("dark", text("$selectionTint/0.35")),
            ("source", text("selection")),
        ]),
    )?;
    Ok(())
}
pub(super) fn wrap_style() -> F {
    F::object([
        ("whiteSpace", text("pre-wrap")),
        ("grow", number(1.)),
        ("shrink", number(1.)),
        ("minWidth", number(0.)),
    ])
}
pub(super) fn focus() -> F {
    F::object([
        ("if", words(&["focused"])),
        (
            "selection",
            F::object([("background", text("$selectedText"))]),
        ),
    ])
}
