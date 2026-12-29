//! The application chooser uses a list with heading rows, an optional empty
//! state and extra buttons in the dialog variant.
use super::*;
use facts::{font, ink, node, paint};
const ALL: &str = "app-picker-all";
const NONE: &str = "app-picker-none";
const DIALOG: &str = "app-picker-dialog-none";
const HEADED: &str = "app-picker-dialog-heading";
fn t(value: &'static str) -> Js {
    Js::literal(value)
}
fn n(value: f64) -> Js {
    Js::num(value)
}
fn x(frame: Js) -> f64 {
    frame.field("x").n()
}
fn y(frame: Js) -> f64 {
    frame.field("y").n()
}
fn low(frame: Js) -> f64 {
    y(frame) + frame.field("height").n()
}
fn right(frame: Js) -> f64 {
    x(frame) + frame.field("width").n()
}
fn frame(facts: Js, id: &'static str, name: &'static str, index: u32) -> Reply {
    node(facts, t(id), t(name), n(index.into()))
}
fn selection(facts: Js, gtk: bool) -> Result<(Js, Js), String> {
    let label = |color, index| ink(facts, t(ALL), t("label"), t(color), n(index), Js(3));
    let chosen = |id, color, options| paint(facts, id, "chosen", t(color), options);
    let selected = list([t("selected")]);
    if gtk {
        let color = label("$viewText", 3.)?;
        let background = chosen(ALL, "$tableSelected", Js::UNDEFINED)?;
        let style = object([
            ("background", background),
            ("color", label("$onAccent", 1.)?),
        ]);
        let focused = chosen(
            "app-picker-dialog",
            "$accent",
            object([("inactive", Js(2))]),
        )?;
        Ok((
            color,
            list([
                object([("if", selected), ("style", style)]),
                object([
                    ("if", list([t("selected"), t("focused")])),
                    ("style", object([("background", focused)])),
                ]),
            ]),
        ))
    } else {
        let color = label("$text", 1.)?;
        let background = chosen(ALL, "$accent/0.25", object([("ground", t("$view"))]))?;
        Ok((
            color,
            list([object([
                ("if", selected),
                ("style", object([("background", background)])),
            ])]),
        ))
    }
}
fn row(facts: Js, gtk: bool) -> Reply {
    let (color, when) = selection(facts, gtk)?;
    let row = frame(facts, ALL, "row", 0)?;
    let image = frame(facts, ALL, "image", 0)?;
    let name = frame(facts, ALL, "label", 1)?;
    let head = frame(facts, ALL, "header", 0)?;
    let title = case(facts, t(ALL))?
        .field("parts")
        .field("labels")
        .at(n(0.))
        .field("frame");
    let style = object([
        ("alignItems", t("center")),
        ("width", t("fill")),
        ("height", row.field("height")),
        ("paddingX", n(x(image) - x(row))),
        ("gap", n(x(name) - right(image))),
        ("color", color),
    ]);
    let heading = font(facts, t(ALL), n(0.))?;
    heading.write("alignItems", t("start"));
    heading.write("height", head.field("height"));
    heading.write("paddingStart", n(x(title) - x(head)));
    heading.write("paddingTop", n(y(title) - y(head)));
    when.set(
        when.field("length"),
        object([
            ("if", list([t("variant:heading")])),
            ("type", t("bold")),
            ("style", heading),
        ]),
    );
    let icon = object([
        ("name", t("icon")),
        ("only", list([t("!variant:heading")])),
        ("style", object([("square", image.field("width"))])),
        ("slot", t("icon")),
    ]);
    let label = object([
        ("name", t("name")),
        ("style", object([("whiteSpace", t("nowrap"))])),
        ("slot", t("label")),
    ]);
    let root = object([
        ("name", t("row")),
        ("type", t("body")),
        ("style", style),
        ("when", when),
        ("parts", list([icon, label])),
    ]);
    Ok(object([("source", t("measured")), ("root", root)]))
}
fn empty(facts: Js) -> Reply {
    let icon = frame(facts, NONE, "image", 0)?;
    let words = frame(facts, NONE, "label", 0)?;
    let container = frame(facts, NONE, "box", 0)?;
    let style = object([
        ("position", t("absolute")),
        ("inset", n(0.)),
        ("direction", t("column")),
        ("alignItems", t("center")),
        ("justifyContent", t("center")),
        ("color", t("$text")),
        ("opacity", n(0.55)),
    ]);
    let mark = object([
        ("name", t("icon")),
        (
            "style",
            object([
                ("square", icon.field("height")),
                ("shrink", n(0.)),
                ("marginTop", n(y(icon) - y(container))),
            ]),
        ),
        ("glyph", t("apps")),
    ]);
    // Pango's large size is 1.2 times the theme's base size.
    let size = font(facts, t(NONE), n(0.))?.field("fontSize").n() * 1.2;
    let label = object([
        ("name", t("words")),
        (
            "style",
            object([
                ("marginTop", n(y(words) - low(icon))),
                ("fontSize", n(size)),
                ("textWidthBasis", t("longest-line")),
            ]),
        ),
        ("slot", t("empty")),
    ]);
    Ok(object([
        ("name", t("empty")),
        ("only", list([t("slot:empty")])),
        ("style", style),
        ("parts", list([mark, label])),
    ]))
}
fn picker(facts: Js, gtk: bool) -> Reply {
    let (id, line, color) = if gtk {
        (ALL, "$line", "$viewText")
    } else {
        ("app-picker-dialog", "$border over $window", "$text")
    };
    let edge = paint(facts, id, "edge", t(line), Js::UNDEFINED)?;
    paint(facts, ALL, "view", t("$view"), Js::UNDEFINED)?;
    let size = case(facts, t(DIALOG))?.field("geometry").field("frame");
    let chooser = frame(facts, DIALOG, "appchooser", 0)?;
    let all = frame(facts, DIALOG, "button", 0)?;
    let cancel = frame(facts, DIALOG, "button", 1)?;
    let select = frame(facts, DIALOG, "button", 2)?;
    let heading = frame(facts, HEADED, "label", 0)?;
    let below = frame(facts, HEADED, "appchooser", 0)?;
    let dialog = t("variant:dialog");
    let style = object([
        ("width", size.field("width")),
        ("height", size.field("height")),
        ("background", t("$window")),
        ("paddingX", chooser.field("x")),
        ("paddingTop", chooser.field("y")),
        ("paddingBottom", n(size.field("height").n() - low(select))),
    ]);
    let slot = |name, style| {
        object([
            ("name", t(name)),
            ("only", list([dialog, Js::str(&format!("slot:{name}"))])),
            ("style", style),
            ("slot", t(name)),
        ])
    };
    let title = slot(
        "heading",
        object([
            ("alignSelf", t("center")),
            ("marginTop", n(y(heading) - y(chooser))),
            ("marginBottom", n(y(below) - low(heading))),
        ]),
    );
    let rows = object([
        ("name", t("rows")),
        ("style", object([("direction", t("column"))])),
        ("slot", t("content")),
    ]);
    let body = object([
        ("name", t("list")),
        (
            "style",
            object([
                ("position", t("relative")),
                ("direction", t("column")),
                ("grow", n(1.)),
                ("shrink", n(1.)),
                ("border", n(1.)),
                ("borderColor", edge),
                ("background", t("$view")),
                ("color", t(color)),
                ("overflow", t("hidden")),
            ]),
        ),
        ("parts", list([rows, empty(facts)?])),
    ]);
    let view = slot(
        "view-all",
        object([
            ("direction", t("column")),
            ("marginTop", n(y(all) - low(chooser))),
        ]),
    );
    view.write("stretch", Js(2));
    let actions = slot(
        "actions",
        object([
            ("alignSelf", t("end")),
            ("marginTop", n(y(cancel) - low(all))),
            ("gap", n(x(select) - right(cancel))),
        ]),
    );
    let root = object([
        ("name", t("picker")),
        ("type", t("body")),
        (
            "style",
            object([("direction", t("column")), ("color", t("$text"))]),
        ),
        (
            "when",
            list([object([("if", list([dialog])), ("style", style)])]),
        ),
        ("parts", list([title, body, view, actions])),
    ]);
    let open = list([
        object([
            ("if", list([t("!slot:content"), t("!slot:empty")])),
            ("what", t("The apps that are installed")),
        ]),
        object([
            ("if", list([t("slot:empty")])),
            (
                "what",
                t(
                    "The icon over the words of an empty list is artwork of the toolkit, which dui does not have; a plain shape of dui stands in for it",
                ),
            ),
        ]),
    ]);
    Ok(object([
        ("source", t("measured")),
        ("open", open),
        ("root", root),
    ]))
}
operation!(gtk_app_picker, |facts, gtk| picker(facts, gtk.yes()));
operation!(gtk_app_row, |facts, gtk| row(facts, gtk.yes()));
