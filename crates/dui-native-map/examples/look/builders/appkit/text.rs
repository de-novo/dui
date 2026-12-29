use super::*;

fn selection(key: &str, color: &str) -> F {
    F::object([(key, text(color))])
}

pub(super) fn area(f: &impl Measurements) -> Read<F> {
    let metrics = |id| f.case(id, &["parts", "scenes/light/ink"]);
    let mine = metrics("text-area")?;
    let theirs = metrics("text-area.borderless")?;
    let line = |case: &F| -> Read<f64> {
        value(
            case.at("parts")
                .at("lines")
                .items()
                .first()
                .ok_or("Cannot read properties of undefined (reading 'height')")?,
            "height",
        )
    };
    let top = |case: &F| value(case.at("scenes").at("light").at("ink"), "y");
    let up = top(&theirs)? - top(&mine)? - (line(&theirs)? - line(&mine)?) / 2.;
    let words = F::object([
        ("whiteSpace", text("pre-wrap")),
        ("grow", number(1.)),
        ("shrink", number(1.)),
        ("minWidth", number(0.)),
    ]);
    let mut selectable = slot("text", words.clone());
    selectable.put("selection", selection("background", "$selectedText"));
    selectable.put(
        "when",
        list(SELECTION_STATES.map(|(test, key, color)| {
            F::object([
                ("if", words_for(test)),
                ("selection", selection(key, color)),
            ])
        })),
    );
    let parts = mine.at("parts");
    let font = parts.at("font");
    let style = F::object([
        ("alignItems", text("start")),
        ("width", text("fill")),
        ("paddingX", parts.at("padding").clone()),
        ("background", text("$textBackground")),
        ("color", text("$text")),
        ("fontFamily", font.at("family").clone()),
        ("fontSize", font.at("pointSize").clone()),
    ]);
    let when = list([condition(
        &["variant:borderless", "!styled:fontSize|fontFamily"],
        F::object([
            ("lineHeight", number(line(&theirs)?)),
            ("marginTop", number(up)),
        ]),
    )]);
    let open = list([F::object([
        ("if", words_for("focused")),
        ("what", text("The text cursor, which blinks")),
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
                ("parts", list([selectable, slot("content", words)])),
            ]),
        ),
    ]))
}
fn words_for(name: &str) -> F {
    words(&[name])
}

fn title(case: &F) -> Read<&F> {
    Ok(case
        .at("parts")
        .at("labels")
        .items()
        .first()
        .ok_or("Cannot read properties of undefined (reading 'frame')")?
        .at("frame"))
}
pub(super) fn status(f: &impl Measurements) -> Read<F> {
    let single = f.case(
        "status-item",
        &["geometry/frame", "parts/labels", "cell/font"],
    )?;
    let one = title(&single)?;
    let pair = f.case("status-item-both", &["parts/labels", "cell/imageRect"])?;
    let image = pair.at("cell").at("imageRect");
    let both = title(&pair)?;
    let id = "status-item-black-picture-disabled";
    let disabled = f.case(id, &["scenes/light/measured/picture"])?;
    let shade = channels(
        probe(&disabled, id, "picture")?
            .text()
            .ok_or("invalid status picture")?,
    )[0];
    let opacity = round(1. - f64::from(shade) / 255.);
    let picture = f.case("status-item-picture", &["cell/imageRect"])?;
    let gap = value(both, "x")? - value(image, "x")? - value(image, "width")?;
    let style = F::object([
        ("height", frame(&single).at("height").clone()),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("paddingX", one.at("x").clone()),
        ("color", text("$label")),
        (
            "fontSize",
            single.at("cell").at("font").at("pointSize").clone(),
        ),
    ]);
    let when = list([
        condition(
            &["!slot:label"],
            F::object([(
                "paddingX",
                picture.at("cell").at("imageRect").at("x").clone(),
            )]),
        ),
        condition(
            &["slot:icon", "slot:label"],
            F::object([("paddingX", image.at("x").clone()), ("gap", number(gap))]),
        ),
        condition(&["slot:content"], F::object([("paddingX", number(0.))])),
        condition(
            &["disabled"],
            F::object([("color", text("$tertiaryLabel"))]),
        ),
    ]);
    let icon = F::object([
        ("name", text("icon")),
        ("slot", text("icon")),
        ("only", words_for("!slot:content")),
        (
            "when",
            list([condition(
                &["disabled"],
                F::object([("opacity", number(opacity))]),
            )]),
        ),
    ]);
    let mut caption = label(
        "label",
        F::object([
            ("alignSelf", text("start")),
            ("marginTop", one.at("y").clone()),
        ]),
    );
    caption.put("only", words_for("!slot:content"));
    let parts = list([
        icon,
        caption,
        F::object([("name", text("view")), ("slot", text("content"))]),
    ]);
    let open = list([F::object([
        ("if", words_for("pressed")),
        (
            "what",
            text(
                "The menu bar draws what stands behind the button while its menu is open, and no public API draws the menu bar",
            ),
        ),
    ])]);
    Ok(F::object([
        ("source", text("statusItem")),
        ("open", open),
        (
            "root",
            F::object([
                ("name", text("item")),
                ("style", style),
                ("when", when),
                ("parts", parts),
            ]),
        ),
    ]))
}
