//! Shared sheet header, title and close button. A scrolling sheet extends
//! below the screen and therefore has no visible lower corners.
use super::*;
pub(super) fn typography(style: F) -> F {
    extend(
        F::object([
            ("fontSize", number(17.)),
            ("lineHeight", number(22.)),
            ("letterSpacing", number(0.)),
            ("whiteSpace", text("nowrap")),
        ]),
        style,
    )
}
fn header(f: &impl Measurements, id: &str, token: &str, title: (&str, F)) -> Read<F> {
    let sign = sample(f, id, "cross")?;
    apart(f, "sheetInk", id, "words.title")?;
    let title_style = typography(F::object([
        ("fontWeight", number(600.)),
        ("position", text("absolute")),
        ("left", number(60.)),
        ("right", number(60.)),
        ("top", number(27.5)),
        ("justifyContent", text("center")),
        ("color", text("$sheetInk")),
    ]));
    let title = F::object([("name", text("title")), ("style", title_style), title]);
    let style = F::object([
        ("position", text("absolute")),
        ("right", number(16.)),
        ("top", number(16.)),
        ("width", number(44.)),
        ("height", number(44.)),
        ("borderRadius", number(22.)),
        (
            "background",
            paint(f, &format!("{token}Close"), id, "close", None)?,
        ),
        (
            "boxShadow",
            text(&format!(
                "{}, 0px 8px 32px 0px #00000014",
                rim(f, &format!("{token}Rim"), id, "rim")?
            )),
        ),
    ]);
    let mut cross = placed(f, "sheet-cross", &sign, shape(&sign, "cross")?, 342., 16.)?;
    let mut mark = cross.at("style").clone();
    mark.put(
        "color",
        paint(f, &format!("{token}Cross"), id, "cross", Some("color"))?,
    );
    cross.put("style", mark);
    let close = F::object([
        ("name", text("close")),
        ("style", style),
        ("parts", list([cross])),
    ]);
    Ok(F::object([
        ("name", text("header")),
        ("source", text("measured")),
        (
            "style",
            F::object([
                ("position", text("relative")),
                ("height", number(71.)),
                ("shrink", number(0.)),
            ]),
        ),
        ("parts", list([title, close])),
    ]))
}
pub(super) fn wide(height: f64, scroll: bool) -> F {
    extend(
        corners(38., if scroll { 0. } else { 62. }),
        F::object([
            ("position", text("relative")),
            ("direction", text("column")),
            ("width", text("fill")),
            ("height", number(height)),
            ("overflow", text("hidden")),
        ]),
    )
}
pub(super) fn sheet(f: &impl Measurements, fonts: bool) -> Read<F> {
    let (id, token, title, limit) = if fonts {
        (
            "font-picker",
            "font",
            ("text", text("Choose Font")),
            "The fonts that the user or the application added, and the fonts below the first screen",
        )
    } else {
        (
            "dictionary-panel",
            "dictionary",
            ("slot", text("title")),
            "What the dictionaries of the device say about the word: the simulated iPhone has none, and no API gives their text",
        )
    };
    let mut style = wide(dimension(f, id, "height")?, fonts);
    if fonts {
        f.panel_color("fontLine", id, "line", None, true)?;
    }
    let source = format!("{token}Sheet");
    style.put("background", paint(f, &source, id, "sheet", None)?);
    let mut parts = vec![header(f, id, token, title)?];
    if fonts {
        parts.extend(fonts::content(f)?);
    } else {
        for (name, label, top) in [
            ("nothing", "No Content Found", 347.3),
            ("search", "Search Web", 389.),
            ("manage", "Manage Dictionaries", 437.),
        ] {
            let mut line = typography(if name == "nothing" {
                F::object([("fontWeight", number(600.)), ("color", text("$sheetInk"))])
            } else {
                F::object([("color", text("$tint"))])
            });
            line = extend(
                line,
                F::object([
                    ("position", text("absolute")),
                    ("left", number(0.)),
                    ("right", number(0.)),
                    ("top", number(top)),
                    ("justifyContent", text("center")),
                ]),
            );
            parts.push(F::object([
                ("name", text(name)),
                ("text", text(label)),
                ("source", text("measured")),
                ("style", line),
            ]));
        }
    }
    Ok(F::object([
        ("source", text(&source)),
        ("open", list([gap(&[], limit)])),
        (
            "root",
            F::object([
                ("name", text("panel")),
                ("source", text("measured")),
                ("style", style),
                ("parts", F::List(parts)),
            ]),
        ),
    ]))
}
mod fonts;
