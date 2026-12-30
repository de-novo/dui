//! Appearance-specific colors and measured label, shadow and scene properties.
use super::*;
fn word(v: Js) -> Js {
    if is_string(v.field("api")) {
        last_name(v.field("api"))
    } else {
        last_name(v)
    }
}
fn lookup(table: Js, key: Js) -> Js {
    if truth(table) && own(table, key) {
        get(table, key)
    } else {
        NONE
    }
}
fn scheme(c: Context, table: Js) -> Outcome {
    let scheme = c.around("scheme", "the appearance around the view")?;
    Ok(lookup(table, scheme))
}
fn dp(v: Js) -> Js {
    object([("value", v), ("unit", text("dp"))])
}
fn color(v: Js) -> bool {
    is_array(v)
        && length(v) == 4
        && (0..4).all(|i| !has(v, numeric(f64::from(i))) || finite(at(v, i)))
}
pub(super) fn gray(v: Js) -> Js {
    let light = [0.2126, 0.7152, 0.0722]
        .into_iter()
        .enumerate()
        .fold(0., |sum, (i, w)| {
            sum + as_number(at(v, i as u32)) / 255. * w
        });
    let channel = if light <= 0.0031308 {
        light * 12.92
    } else {
        1.055 * light.powf(1. / 2.4) - 0.055
    };
    let x = channel * 255.;
    let gray = numeric(if x.fract() == -0.5 {
        x.ceil()
    } else {
        x.round()
    });
    list(&[gray, gray, gray, at(v, 3)])
}
fn transformed(c: Context) -> Outcome {
    let value = c.last().field("value");
    if null(value) {
        return Ok(fresh());
    }
    let changed = |v| after(c.like(c.rule("gives"), v)?);
    if color(value) {
        return changed(value);
    }
    let name = if is_string(value) {
        string_value(last_name(value))
    } else {
        String::new()
    };
    match name.as_str() {
        "preferredTint" => Ok(fresh()),
        "monochromeTint" => changed(scheme(c, c.rule("colors"))?),
        "grayscale" => {
            let v = beside(c, "color")?;
            if !color(v) {
                return issue("The color before its transformer is no color of its own");
            }
            single(c.field("take"), c.rule("color"))?;
            changed(gray(v))
        }
        _ => issue(&format!(
            "What the color transformer {name} of the application returns"
        )),
    }
}
fn scene(c: Context, v: Js) -> Outcome {
    let edges = if node(v) {
        let kind = word(or(v.field("_"), text("automatic")));
        if !equal(kind, text("automatic")) {
            return issue(&format!(
                "The {} padding of a scene is not measured",
                string_value(kind)
            ));
        }
        v.field("edges")
    } else {
        v
    };
    emit(
        c,
        object([
            ("edges", wrap(or(word(edges), text("all")))),
            ("length", dp(c.rule("length"))),
        ]),
    )
}
fn border(c: Context, v: Js) -> Outcome {
    let palette = lookup(c.rule("types"), word(v));
    if palette == NONE {
        return issue(&format!("The border {} is not known", string_value(v)));
    }
    if null(palette) {
        return Ok(fresh());
    }
    let paint = scheme(c, palette)?;
    let gives = c.rule("gives");
    let props = gives.field("box");
    let rows = array();
    for key in props.fields() {
        append(rows, c.like(key, get(props, key))?)
    }
    append(
        rows,
        triple(
            c.field("like"),
            gives.field("width"),
            c.rule("width"),
            object([("unit", text("dp"))]),
        )?,
    );
    append(rows, c.like(gives.field("color"), paint)?);
    Ok(object([("gives", rows)]))
}
fn shadow(c: Context, value: Js) -> Outcome {
    if null(value) {
        return Ok(fresh());
    }
    let input = or(member(value, "arguments")?, value);
    let offset = defaulted(input.field("shadowOffset"), fresh());
    let zero = numeric(0.);
    let width = defaulted(member(offset, "width")?, zero);
    let height = defaulted(offset.field("height"), zero);
    emit(
        c,
        object([
            (
                "color",
                wrap(defaulted(input.field("shadowColor"), c.rule("usual"))),
            ),
            (
                "radius",
                dp(defaulted(input.field("shadowBlurRadius"), zero)),
            ),
            ("x", dp(width)),
            ("y", dp(numeric(-as_number(height)))),
        ]),
    )
}
/// Whether a text begins in a script that runs from right to left. Its first
/// letter decides, and so does a mark of such a script before that letter.
fn right_to_left(written: &str) -> bool {
    use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
    use unicode_script::{Script, UnicodeScript};
    const SCRIPTS: [Script; 6] = [
        Script::Hebrew,
        Script::Arabic,
        Script::Syriac,
        Script::Thaana,
        Script::Nko,
        Script::Adlam,
    ];
    let letter = |c: &char| c.general_category_group() == GeneralCategoryGroup::Letter;
    let before = written.chars().take_while(|c| !letter(c));
    before
        .chain(written.chars().find(letter))
        .any(|c| SCRIPTS.contains(&c.script()))
}
fn side(c: Context, natural: bool) -> Outcome {
    let value = if natural { c.first() } else { c.last() }.field("value");
    if !equal(value, boolean(natural)) {
        return Ok(fresh());
    }
    let align = word(beside(c, "alignment")?);
    if align != NONE && !equal(align, text("natural")) {
        return Ok(fresh());
    }
    let right = if natural {
        let dir = word(beside(c, "direction")?);
        if equal(dir, text("leftToRight")) || equal(dir, text("rightToLeft")) {
            return emit(c, text("natural"));
        }
        let written = js_string(c.around("text", "the text of the field")?);
        right_to_left(&string_value(written))
    } else {
        equal(
            c.around("direction", "the direction of the language of the user")?,
            text("rightToLeft"),
        )
    };
    emit(c, text(if right { "right" } else { "left" }))
}
fn rendering(c: Context) -> Outcome {
    let input = c.last().field("value");
    let first = defaulted(input.field("_"), input.field("renderingAttribute"));
    let name = or(first.field("value"), first);
    let value = input.field("value");
    if !includes(c.rule("names"), name) || value == NONE {
        return issue(&format!(
            "{} is no attribute that only paints the text",
            string_value(name)
        ));
    }
    before(c.like(field_name(c.rule("gives"), ".", name), value.unwrapped())?)
}
pub(super) fn apply(k: &str, c: Context) -> Outcome {
    let v = c.first().field("value");
    match k {
        "scenePadding" => scene(c, v),
        "unclipped" => {
            if truth(or(if node(v) { v.field("_") } else { v }, boolean(true))) {
                emit(c, boolean(false))
            } else {
                Ok(object([("gives", array())]))
            }
        }
        "borderType" => border(c, v),
        "disabledText" => {
            if equal(v, boolean(false)) {
                after(c.like(c.rule("gives"), scheme(c, c.rule("colors"))?)?)
            } else {
                Ok(fresh())
            }
        }
        "highlightedText" => {
            let color = beside(c, "color")?;
            if equal(v, boolean(true)) && truth(color) {
                after(c.like(c.rule("gives"), color)?)
            } else {
                Ok(fresh())
            }
        }
        "barButtonFont" => {
            let weight = lookup(c.rule("weights"), word(v));
            if !truth(weight) {
                return issue(&format!(
                    "The style {} of a bar button is not known",
                    string_value(v)
                ));
            }
            emit(
                c,
                object([(
                    "font",
                    wrap(object([
                        ("pointSize", dp(c.rule("size"))),
                        ("weight", wrap(weight)),
                    ])),
                )]),
            )
        }
        "viewShadow" => shadow(c, v),
        "strokeOutset" => {
            let width = or(beside(c, "width")?, numeric(0.));
            after(triple(
                c.field("like"),
                c.first().field("path"),
                numeric(as_number(v) - as_number(width)),
                object([("unit", text("dp"))]),
            )?)
        }
        "naturalSide" | "languageSide" => side(c, k == "naturalSide"),
        "renderingAttribute" => rendering(c),
        "transformedColor" => transformed(c),
        _ => Ok(NONE),
    }
}
