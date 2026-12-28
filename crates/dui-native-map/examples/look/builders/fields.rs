//! UIKit measures words inside the text rect. A password reuses the field
//! geometry and positions a scaled font bullet at each observed disc centre.
use super::*;

fn measurements(one: &F) -> Read<F> {
    let rect = one.at("parts").at("textRect");
    let start = value(rect, "x")?;
    let end = value(frame(one), "width")? - start - value(rect, "width")?;
    Ok(F::object([
        ("height", frame(one).at("height").clone()),
        ("paddingStart", number(start)),
        ("paddingEnd", number(end)),
    ]))
}

fn growing(f: &impl Measurements, id: &str, padding: f64) -> Read<F> {
    let one = f.case(id, &["geometry/frame", "parts/lines"])?;
    let lines = one.at("parts").at("lines").items();
    let line = nearest(value(
        lines.first().ok_or("missing line")?.at("frame"),
        "height",
    )?);
    let inset = round((value(frame(&one), "height")? - line * lines.len() as f64) / 2.);
    Ok(F::object([
        ("height", text("auto")),
        ("alignItems", text("start")),
        ("paddingTop", number(inset)),
        ("paddingBottom", number(inset)),
        ("lineHeight", number(line)),
        ("paddingStart", number(padding)),
        ("paddingEnd", number(padding)),
    ]))
}

fn measured(f: &impl Measurements, id: &str, key: &str, index: usize, at: usize) -> Read<f64> {
    probe(&f.case(id, &["scenes/light/measured"])?, id, key)?
        .items()
        .get(index)
        .and_then(|v| v.items().get(at))
        .and_then(F::number)
        .ok_or_else(|| format!("{id} has no {key}[{index}][{at}]"))
}

fn lined(one: &F, shadow: String) -> Read<F> {
    let mut style = measurements(one)?;
    style.put("borderRadius", number(0.));
    style.put("background", text("#00000000"));
    style.put("boxShadow", text(&shadow));
    Ok(style)
}

fn states(f: &impl Measurements, secret: bool) -> Read<F> {
    let disabled = f.color("fieldFillDisabled", "text-field-disabled", "fill")?;
    let mut bare = measurements(&f.case(
        "text-field.borderless",
        &["geometry/frame", "parts/textRect"],
    )?)?;
    bare.put("borderRadius", number(0.));
    bare.put("boxShadow", text("none"));
    bare.put("background", text("#00000000"));
    let line = f.border("fieldLine", "text-field.line")?;
    let off = f.border("fieldLineOff", "text-field.line-disabled")?;
    let id = "text-field.bezel";
    let bezel = f.border("fieldBezel", id)?;
    let ring = |color: &str| format!("inset 0px 0px 0px 1px {color}");
    let one = f.case(id, &["geometry/frame", "parts/textRect"])?;
    let rect = one.at("parts").at("textRect");
    let top =
        round(2. * value(rect, "y")? + value(rect, "height")? - value(frame(&one), "height")?);
    let mut raised = lined(
        &one,
        format!("{}, inset 1px 1px 0px 1px $label/0.33", ring(&bezel)),
    )?;
    raised.put("paddingTop", number(top));
    let thickness = measured(f, "text-field.background-rounded", "top", 0, 1)?;
    let beside = round(
        measured(f, "text-field.rounded-line", "segments", 1, 0)?
            - measured(f, "text-field.borderless.line", "segments", 0, 0)?,
    );
    let mut entries = vec![
        condition(&["disabled"], F::object([("background", text(&disabled))])),
        condition(&["variant:borderless"], bare),
        condition(
            &["variant:line"],
            lined(
                &f.case("text-field.line", &["geometry/frame", "parts/textRect"])?,
                ring(&line),
            )?,
        ),
        condition(
            &["variant:line", "disabled"],
            F::object([("boxShadow", text(&ring(&off)))]),
        ),
        condition(&["variant:bezel"], raised),
        condition(
            &["slot:background", "!variant:borderless|line|bezel"],
            F::object([
                ("borderRadius", number(0.)),
                (
                    "boxShadow",
                    text(&format!("inset 0px 0px 0px {thickness}px $fieldBorder")),
                ),
            ]),
        ),
        condition(
            &["has:grows"],
            growing(f, "text-field.rounded-lines", beside)?,
        ),
        condition(
            &["has:grows", "variant:borderless"],
            growing(f, "text-field.borderless.lines", 0.)?,
        ),
        condition(
            &["slot:leading-icon"],
            F::object([("paddingStart", number(0.))]),
        ),
        condition(
            &["slot:trailing-icon"],
            F::object([("paddingEnd", number(0.))]),
        ),
    ];
    if secret {
        entries.push(condition(
            &["variant:borderless"],
            F::object([(
                "height",
                frame(&f.case("password-field.borderless", &["geometry/frame"])?)
                    .at("height")
                    .clone(),
            )]),
        ))
    }
    Ok(F::List(entries))
}

