//! NSForm keeps the field's original text parts inside a square bezel.
use super::*;

const ENTRY: &str = "text-field.form";
const FORM: &str = "variant:form";

fn append(root: &mut F, variant: &str, style: F) {
    let mut when = root.at("when").items().to_vec();
    when.push(condition(&[variant], style));
    root.put("when", F::List(when));
}

pub(super) fn card(root: &mut F) {
    append(
        root,
        CARD,
        F::object([
            ("width", text("fill")),
            ("height", text("auto")),
            ("paddingStart", number(0.)),
            ("paddingEnd", number(0.)),
            ("borderRadius", number(0.)),
            ("background", text("#00000000")),
            ("boxShadow", text("none")),
            ("justifyContent", text("spaceBetween")),
        ]),
    );
    let mut parts = vec![title(
        "row-title",
        "placeholder",
        F::object([("whiteSpace", text("nowrap"))]),
        &[CARD],
    )];
    for mut part in root.at("parts").items().iter().cloned() {
        if part.at("name").text() == Some("placeholder") {
            let mut only = part.at("only").items().to_vec();
            only.push(text("!has:sections"));
            part.put("only", F::List(only));
        }
        parts.push(part);
    }
    root.put("parts", F::List(parts));
}

fn bezel(f: &impl Measurements) -> Read<Vec<F>> {
    // The top strokes overlap the ends of the side strokes.
    let lines = [
        ("sideInner", "top", 2, "bottom", 1, "left", 1, "width"),
        ("sideInner", "top", 2, "bottom", 1, "right", 1, "width"),
        ("side", "top", 1, "bottom", 0, "left", 0, "width"),
        ("side", "top", 1, "bottom", 0, "right", 0, "width"),
        ("topLast", "top", 2, "left", 2, "right", 2, "height"),
        ("bottomInner", "bottom", 1, "left", 2, "right", 2, "height"),
        ("topInner", "top", 1, "left", 1, "right", 1, "height"),
        ("bottom", "bottom", 0, "left", 1, "right", 1, "height"),
        ("top", "top", 0, "left", 0, "right", 0, "height"),
    ];
    let mut parts = Vec::new();
    for (i, (key, a, x, b, y, c, z, axis)) in lines.into_iter().enumerate() {
        let token = format!("form{}{}", key[..1].to_ascii_uppercase(), &key[1..]);
        let style = F::object([
            ("position", text("absolute")),
            (a, number(x.into())),
            (b, number(y.into())),
            (c, number(z.into())),
            (axis, number(1.)),
            ("background", F::Text(f.color(&token, ENTRY, key)?)),
        ]);
        let disabled =
            F::Text(f.color(&format!("{token}Disabled"), "text-field.form-disabled", key)?);
        parts.push(F::object([
            ("name", text(&format!("line-{}", i + 1))),
            ("source", text("measured")),
            ("style", style),
            (
                "when",
                list([condition(
                    &["disabled"],
                    F::object([("background", disabled)]),
                )]),
            ),
        ]));
    }
    Ok(parts)
}

pub(super) fn entry(f: &impl Measurements, root: &mut F) -> Read<()> {
    let height = value(frame(&f.case(ENTRY, &["geometry/frame"])?), "height")?;
    let ink = sample(f, ENTRY, "words")?;
    append(
        root,
        FORM,
        F::object([
            ("textWidthRounding", text("none")),
            ("height", number(height)),
            ("paddingStart", number(0.)),
            ("paddingEnd", number(0.)),
            ("background", text("#00000000")),
            ("borderRadius", number(0.)),
            ("boxShadow", text("none")),
        ]),
    );
    let mut parts = Vec::new();
    let mut inside = bezel(f)?;
    for original in root.at("parts").items() {
        let mut outside = original.clone();
        outside.put("only", words(&["!variant:form"]));
        parts.push(outside);
        let mut inner = original.clone();
        inner.put(
            "name",
            text(&format!(
                "box-{}",
                original
                    .at("name")
                    .text()
                    .ok_or("missing field part name")?
            )),
        );
        inside.push(inner);
    }
    parts.push(title(
        "title",
        "label",
        F::object([
            ("whiteSpace", text("nowrap")),
            ("paddingStart", number(2.)),
            ("paddingEnd", number(6.)),
        ]),
        &[FORM, "slot:label"],
    ));
    // NSFormCell reports a 43.04 point title followed by four points of space.
    let style = F::object([
        ("position", text("relative")),
        ("grow", number(1.)),
        ("height", text("fill")),
        ("alignItems", text("center")),
        ("paddingStart", number(metric(&ink, "x")? - 47.)),
        ("paddingBottom", number(1.)),
        ("background", text("$textBackground")),
        ("fontFamily", text("Helvetica, system-ui")),
        ("fontSize", number(12.)),
    ]);
    parts.push(F::object([
        ("name", text("box")),
        ("source", text("measured")),
        ("only", words(&[FORM])),
        ("style", style),
        ("parts", F::List(inside)),
    ]));
    root.put("parts", F::List(parts));
    Ok(())
}
