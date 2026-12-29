//! Menu rows share the highlighted row inset and label pitch. The popover
//! and palette use the same whole-point glyph placement as other AppKit marks.
use super::*;
use values::{
    marks::{ink, note, placed, sample, shape},
    overlay,
};
mod item;
mod palette;
mod shortcuts;
const MENU: &str = "menu";
const HIGHLIGHT: &str = "menu-highlighted";
const CHOSEN: [&str; 2] = ["hovered", "!disabled"];

pub(super) fn build(f: &impl Measurements, kind: &str) -> Read<F> {
    match kind {
        "menu" => menu(f),
        "menu-separator" => separator(f),
        "menu-item" => item::build(f),
        "menu-palette" => palette::row(f),
        "menu-swatch" => palette::swatch(f),
        "popover" => popover(f),
        _ => Err(format!("unknown menu control {kind}")),
    }
}
fn geometry(f: &impl Measurements, id: &str) -> Read<F> {
    Ok(frame(&f.case(id, &["geometry/frame"])?).clone())
}
fn width(f: &impl Measurements, id: &str) -> Read<f64> {
    value(&geometry(f, id)?, "width")
}
fn part(f: &impl Measurements, id: &str, key: &str, index: usize) -> Read<F> {
    let case = f.case(id, &[&format!("parts/{key}")])?;
    case.at("parts")
        .at(key)
        .items()
        .get(index)
        .cloned()
        .ok_or_else(|| format!("missing {key} entry {index} in {id}"))
}
fn image(f: &impl Measurements, id: &str, index: usize) -> Read<F> {
    Ok(part(f, id, "images", index)?.at("frame").clone())
}
fn title(f: &impl Measurements, id: &str, index: usize) -> Read<F> {
    part(f, id, "labels", index)
}
fn inset(f: &impl Measurements) -> Read<f64> {
    value(&sample(f, HIGHLIGHT, "highlight")?, "x")
}
fn pitch(f: &impl Measurements) -> Read<f64> {
    Ok(value(title(f, MENU, 1)?.at("frame"), "y")? - value(title(f, MENU, 0)?.at("frame"), "y")?)
}
fn corners(f: &impl Measurements, id: &str) -> Read<F> {
    let corner = part(f, id, "corners", 0)?;
    Ok(continuous(F::object([(
        "borderRadius",
        corner.at("radius").clone(),
    )])))
}
fn content(name: &str) -> F {
    F::object([
        ("name", text(name)),
        (
            "style",
            F::object([
                ("position", text("relative")),
                ("direction", text("column")),
            ]),
        ),
        ("slot", text("content")),
    ])
}
fn menu(f: &impl Measurements) -> Read<F> {
    let radius = corners(f, MENU)?;
    let style = F::object([
        ("position", text("relative")),
        ("direction", text("column")),
        ("paddingY", number(inset(f)?)),
        ("background", F::Text(f.color("menuFill", MENU, "fill")?)),
        ("color", text("$label")),
        (
            "boxShadow",
            glass::cast(f, MENU, "shadow", 0., value(&geometry(f, MENU)?, "height")?)?,
        ),
    ]);
    let edge = overlay(
        F::object([("position", text("absolute")), ("inset", number(0.))]),
        &radius,
    );
    let edge = overlay(edge, &glass::lighting(f, "menu", MENU, "fill", "rim")?);
    let edge = F::object([
        ("name", text("edge")),
        ("source", text("measured")),
        ("style", edge),
    ]);
    let root = F::object([
        ("name", text("menu")),
        ("source", text("measured")),
        ("style", overlay(style, &radius)),
        ("parts", list([edge, content("items")])),
    ]);
    let open = list([F::object([(
        "what",
        text(
            "What shines through the glass from behind the window; it is drawn as over a plain window",
        ),
    )])]);
    Ok(F::object([
        ("source", text("menu")),
        (
            "hands",
            words(&["number:state-column", "number:submenu-column"]),
        ),
        ("open", open),
        ("root", root),
    ]))
}
fn separator(f: &impl Measurements) -> Read<F> {
    let id = "menu-separator";
    let line = sample(f, id, "line")?;
    let y = |index| value(title(f, id, index)?.at("frame"), "y");
    let h = pitch(f)?;
    let style = F::object([
        ("width", text("fill")),
        ("height", number(y(1)? - y(0)? - h)),
        ("paddingTop", number(value(&line, "y")? - inset(f)? - h)),
        ("paddingX", line.at("x").clone()),
    ]);
    let stroke = F::object([
        ("height", line.at("height").clone()),
        ("grow", number(1.)),
        ("background", ink(f, "menuLine", id, "line")?),
    ]);
    let line = F::object([
        ("name", text("line")),
        ("source", text("measured")),
        ("style", stroke),
    ]);
    let root = F::object([
        ("name", text("room")),
        ("source", text("measured")),
        ("style", style),
        ("parts", list([line])),
    ]);
    Ok(F::object([("source", text("menuItem")), ("root", root)]))
}
fn popover(f: &impl Measurements) -> Read<F> {
    let body = sample(f, "popover", "body")?;
    let frame = geometry(f, "popover")?;
    let fill = F::Text(f.color("popoverFill", "popover", "fill")?);
    let style = overlay(
        F::object([
            ("position", text("absolute")),
            ("inset", body.at("x").clone()),
            ("background", fill.clone()),
        ]),
        &corners(f, "popover")?,
    );
    let mut parts = vec![F::object([
        ("name", text("body")),
        ("source", text("measured")),
        ("style", style),
    ])];
    for (id, side, flag) in [
        ("popover", "bottom", "!variant:below|left|right"),
        ("popover.below", "top", "variant:below"),
        ("popover.left", "right", "variant:left"),
        ("popover.right", "left", "variant:right"),
    ] {
        let m = sample(f, id, "arrow")?;
        let glyph = format!("popover-arrow-{side}");
        let mut style = placed(f, &glyph, &m, shape(&m, "bubbleArrow", side)?, [0.; 2])?;
        let (start, axis, margin) = if matches!(side, "top" | "bottom") {
            ("left", "width", "marginStart")
        } else {
            ("top", "height", "marginTop")
        };
        let length = value(&style, axis)?;
        if value(&style, start)? + length / 2. != value(&frame, axis)? / 2. {
            return Err("the arrow is not in the middle".into());
        }
        let near = match side {
            "bottom" => value(&frame, "height")? - value(&style, "top")? - value(&style, "height")?,
            "right" => value(&frame, "width")? - value(&style, "left")? - value(&style, "width")?,
            _ => value(&style, side)?,
        };
        style.assign("left", None);
        style.assign("top", None);
        style.put(side, number(near));
        style.put(start, text("50%"));
        style.put(margin, number(-length / 2.));
        style.put("color", fill.clone());
        parts.push(F::object([
            ("name", text("arrow")),
            ("source", text("measured")),
            ("only", words(&[flag])),
            ("glyph", text(&glyph)),
            ("style", style),
        ]));
    }
    parts.push(content("content"));
    let style = F::object([
        ("position", text("relative")),
        ("direction", text("column")),
        ("padding", body.at("x").clone()),
        ("color", text("$label")),
    ]);
    let root = F::object([
        ("name", text("popover")),
        ("source", text("measured")),
        ("style", style),
        (
            "when",
            list([condition(
                &["has:full-size"],
                F::object([("padding", number(0.))]),
            )]),
        ),
        ("parts", F::List(parts)),
    ]);
    let open=list(["The shadow and the light around the glass, which the window server draws, and what shines through it","Where along its side the arrow stands follows the view it points at; it is drawn in the middle"].map(|s|F::object([("what",text(s))])));
    Ok(F::object([
        ("source", text("popover")),
        ("plain", words(&["above"])),
        ("open", open),
        ("root", root),
    ]))
}

fn token(label: &F) -> Read<F> {
    let color = label.at("color").text().ok_or("missing menu label color")?;
    Ok(text(&format!(
        "${}",
        color.strip_suffix("Color").unwrap_or(color)
    )))
}
fn inks(f: &impl Measurements) -> Read<[F; 2]> {
    Ok([
        condition(
            &["disabled"],
            F::object([("color", text("$tertiaryLabel"))]),
        ),
        condition(
            &CHOSEN,
            F::object([("color", ink(f, "menuChosenInk", HIGHLIGHT, "check")?)]),
        ),
    ])
}
