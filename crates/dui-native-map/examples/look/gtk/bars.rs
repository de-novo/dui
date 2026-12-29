//! Title bars, toolbar slots and the same window furniture inside dialogs.
use super::*;
use parts::*;
const BAR: &str = "title-bar";
const BUTTONS: &str = "window-controls";
pub(super) const PAGES: &str = "keyboard-shortcuts-window-height-6";

fn row() -> Js {
    object([("alignItems", t("center")), ("gap", n(6.))])
}
fn dim(opacity: f64) -> Js {
    list([condition(
        "inactive",
        object([("opacity", n(opacity * 0.5))]),
    )])
}
fn content(one: Js) -> Js {
    let p = one
        .field("parts")
        .field("nodes")
        .items()
        .find(|p| p.field("content").yes())
        .unwrap_or(Js::UNDEFINED);
    required(p, t("content"))
}
fn controls(f: Js, gtk: bool) -> Reply {
    let first = frame(f, BUTTONS, "button", 0)?;
    let second = frame(f, BUTTONS, "button", 1)?;
    let style = object([
        ("alignItems", t("center")),
        ("height", first.field("height")),
    ]);
    let root = part("row", style);
    let button = object([("alignItems", t("center")), ("justifyContent", t("center"))]);
    if gtk {
        style.write("gap", n(x(second) - x(first) - first.field("width").n()));
        let ink =
            |token, inactive| facts::ink(f, t(BUTTONS), t("image"), t(token), n(0.), n(inactive));
        style.write("color", ink("$text", 0.)?);
        root.write(
            "when",
            list([condition(
                "inactive",
                object([("color", ink("$dimText", 1.)?)]),
            )]),
        );
        button.write("width", first.field("width"));
        button.write("height", first.field("height"))
    } else {
        frame(f, BUTTONS, "button", 2)?;
        let node = case(f, t(BUTTONS))?
            .field("parts")
            .field("nodes")
            .items()
            .find(|p| p.field("name").text() == "button")
            .unwrap_or(Js::UNDEFINED);
        let size = required(required(node, t("content")), t("width"));
        let fill = facts::share(f, t(BUTTONS), t("circle"), t("text"))?;
        style.write("gap", n(x(second) - first.field("width").n()));
        merge(
            button,
            object([
                ("square", size),
                ("marginX", n((first.field("width").n() - size.n()) / 2.)),
                ("borderRadius", n(size.n() / 2.)),
                ("background", fill),
                ("color", t("$text")),
            ]),
        );
    }
    let buttons = Js::array();
    for name in ["minimize", "maximize", "restore", "close"] {
        let mark = part("mark", object([("square", n(16.))]));
        mark.write("glyph", t(name));
        let only = match name {
            "maximize" => list([t("!has:without-maximize"), t("!has:maximized")]),
            "restore" => list([t("!has:without-maximize"), t("has:maximized")]),
            _ => list([Js::str(&format!("!has:without-{name}"))]),
        };
        push(
            buttons,
            object([
                ("name", t(name)),
                ("style", button.copy()),
                ("parts", list([mark])),
                ("only", only),
            ]),
        )
    }
    root.write("parts", buttons);
    Ok(root)
}
fn title_parts(gtk: bool, beyond: f64) -> Js {
    let slot = |name| object([("name", t(name)), ("style", row()), ("slot", t(name))]);
    let trailing = if gtk {
        let when = object([
            ("if", list([t("item:window-controls"), t("last")])),
            ("style", object([("marginEnd", n(beyond))])),
        ]);
        let one = object([
            ("name", t("one")),
            ("repeat", t("slot:trailing")),
            ("when", list([when])),
            ("slot", t("item")),
        ]);
        object([
            ("name", t("trailing")),
            ("style", row()),
            ("parts", list([one])),
        ])
    } else {
        slot("trailing")
    };
    let label = |name, kind, style, alpha| {
        let out = object([("name", t(name)), ("type", t(kind)), ("style", style)]);
        if gtk {
            out.write("when", dim(alpha))
        }
        out.write("slot", t(name));
        out
    };
    let title = label(
        "title",
        "bold",
        object([
            ("whiteSpace", t("nowrap")),
            ("pixelSnapping", t("text-nearest-point")),
        ]),
        1.,
    );
    let subtitle = label("subtitle", "small", object([("opacity", n(0.55))]), 0.55);
    let end = object([
        ("alignItems", t("center")),
        ("grow", n(1.)),
        ("flexBasis", n(0.)),
        ("gap", n(6.)),
    ]);
    let last = end.copy();
    last.write("justifyContent", t("end"));
    let group = |name, style, inside| {
        let out = part(name, style);
        if !gtk {
            out.write("when", dim(1.))
        }
        out.write("parts", inside);
        out
    };
    let titles = group(
        "titles",
        object([("direction", t("column")), ("alignItems", t("center"))]),
        list([
            title,
            subtitle,
            object([("name", t("content")), ("slot", t("content"))]),
        ]),
    );
    list([
        group("start", end, list([slot("leading")])),
        titles,
        group("end", last, list([trailing, slot("actions")])),
    ])
}
fn title(f: Js, gtk: bool) -> Reply {
    let one = case(f, t(BAR))?;
    let size = one.field("geometry").field("frame");
    let inactive = object([("inactive", n(1.))]);
    let paint = |key, color, options| facts::paint(f, BAR, key, t(color), options);
    let style = object([
        ("alignItems", t("center")),
        ("height", size.field("height")),
        ("width", t("fill")),
    ]);
    let (when, beyond) = if gtk {
        let first = frame(f, BAR, "windowhandle", 0)?;
        paint("column.fill.2", "$headerLow", Js::UNDEFINED)?;
        paint("line", "$headerLine", Js::UNDEFINED)?;
        paint("fill", "$window", inactive)?;
        paint("line", "$dimLine", inactive)?;
        let closing = case(f, t("title-bar-close"))?
            .field("geometry")
            .field("frame");
        let close = frame(f, BUTTONS, "button", 0)?;
        let cross = frame(f, "title-bar-close", "image", 0)?;
        let beyond = closing.field("width").n()
            - x(cross)
            - (cross.field("width").n() + close.field("width").n()) / 2.
            - x(first);
        style.write("paddingX", first.field("x"));
        style.write("gap", n(6.));
        merge(style, boxes::graded("header"));
        let flat = boxes::flat(t("$window"));
        flat.write("borderBottomColor", t("$dimLine"));
        (list([condition("inactive", flat)]), beyond)
    } else {
        let area = content(one);
        paint("line", "$headerLine over $header", Js::UNDEFINED)?;
        paint("side", "$border over $header", Js::UNDEFINED)?;
        paint("line", "$headerLine over $headerInactive", inactive)?;
        merge(
            style,
            object([
                ("paddingX", n(x(area) - 1.)),
                ("gap", n(6.)),
                ("background", t("$header")),
                ("borderLeftWidth", n(1.)),
                ("borderLeftStyle", t("solid")),
                ("borderLeftColor", t("$border")),
                ("borderRightWidth", n(1.)),
                ("borderRightStyle", t("solid")),
                ("borderRightColor", t("$border")),
            ]),
        );
        let solid = |color| {
            object([
                ("borderLeftColor", t(color)),
                ("borderRightColor", t(color)),
            ])
        };
        (
            list([
                condition("inactive", object([("background", t("$headerInactive"))])),
                condition("has:solid", solid("$header")),
                object([
                    ("if", list([t("has:solid"), t("inactive")])),
                    ("style", solid("$headerInactive")),
                ]),
            ]),
            0.,
        )
    };
    style.write("borderBottom", n(1.));
    style.write("borderBottomColor", t("$headerLine"));
    style.write(
        "color",
        facts::ink(f, t(BAR), t("label"), t("$text"), n(0.), n(0.))?,
    );
    Ok(object([
        ("name", t("bar")),
        ("style", style),
        ("when", when),
        ("parts", title_parts(gtk, beyond)),
    ]))
}
pub(super) fn window_parts(f: Js, gtk: bool) -> Reply {
    if !gtk {
        facts::paint(f, PAGES, "header", t("$window"), Js::UNDEFINED)?;
    }
    let bar = title(f, gtk)?;
    if !gtk {
        let padding = x(frame(f, PAGES, "button", 3)?) - x(frame(f, PAGES, "headerbar", 0)?);
        bar.write(
            "style",
            object([
                ("alignItems", t("center")),
                ("height", bar.field("style").field("height")),
                ("width", t("fill")),
                ("paddingX", n(padding)),
                ("gap", n(6.)),
            ]),
        );
        bar.write("when", Js::UNDEFINED)
    }
    let controls = controls(f, gtk)?;
    if gtk {
        let margin = right(frame(f, PAGES, "windowhandle", 0)?)
            - right(frame(f, PAGES, "windowcontrols", 0)?);
        controls.field("style").write("marginEnd", n(margin))
    }
    Ok(object([
        ("bar", bar),
        ("controls", controls),
        ("line", t(if gtk { "$line" } else { "$border" })),
        ("inside", t(if gtk { "$view" } else { "$header" })),
    ]))
}
fn toolbar(f: Js, gtk: bool) -> Reply {
    let id = "toolbar";
    let one = case(f, t(id))?;
    let size = one.field("geometry").field("frame");
    let area = if gtk {
        frame(f, id, "button", 0)?
    } else {
        content(one)
    };
    let style = object([
        ("alignItems", t("center")),
        ("minHeight", size.field("height")),
        ("width", t("fill")),
        ("paddingX", area.field("x")),
        ("gap", n(6.)),
    ]);
    let out = part("bar", style);
    let first = row();
    first.write("grow", n(1.));
    let start = part("start", first);
    let last = part("trailing", row());
    let line = if gtk {
        facts::paint(f, id, "line", t("$line"), Js::UNDEFINED)?
    } else {
        facts::paint(f, id, "line", t("$headerLine over $header"), Js::UNDEFINED)?;
        facts::paint(
            f,
            id,
            "fill",
            t("$headerInactive"),
            object([("inactive", n(1.))]),
        )?;
        style.write(
            "background",
            facts::paint(f, id, "fill", t("$header"), Js::UNDEFINED)?,
        );
        out.write(
            "when",
            list([condition(
                "inactive",
                object([("background", t("$headerInactive"))]),
            )]),
        );
        start.write("when", dim(1.));
        last.write("when", dim(1.));
        t("$headerLine")
    };
    merge(
        style,
        object([
            ("borderTop", n(1.)),
            ("borderTopColor", line),
            ("color", t("$text")),
        ]),
    );
    start.write(
        "parts",
        list([object([
            ("name", t("items")),
            ("style", row()),
            ("slot", t("content")),
        ])]),
    );
    last.write("slot", t("trailing"));
    out.write("parts", list([start, last]));
    Ok(out)
}
operation!(gtk_window_parts, |f, gtk| window_parts(f, gtk.yes()));
operation!(gtk_title_bar, |f, gtk| title(f, gtk.yes())
    .map(|root| measured(root, Js::array())));
operation!(gtk_toolbar, |f, gtk| toolbar(f, gtk.yes())
    .map(|root| measured(root, Js::array())));
operation!(gtk_window_controls, |f, gtk| controls(f, gtk.yes())
    .map(|root| measured(root, Js::array())));
