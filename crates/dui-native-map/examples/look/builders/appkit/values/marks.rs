//! AppKit positions marks in whole-point rectangles. Keep fractional ink
//! offsets in the view box, including the subpixel reach of path arrows.
use super::*;
use dui_native_map::foundation::number::js_text;
mod editor;
mod paths;
mod stepper;
pub(in crate::builders) use editor::condition_control;

pub(in crate::builders) fn build(f: &impl Measurements, kind: &str) -> Read<F> {
    match kind {
        "expander" => expander(f),
        "stepper" => stepper::build(f),
        "path-control" => paths::control(f),
        "path-item" => paths::item(f),
        "rule-editor" => Ok(editor::editor()),
        "rule-editor-row" => editor::row(f),
        _ => Err(format!("unknown AppKit control {kind}")),
    }
}
pub(in crate::builders::appkit) fn note(what: &str) -> F {
    text(&format!(
        "{what} is our own drawing from plain geometry at the measured box and stroke; the symbol AppKit draws has its own curves"
    ))
}
pub(in crate::builders::appkit) fn sample(f: &impl Measurements, id: &str, key: &str) -> Read<F> {
    let case = f.case(id, &[&format!("scenes/light/measured/{key}")])?;
    let mut mark = probe(&case, id, key)?.clone();
    // The host rounds direct numeric fields, leaving nested bounds untouched.
    if let F::Record(fields) = &mut mark {
        for (_, v) in fields {
            if let Some(n) = v.number() {
                *v = number(round(n));
            }
        }
    }
    Ok(mark)
}
pub(in crate::builders::appkit) fn ink(
    f: &impl Measurements,
    token: &str,
    id: &str,
    name: &str,
) -> Read<F> {
    f.color_field(token, id, name, "color").map(F::Text)
}
pub(in crate::builders::appkit) fn shape(m: &F, draw: &str, direction: &str) -> Read<F> {
    shape_with_argument(m, draw, direction, 0.)
}
pub(super) fn shape_with_argument(m: &F, draw: &str, direction: &str, argument: f64) -> Read<F> {
    let x = value(m, "x")?;
    let y = value(m, "y")?;
    let n = |key| m.at(key).number().unwrap_or(f64::NAN);
    let glyph = crate::marks::Mark {
        width: value(m, "width")?,
        height: value(m, "height")?,
        area: value(m, "area")?,
        left: n("leftY") - y,
        right: n("rightY") - y,
        top: n("topX") - x,
        bottom: n("bottomX") - x,
    }
    .draw(draw, direction, argument, [[0.; 2]; 2])?;
    let mut shape = F::object([
        ("viewBox", text(&glyph.view)),
        ("d", text(&glyph.path)),
        ("source", text("drawn")),
    ]);
    if let Some(stroke) = glyph.stroke {
        shape.put("stroke", number(stroke));
    }
    Ok(shape)
}
pub(in crate::builders::appkit) fn placed(
    f: &impl Measurements,
    key: &str,
    m: &F,
    mut shape: F,
    origin: [f64; 2],
) -> Read<F> {
    let [x, w, left, _] = crate::marks::whole(value(m, "x")? - origin[0], value(m, "width")?);
    let [y, h, top, _] = crate::marks::whole(value(m, "y")? - origin[1], value(m, "height")?);
    let view = [-left, -top, w, h].map(|v| js_text(round(v))).join(" ");
    shape.put("viewBox", text(&view));
    f.unique_glyph(key, shape)?;
    Ok(F::object([
        ("position", text("absolute")),
        ("left", number(x)),
        ("top", number(y)),
        ("width", number(w)),
        ("height", number(h)),
    ]))
}
fn expander(f: &impl Measurements) -> Read<F> {
    let alone = "expander-regular";
    let group = "expander.group";
    let single = f.case(alone, &["geometry/frame"])?;
    let grouped = f.case(group, &["geometry/frame"])?;
    let mut parts = Vec::new();
    for (id, only, name) in [
        (alone, "!variant:group", "disclosure"),
        (group, "variant:group", "groupDisclosure"),
    ] {
        let color = ink(f, name, id, "mark")?;
        let dim = ink(
            f,
            &format!("{name}Disabled"),
            &format!("{id}-disabled"),
            "mark",
        )?;
        for (state, direction, test) in [
            ("", "right", "!expanded"),
            ("-expanded", "down", "expanded"),
        ] {
            let mark = sample(f, &format!("{id}{state}"), "mark")?;
            let key = format!("{name}-{direction}");
            let mut style = placed(f, &key, &mark, shape(&mark, "chevron", direction)?, [0.; 2])?;
            style.put("color", color.clone());
            parts.push(F::object([
                ("name", text(&format!("mark-{direction}"))),
                ("source", text("measured")),
                ("only", words(&[only, test])),
                ("glyph", text(&key)),
                ("style", style),
                (
                    "when",
                    list([condition(
                        &["disabled"],
                        F::object([("color", dim.clone())]),
                    )]),
                ),
            ]));
        }
    }
    let title = sample(f, group, "title")?;
    let header = F::object([
        ("alignItems", text("center")),
        ("height", number(value(frame(&grouped), "height")?)),
        ("paddingStart", number(round(value(&title, "x")? - 1.))),
    ]);
    let disabled = ink(f, "groupTitleDisabled", "expander.group-disabled", "title")?;
    parts.push(F::object([
        ("name", text("header")),
        ("source", text("measured")),
        ("only", words(&["variant:group"])),
        ("style", header),
        (
            "when",
            list([condition(&["disabled"], F::object([("color", disabled)]))]),
        ),
        ("parts", list([label("title", F::object([]))])),
    ]));
    parts.push(F::object([
        ("name", text("content")),
        ("only", words(&["variant:group", "expanded"])),
        (
            "style",
            F::object([
                ("direction", text("column")),
                ("alignItems", text("center")),
            ]),
        ),
        ("slot", text("content")),
    ]));
    let style = F::object([
        ("position", text("relative")),
        ("direction", text("column")),
        ("width", text("fill")),
        ("color", text("$label")),
        ("fontSize", number(13.)),
    ]);
    let size = F::object([
        ("width", number(value(frame(&single), "width")?)),
        ("height", number(value(frame(&single), "height")?)),
    ]);
    let root = F::object([
        ("name", text("expander")),
        ("source", text("measured")),
        ("style", style),
        ("when", list([condition(&["!variant:group"], size)])),
        ("parts", F::List(parts)),
    ]);
    Ok(F::object([
        ("source", text("disclosure")),
        ("open", list([F::object([("what", note("The triangle"))])])),
        ("root", root),
    ]))
}