fn mask(f: &impl Measurements) -> Read<F> {
    let id = "password-field";
    let one = f.case(
        id,
        &[
            "geometry/frame",
            "parts/textRect",
            "parts/bullet",
            "scenes/light/measured/bullets",
            "texts/string",
        ],
    )?;
    let row = probe(&one, id, "bullets")?;
    let get = |k| value(row, k).map(round);
    let count = one
        .at("texts")
        .string("string")
        .ok_or("missing password text")?
        .encode_utf16()
        .count() as f64;
    let diameter = get("height")?;
    let step = (get("width")? - diameter) / (count - 1.);
    let parts = one.at("parts");
    let glyph = parts.at("bullet");
    let bounds = glyph.at("box");
    let scale = 2. * (get("area")? / count / std::f64::consts::PI).sqrt() / value(bounds, "width")?;
    let middle = value(bounds, "x")? + value(bounds, "width")? / 2.;
    let over = value(bounds, "y")? + value(bounds, "height")? / 2.;
    let height = value(frame(&one), "height")?;
    let start = get("x")? + diameter / 2. - value(parts.at("textRect"), "x")? - middle * scale;
    let top = get("y")? + diameter / 2.
        - height / 2.
        - ((value(glyph, "ascent")? - value(glyph, "descent")?) / 2. - over) * scale;
    Ok(F::object([
        ("position", text("relative")),
        ("fontSize", number(round(value(glyph, "fontSize")? * scale))),
        (
            "letterSpacing",
            number(round(step - value(glyph, "advance")? * scale)),
        ),
        ("marginStart", number(round(start))),
        ("top", number(round(top))),
        ("lineHeight", number(height)),
        ("textMask", text("disc")),
    ]))
}

fn picture(name: &str, conditions: &[&str]) -> F {
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("right", number(0.)),
        ("top", number(0.)),
        ("bottom", number(0.)),
        ("alignItems", text("stretch")),
    ]);
    F::object([
        ("name", text(name)),
        ("only", words(conditions)),
        ("slot", text(name)),
        ("style", style),
    ])
}

fn parts(f: &impl Measurements, icons: &F, color: &str, secret: bool) -> Read<F> {
    let parts = icons.at("parts");
    let start = parts.at("pictures").items().first().ok_or("missing icon")?;
    let margin =
        round(value(parts.at("textRect"), "x")? - value(start, "x")? - value(start, "width")?);
    area::selection(f)?;
    let mut input = label("text", if secret { mask(f)? } else { F::object([]) });
    input.put(
        "when",
        list([area::focus(), condition(&["has:grows"], area::wrap_style())]),
    );
    let placeholder = label(
        "placeholder",
        F::object([("color", text("$placeholderText"))]),
    );
    let style = F::object([
        ("position", text("relative")),
        ("alignItems", text("center")),
        ("grow", number(1.)),
        ("shrink", number(1.)),
        ("minWidth", number(0.)),
    ]);
    Ok(list([
        picture(
            "background",
            &[
                "variant:borderless",
                "slot:background",
                "!disabled or !slot:background-disabled",
            ],
        ),
        picture(
            "background-disabled",
            &[
                "variant:borderless",
                "slot:background",
                "slot:background-disabled",
                "disabled",
            ],
        ),
        slot(
            "leading-icon",
            F::object([("marginEnd", number(margin)), ("color", text(color))]),
        ),
        F::object([
            ("name", text("words")),
            ("style", style),
            (
                "parts",
                list([input, placeholder, label("content", F::object([]))]),
            ),
        ]),
        slot("trailing-icon", F::object([("color", text(color))])),
    ]))
}

pub(super) fn field(f: &impl Measurements, secret: bool) -> Read<F> {
    let id = "text-field";
    let one = f.case(
        id,
        &[
            "geometry/frame",
            "parts/textRect",
            "parts/font",
            "scenes/light/measured/border",
        ],
    )?;
    let border = probe(&one, id, "border")?;
    let width = round(value(border, "height")?);
    let inset = round(value(border, "x")?);
    let icons = f.case("text-field.icons", &["parts/pictures", "parts/textRect"])?;
    let color = f.tint("fieldIcon", "text-field.icons", "icon")?;
    let rect = measurements(&one)?;
    let line = f.border("fieldBorder", id)?;
    let style = F::object([
        ("position", text("relative")),
        ("alignItems", text("center")),
        ("width", text("fill")),
        ("height", rect.at("height").clone()),
        (
            "fontSize",
            one.at("parts").at("font").at("pointSize").clone(),
        ),
        ("paddingStart", rect.at("paddingStart").clone()),
        ("paddingEnd", rect.at("paddingEnd").clone()),
        (
            "borderRadius",
            number(round(inset + width / 2. + (inset * width).sqrt())),
        ),
        (
            "boxShadow",
            text(&format!("inset 0px 0px 0px {width}px {line}")),
        ),
        ("background", text(&f.color("fieldFill", id, "fill")?)),
        ("color", text("$label")),
    ]);
    let when = states(f, secret)?;
    let parts = parts(f, &icons, &color, secret)?;
    let mut open = vec![
        F::object([
            ("if", words(&["focused"])),
            (
                "what",
                text("The focus ring, the text cursor and the handles at the ends of a selection"),
            ),
        ]),
        F::object([
            ("if", words(&["variant:borderless", "slot:leading-icon"])),
            (
                "what",
                text(
                    "The space between a picture and the words without a border, which the UIKit host has not measured",
                ),
            ),
        ]),
    ];
    if secret {
        open.push(F::object([("if",words(&["styled:fontSize"])),("what",text("How large the discs are in a font size that the application sets, which the UIKit host has not measured"))]))
    }
    let root = F::object([
        ("name", text("field")),
        ("source", text("measured")),
        ("style", style),
        ("when", when),
        ("parts", parts),
    ]);
    Ok(F::object([
        ("source", text(if secret { "secretField" } else { "field" })),
        ("open", F::List(open)),
        ("root", root),
    ]))
}
