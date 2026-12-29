use super::*;
fn at(m: &F, origin: [f64; 2]) -> Read<F> {
    Ok(F::object([
        ("position", text("absolute")),
        ("left", number(round(value(m, "x")? - origin[0]))),
        ("top", number(round(value(m, "y")? - origin[1]))),
        ("width", m.at("width").clone()),
        ("height", m.at("height").clone()),
    ]))
}
fn mark(f: &impl Measurements, key: &str, direction: &str, origin: [f64; 2], color: F) -> Read<F> {
    let id = if key == "cross" { TEXT } else { BAR };
    let m = sample(f, id, key)?;
    let glyph = format!("find-{key}");
    let kind = if direction.is_empty() { key } else { "chevron" };
    f.unique_glyph(&glyph, shape(&m, kind, direction)?)?;
    let mut style = at(&m, origin)?;
    style.put("color", color);
    Ok(F::object([
        ("name", text(key)),
        ("source", text("measured")),
        ("glyph", text(&glyph)),
        ("style", style),
    ]))
}
fn field(f: &impl Measurements, m: &F) -> Read<F> {
    Ok(F::object([
        ("position", text("relative")),
        ("grow", number(1.)),
        ("minWidth", number(0.)),
        ("height", m.at("height").clone()),
        ("alignItems", text("center")),
        ("marginStart", number(-1.)),
        ("marginEnd", number(-1.)),
        ("border", number(1.)),
        ("fontSize", number(11.)),
        (
            "borderColor",
            F::Text(f.color("findFieldBorder", BAR, "fieldBorder")?),
        ),
        (
            "background",
            F::Text(f.color("findField", BAR, "fieldFill")?),
        ),
        ("color", text("$controlText")),
        ("paddingBottom", number(1.)),
    ]))
}
fn placeholder(title: &str) -> F {
    F::object([
        ("name", text("placeholder")),
        ("style", F::object([("color", text("$placeholderText"))])),
        ("text", text(title)),
    ])
}
fn clear(f: &impl Measurements, origin: [f64; 2], width: f64) -> Read<F> {
    let found = sample(f, TEXT, "clear")?;
    let mut style = at(&found, origin)?;
    let w = value(&found, "width")?;
    let x = value(&found, "x")?;
    style.put("left", text("auto"));
    style.put("right", number(round(origin[0] + width - 2. - x - w)));
    style.put("borderRadius", number(w / 2.));
    style.put("background", ink(f, "findMark", BAR, "magnifier")?);
    let cross = mark(f, "cross", "", [x, value(&found, "y")?], text("$findField"))?;
    Ok(F::object([
        ("name", text("clear")),
        ("source", text("measured")),
        ("only", words(&["slot:text"])),
        ("style", style),
        ("parts", list([cross])),
    ]))
}
pub(super) fn find(f: &impl Measurements) -> Read<F> {
    let m = sample(f, BAR, "field")?;
    let origin = [value(&m, "x")? + 1., value(&m, "y")? + 1.];
    let color = ink(f, "findMark", BAR, "magnifier")?;
    let start = value(&sample(f, BAR, "placeholder")?, "x")? - 1. - origin[0];
    let mut style = field(f, &m)?;
    style.put("paddingStart", number(start));
    style.put("borderRadius", number(value(&m, "height")? / 2.));
    let mut hint = placeholder("Find");
    hint.put("only", words(&["!slot:text"]));
    let parts = list([
        mark(f, "magnifier", "", origin, color.clone())?,
        mark(f, "menuArrow", "down", origin, color)?,
        label("text", F::object([])),
        hint,
        clear(f, origin, value(&m, "width")?)?,
    ]);
    Ok(F::object([
        ("name", text("field")),
        ("source", text("measured")),
        ("style", style),
        ("parts", parts),
    ]))
}
pub(super) fn replace(f: &impl Measurements) -> Read<F> {
    let m = sample(f, REPLACE, "replaceField")?;
    let mut style = field(f, &m)?;
    let edge = sample(f, REPLACE, "replaceEdge")?
        .number()
        .ok_or("missing replacement edge")?;
    let inset = round(edge) - value(&m, "x")?;
    let mut radius = inset;
    for _ in 0..50 {
        radius = inset + (radius - 0.25).max(0.).sqrt();
    }
    style.put("paddingStart", number(6.));
    style.put("borderRadius", number(round(radius)));
    Ok(F::object([
        ("name", text("with")),
        ("source", text("measured")),
        ("style", style),
        ("parts", list([placeholder("Replace")])),
    ]))
}
pub(super) fn steps(f: &impl Measurements, track: &F) -> Read<F> {
    let line = sample(f, BAR, "between")?;
    let color = ink(f, "findStep", BAR, "previous")?;
    let style = F::object([
        ("position", text("relative")),
        ("shrink", number(0.)),
        ("width", track.at("width").clone()),
        ("height", track.at("height").clone()),
        ("borderRadius", glass::corner(f, BAR, "track", 4., "light")?),
        ("background", text("$segmentTrack")),
    ]);
    let origin = [value(track, "x")?, value(track, "y")?];
    let height = value(&line, "height")?;
    let stroke = F::object([
        ("position", text("absolute")),
        ("left", number(value(&line, "x")? - origin[0])),
        ("top", text("50%")),
        ("marginTop", number(round(-height / 2.))),
        ("width", line.at("width").clone()),
        ("height", number(round(height))),
        ("background", text("$segmentLine")),
    ]);
    let line = F::object([
        ("name", text("line")),
        ("source", text("measured")),
        ("style", stroke),
    ]);
    let parts = list([
        mark(f, "previous", "left", origin, color.clone())?,
        line,
        mark(f, "next", "right", origin, color)?,
    ]);
    Ok(F::object([
        ("name", text("steps")),
        ("source", text("measured")),
        ("style", style),
        ("parts", parts),
    ]))
}
