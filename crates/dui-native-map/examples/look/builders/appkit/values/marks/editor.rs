//! Rule rows inherit fixed state. Only the editable variant draws the two buttons.
use super::*;
const EDITOR: &str = "rule-editor";
const IN_ROW: &str = "variant:condition|condition-fixed";

pub(super) fn editor() -> F {
    let rows = F::object([
        ("name", text("rows")),
        (
            "style",
            F::object([
                ("direction", text("column")),
                ("alignItems", text("stretch")),
            ]),
        ),
        ("slot", text("content")),
    ]);
    let root = F::object([
        ("name", text("editor")),
        ("source", text("measured")),
        (
            "style",
            F::object([("width", text("fill")), ("direction", text("column"))]),
        ),
        ("parts", list([rows])),
    ]);
    F::object([
        ("source", text("rules")),
        ("hands", words(&["inactive", "number:fixed"])),
        ("root", root),
    ])
}
fn button(f: &impl Measurements, name: &str, draw: &str, width: f64) -> Read<F> {
    let bounds = sample(f, EDITOR, name)?;
    let mark = sample(f, EDITOR, &format!("{name}Mark"))?;
    let glyph = format!("rule-{name}");
    let x = value(&bounds, "x")?;
    let y = value(&bounds, "y")?;
    let w = value(&bounds, "width")?;
    let h = value(&bounds, "height")?;
    let radius = ((w * h - value(&bounds, "area")?).max(0.) / (4. - std::f64::consts::PI)).sqrt();
    let style = F::object([
        ("position", text("absolute")),
        ("right", number(round(width - x - w))),
        ("top", number(y)),
        ("width", number(w)),
        ("height", number(h)),
        ("borderRadius", number(round(radius))),
        ("background", ink(f, "ruleButton", EDITOR, "add")?),
    ]);
    let mut placement = placed(f, &glyph, &mark, shape(&mark, draw, "")?, [x, y])?;
    placement.put("color", ink(f, "ruleMark", EDITOR, "addMark")?);
    let part = F::object([
        ("name", text(&format!("{name}-mark"))),
        ("source", text("measured")),
        ("glyph", text(&glyph)),
        ("style", placement),
    ]);
    Ok(F::object([
        ("name", text(name)),
        ("source", text("measured")),
        ("only", words(&["!has:fixed"])),
        ("style", style),
        ("parts", list([part])),
    ]))
}
pub(super) fn row(f: &impl Measurements) -> Read<F> {
    let line = sample(f, EDITOR, "line")?;
    let width = value(frame(&f.case(EDITOR, &["geometry/frame"])?), "width")?;
    let padding = F::object([
        ("times", text("depth")),
        ("dp", number(30.)),
        ("plus", number(7.)),
    ]);
    let style = F::object([
        ("position", text("relative")),
        ("alignItems", text("center")),
        ("width", text("fill")),
        ("height", number(32.)),
        ("paddingStart", padding),
    ]);
    let line = F::object([
        ("name", text("line")),
        ("source", text("measured")),
        (
            "style",
            F::object([
                ("position", text("absolute")),
                ("left", number(0.)),
                ("right", number(0.)),
                ("top", line.at("y").clone()),
                ("height", line.at("height").clone()),
                ("background", ink(f, "ruleLine", EDITOR, "line")?),
            ]),
        ),
    ]);
    let controls = F::object([
        ("name", text("controls")),
        (
            "style",
            F::object([("alignItems", text("center")), ("gap", number(6.))]),
        ),
        ("slot", text("content")),
    ]);
    let parts = list([
        line,
        controls,
        button(f, "remove", "minus", width)?,
        button(f, "add", "plus", width)?,
    ]);
    let root = F::object([
        ("name", text("row")),
        ("source", text("measured")),
        ("style", style),
        ("parts", parts),
    ]);
    let open = list([F::object([
        ("if", words(&["!has:fixed"])),
        ("what", note("The minus and the plus")),
    ])]);
    Ok(F::object([
        ("source", text("rules")),
        ("defaults", F::object([("depth", number(0.))])),
        ("open", open),
        ("root", root),
    ]))
}

fn append(object: &mut F, key: &str, item: F) {
    let mut entries = object.at(key).items().to_vec();
    entries.push(item);
    object.put(key, F::List(entries));
}
pub(in crate::builders) fn condition_control(
    f: &impl Measurements,
    kind: &str,
    mut base: F,
) -> Read<F> {
    let mut root = base.at("root").clone();
    let style = match kind {
        "label" => F::object([
            ("position", text("relative")),
            ("top", number(-1.)),
            ("color", ink(f, "ruleText", EDITOR, "ink")?),
        ]),
        "field" => F::object([("height", number(18.))]),
        "menu" => {
            let color = ink(f, "ruleMenuText", EDITOR, "menuInk")?;
            let background = ink(f, "ruleButton", EDITOR, "add")?;
            let menu = sample(f, EDITOR, "menuArrows")?;
            let small = "drop-down-list-small";
            let arrow = sample(f, small, "arrow")?;
            let width = value(frame(&f.case(small, &["geometry/frame"])?), "width")?;
            // The first menu starts at 7 and spans 74 points.
            let margin =
                round(7. + 74. - value(&menu, "bottomX")? - (width - value(&arrow, "bottomX")?));
            let delta = condition(
                &["variant:condition"],
                F::object([("marginEnd", number(margin)), ("color", color.clone())]),
            );
            let mut parts = root.at("parts").items().to_vec();
            for part in &mut parts {
                if part.string("glyph").is_some() {
                    append(part, "only", text("!variant:condition-fixed"));
                    append(part, "when", delta.clone());
                }
            }
            root.put("parts", F::List(parts));
            F::object([("background", background), ("color", color)])
        }
        _ => return Err(format!("unknown rule editor control {kind}")),
    };
    append(&mut root, "when", condition(&[IN_ROW], style));
    base.put("root", root);
    Ok(base)
}
