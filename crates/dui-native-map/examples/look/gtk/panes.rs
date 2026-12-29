//! Page containers, navigation, frames and labels.
use super::*;
use parts::*;
const PAGE: &str = "page";
const SIDE: &str = "navigation-sidebar";
const VERTICAL: &str = "variant:vertical";
const NONE: Js = Js::UNDEFINED;
fn size(f: Js, id: &'static str) -> Reply {
    Ok(case(f, t(id))?.field("geometry").field("frame"))
}
fn label(f: Js, id: &'static str) -> Reply {
    Ok(required(
        case(f, t(id))?.field("parts").field("labels").at(n(0.)),
        t("frame"),
    ))
}
fn paint(f: Js, id: &str, key: &str, token: &'static str) -> Reply {
    facts::paint(f, id, key, t(token), NONE)
}
fn ink(f: Js, id: &'static str, token: &'static str) -> Reply {
    facts::ink(f, t(id), t("label"), t(token), n(0.), n(0.))
}
fn radius(f: Js, id: &'static str) -> Reply {
    facts::radius(f, t(id), t("radius"), f.field("radiusScale"))
}
fn edge(gtk: bool) -> &'static str {
    if gtk { "$line" } else { "$border" }
}
fn slot(name: &'static str, style: Js, key: &'static str) -> Js {
    let out = object([("name", t(name))]);
    if style.yes() {
        out.write("style", style)
    }
    out.write("slot", t(key));
    out
}
fn body(name: &'static str, style: Js) -> Js {
    object([("name", t(name)), ("type", t("body")), ("style", style)])
}
fn icon(key: &'static str) -> Js {
    slot(key, object([("square", n(16.))]), key)
}
fn standard() -> Js {
    let text = |name| slot(name, object([("whiteSpace", t("nowrap"))]), name);
    list([icon("icon"), text("label"), text("content")])
}
fn dim() -> Js {
    condition("disabled", object([("opacity", n(0.5))]))
}
fn strip(f: Js, gtk: bool) -> Reply {
    let h = frame(f, PAGE, "header", 0)?;
    let tab = frame(f, PAGE, "tab", 0)?;
    let next = frame(f, PAGE, "tab", 1)?;
    let style = object([
        ("width", t("fill")),
        ("height", h.field("height")),
        ("paddingX", n(x(tab) - x(h))),
    ]);
    if gtk {
        style.write("background", paint(f, PAGE, "header", "$trough")?)
    }
    style.write("borderBottom", n(1.));
    style.write(
        "borderBottomColor",
        if gtk {
            t("$line")
        } else {
            paint(f, PAGE, "headerLine", "$border")?
        },
    );
    let tracks = object([
        ("kind", t("tracks")),
        ("tracks", list([object([("fr", n(1.))])])),
    ]);
    let grid = object([
        ("display", t("grid")),
        ("gridAutoFlow", t("column")),
        ("gridAutoColumns", tracks),
        ("gap", n(x(next) - x(tab) - tab.field("width").n())),
    ]);
    let root = part("strip", style);
    root.write("parts", list([slot("items", grid, "content")]));
    Ok(root)
}
fn tab(f: Js, gtk: bool) -> Reply {
    let tab = frame(f, PAGE, "tab", 0)?;
    let word = frame(f, PAGE, "label", 0)?;
    let line = probe(f, PAGE, if gtk { "tabLine" } else { "line" }, "light")?;
    let color = line.at(n(2.));
    if gtk && !unsafe { equal(color, f.field("colors").field("accent").field("light")) } {
        return Err(format!("the line of a tab is {}", color.text()));
    }
    let style = object([
        ("alignItems", t("center")),
        ("justifyContent", t("center")),
        ("height", n(tab.field("height").n() - 1.)),
        ("paddingX", n(x(word) - x(tab))),
        ("gap", n(6.)),
        ("color", ink(f, PAGE, "$text")?),
    ]);
    let root = body("tab", style);
    root.write(
        "when",
        list([if gtk {
            condition("disabled", object([("color", t("$dimText"))]))
        } else {
            dim()
        }]),
    );
    let children = standard();
    let underline = object([
        ("position", t("absolute")),
        ("left", n(0.)),
        ("right", n(0.)),
        ("bottom", n(-1.)),
        ("height", line.at(n(1.))),
        ("background", t("$accent")),
    ]);
    push(
        children,
        object([
            ("name", t("line")),
            ("only", list([t("selected")])),
            ("style", underline),
        ]),
    );
    let dot = object([
        ("position", t("absolute")),
        ("right", n(6.)),
        ("top", n(9.)),
        ("square", n(6.)),
        ("borderRadius", n(3.)),
        (
            "background",
            t(if gtk { "$attention" } else { "$accentText" }),
        ),
    ]);
    push(
        children,
        object([
            ("name", t("attention")),
            ("only", list([t("has:attention"), t("!is:attention=0")])),
            ("style", dot),
        ]),
    );
    root.write("parts", children);
    Ok(root)
}
fn page(f: Js, gtk: bool) -> Reply {
    let root = part(
        "page",
        object([
            ("direction", t("column")),
            ("width", t("fill")),
            ("border", n(1.)),
            ("borderColor", paint(f, PAGE, "edge", edge(gtk))?),
        ]),
    );
    let content = object([
        ("direction", t("column")),
        ("grow", n(1.)),
        ("minHeight", n(0.)),
        ("background", paint(f, PAGE, "body", "$view")?),
    ]);
    root.write(
        "parts",
        list([
            slot("tab-bar", object([("width", t("fill"))]), "tab-bar"),
            slot("content", content, "content"),
        ]),
    );
    Ok(root)
}
fn sidebar(f: Js, gtk: bool) -> Reply {
    let first = frame(f, SIDE, "row", 0)?;
    let next = frame(f, SIDE, "row", 1)?;
    let style = object([("direction", t("column"))]);
    if gtk {
        style.write("padding", first.field("x"));
        style.write("height", t("fill"));
        style.write("background", paint(f, SIDE, "fill", "$sidebar")?)
    } else {
        let pane = case(f, t(SIDE))?
            .field("parts")
            .field("nodes")
            .items()
            .find(|p| p.field("name").text() == "list")
            .unwrap_or(NONE);
        style.write("paddingX", first.field("x"));
        style.write("paddingY", required(pane, t("content")).field("y"));
        style.write("height", t("fill"))
    }
    merge(
        style,
        object([
            ("borderRightWidth", n(1.)),
            ("borderRightStyle", t("solid")),
            ("borderRightColor", paint(f, SIDE, "line", edge(gtk))?),
            (
                "color",
                if gtk {
                    ink(f, SIDE, "$viewText")?
                } else {
                    t("$text")
                },
            ),
        ]),
    );
    let items = object([
        ("direction", t("column")),
        ("gap", n(y(next) - y(first) - first.field("height").n())),
    ]);
    let root = part("pane", style);
    root.write("parts", list([slot("items", items, "content")]));
    Ok(root)
}
fn sidebar_item(f: Js, gtk: bool) -> Reply {
    let row = frame(f, SIDE, "row", 0)?;
    let word = label(f, SIDE)?;
    let root = body(
        "row",
        object([
            ("alignItems", t("center")),
            ("height", row.field("height")),
            ("width", t("fill")),
            ("paddingX", n(x(word) - x(row))),
            ("gap", n(8.)),
            ("borderRadius", radius(f, SIDE)?),
        ]),
    );
    let background = if gtk {
        paint(f, SIDE, "selected", "$sidebarSelected")?
    } else {
        facts::share(f, t(SIDE), t("selected"), t("text"))?
    };
    root.write(
        "when",
        list([condition("selected", object([("background", background)]))]),
    );
    root.write("parts", standard());
    Ok(root)
}
fn group(f: Js, gtk: bool) -> Reply {
    let id = "group-box";
    let padding = object([("padding", n(x(label(f, id)?) - 1.))]);
    let style = object([
        ("direction", t("column")),
        ("border", n(1.)),
        ("borderColor", paint(f, id, "edge", edge(gtk))?),
        ("borderRadius", radius(f, id)?),
        ("overflow", t("hidden")),
        ("color", ink(f, id, "$text")?),
    ]);
    let root = body("frame", style);
    root.write(
        "parts",
        list([
            slot("title", padding, "title"),
            slot("label", padding, "label"),
            slot(
                "content",
                object([("direction", t("column")), ("grow", n(1.))]),
                "content",
            ),
        ]),
    );
    Ok(root)
}
fn expander(f: Js, gtk: bool) -> Reply {
    let id = "expander";
    let off = if gtk {
        paint(f, id, "arrow.color", "$text")?;
        condition(
            "disabled",
            object([("color", ink(f, "expander-disabled", "$dimText")?)]),
        )
    } else {
        dim()
    };
    let head = size(f, id)?;
    let arrow = frame(f, id, id, 0)?;
    let title = label(f, id)?;
    let mark = |name, glyph, state| {
        object([
            ("name", t(name)),
            (
                "style",
                object([
                    ("square", n(16.)),
                    ("opacity", n(if gtk { 1. } else { 0.7 })),
                ]),
            ),
            ("glyph", t(glyph)),
            ("only", list([t(state)])),
        ])
    };
    let root = part(
        "root",
        object([
            ("direction", t("column")),
            ("width", t("fill")),
            ("color", ink(f, id, "$text")?),
        ]),
    );
    let header = body(
        "header",
        object([
            ("alignItems", t("center")),
            ("gap", n(x(title) - arrow.field("width").n())),
            ("minHeight", head.field("height")),
        ]),
    );
    header.write(
        "parts",
        list([
            mark("closed", "right", "!expanded"),
            mark("open", "down", "expanded"),
            slot("title", NONE, "title"),
        ]),
    );
    let nested = body("body", object([("direction", t("column"))]));
    nested.write(
        "when",
        list([condition("!expanded", object([("display", t("none"))]))]),
    );
    nested.write("slot", t("content"));
    root.write("when", list([off]));
    root.write("parts", list([header, nested]));
    Ok(root)
}
fn message(f: Js, gtk: bool) -> Reply {
    let id = "message-bar-info";
    let area = size(f, id)?;
    let content = frame(f, id, "label", 0)?;
    let close = frame(f, id, "button", 0)?;
    let style = object([
        ("alignItems", t("center")),
        ("minHeight", area.field("height")),
        ("width", t("fill")),
        ("paddingX", content.field("x")),
        ("gap", n(6.)),
        ("borderBottom", n(1.)),
    ]);
    let rules = Js::array();
    if gtk {
        let other = size(f, "message-bar-other")?;
        for name in [
            "message-bar-error",
            "message-bar-question",
            "message-bar-warning",
        ] {
            paint(f, name, "fill", "$message")?;
            paint(f, name, "edge", "$divider")?;
        }
        style.write("borderBottomColor", paint(f, id, "edge", "$divider")?);
        style.write("background", paint(f, id, "fill", "$message")?);
        style.write("color", ink(f, id, "$text")?);
        push(
            rules,
            condition(
                "variant:other",
                object([
                    ("minHeight", other.field("height")),
                    ("borderBottom", n(0.)),
                    (
                        "background",
                        paint(f, "message-bar-other", "fill", "#00000000")?,
                    ),
                ]),
            ),
        )
    } else {
        paint(f, "message-bar-other", "line", "$shade")?;
        for (name, token) in [
            ("info", "$accent"),
            ("question", "$accent"),
            ("warning", "$warning"),
            ("error", "$error"),
            ("success", "$success"),
        ] {
            let fill = Js::str(&format!("{token}/0.3"));
            if name != "success" {
                facts::paint(
                    f,
                    &format!("message-bar-{name}"),
                    "fill",
                    fill,
                    object([("ground", t("$window"))]),
                )?;
            }
            push(
                rules,
                object([
                    ("if", list([Js::str(&format!("variant:{name}"))])),
                    ("style", object([("background", fill)])),
                ]),
            )
        }
        style.write("borderBottomColor", t("$shade"));
        style.write("color", ink(f, id, "$text")?)
    }
    let root = body("bar", style);
    root.write("when", rules);
    let texts = part(
        "texts",
        object([
            ("alignItems", t("center")),
            ("grow", n(1.)),
            ("shrink", n(1.)),
            ("gap", n(6.)),
        ]),
    );
    texts.write(
        "parts",
        list([
            object([
                ("name", t("title")),
                ("type", t("bold")),
                ("slot", t("title")),
            ]),
            slot("text", NONE, "text"),
            slot("content", NONE, "content"),
        ]),
    );
    let actions = slot(
        "actions",
        object([("alignItems", t("center")), ("gap", n(6.))]),
        "actions",
    );
    let close = part(
        "close",
        object([
            ("alignItems", t("center")),
            ("justifyContent", t("center")),
            ("square", close.field("width")),
        ]),
    );
    if gtk {
        let color = facts::ink(f, t(id), t("image"), t("$dimText"), n(0.), n(1.))?;
        close.write(
            "when",
            list([condition("inactive", object([("color", color)]))]),
        )
    }
    let mark = part("mark", object([("square", n(16.))]));
    mark.write("glyph", t("close"));
    close.write("parts", list([mark]));
    root.write("parts", list([icon("icon"), texts, actions, close]));
    let out = measured(root, Js::array());
    out.write(
        "plain",
        if gtk {
            list(["info", "warning", "question", "error", "success"].map(t))
        } else {
            list([t("other")])
        },
    );
    Ok(out)
}
fn status(f: Js) -> Reply {
    let id = "status-bar";
    let style = object([
        ("alignItems", t("center")),
        ("minHeight", size(f, id)?.field("height")),
        ("width", t("fill")),
        ("paddingX", label(f, id)?.field("x")),
        ("color", ink(f, id, "$text")?),
    ]);
    let root = body("bar", style);
    root.write(
        "parts",
        list([slot("content", NONE, "content"), slot("text", NONE, "text")]),
    );
    Ok(root)
}
fn divider(f: Js, gtk: bool) -> Reply {
    let height = size(f, "divider")?.field("height");
    let color = if gtk {
        t("$divider")
    } else {
        paint(f, "divider", "line", "$border")?
    };
    let root = part(
        "line",
        object([
            ("height", height),
            ("width", t("fill")),
            ("background", color),
        ]),
    );
    let width = size(f, "divider-vertical")?.field("width");
    root.write(
        "when",
        list([condition(
            VERTICAL,
            object([("width", width), ("height", t("fill"))]),
        )]),
    );
    Ok(root)
}
fn split(f: Js, gtk: bool) -> Reply {
    let id = "pane-divider-vertical-thin";
    let thick = "pane-divider-vertical-wide";
    let thin = probe(f, id, "lines.0.1", "light")?;
    let wide = size(f, thick)?.field("width");
    let line = edge(gtk);
    paint(f, id, "lines.0.2", line)?;
    paint(f, thick, "lines.0.2", line)?;
    paint(f, thick, "lines.2.2", line)?;
    let edge_line = |name, at| {
        let p = part(
            name,
            object([
                ("position", t("absolute")),
                ("left", n(0.)),
                ("right", n(0.)),
                ("top", at),
                ("height", thin),
                ("background", t(line)),
            ]),
        );
        let upright = object([
            ("right", t("auto")),
            ("left", at),
            ("top", n(0.)),
            ("bottom", n(0.)),
            ("width", thin),
            ("height", t("auto")),
        ]);
        p.write("when", list([condition(VERTICAL, upright)]));
        p
    };
    let root = part(
        "divider",
        object([
            ("direction", t("column")),
            ("height", thin),
            ("width", t("fill")),
        ]),
    );
    root.write(
        "when",
        list([
            condition("has:wide", object([("height", wide)])),
            condition(
                VERTICAL,
                object([
                    ("direction", t("row")),
                    ("width", thin),
                    ("height", t("fill")),
                ]),
            ),
            object([
                ("if", list([t("has:wide"), t(VERTICAL)])),
                ("style", object([("width", wide)])),
            ]),
        ]),
    );
    let second = edge_line("second-line", n(wide.n() - thin.n()));
    second.write("only", list([t("has:wide")]));
    root.write("parts", list([edge_line("line", n(0.)), second]));
    Ok(root)
}
fn inscription(f: Js, gtk: bool) -> Reply {
    let off = if gtk {
        condition(
            "disabled",
            object([("color", ink(f, "text-label-disabled", "$dimText")?)]),
        )
    } else {
        dim()
    };
    let root = body("text", object([("color", ink(f, "text-label", "$text")?)]));
    root.write("when", list([off]));
    let cut = object([
        ("display", t("block")),
        ("minWidth", n(0.)),
        ("shrink", n(1.)),
    ]);
    for (key, default) in [
        ("overflowX", "visible"),
        ("overflowY", "visible"),
        ("inlineTruncation", "clip"),
        ("truncationPosition", "end"),
    ] {
        cut.write(key, object([("author", t(key)), ("else", t(default))]))
    }
    let flush = |value| object([("truncationPosition", t(value))]);
    let ellipsis = list([
        condition("given:truncationPosition=start", flush("start-flush")),
        condition("given:truncationPosition=middle", flush("middle-flush")),
    ]);
    let words = |name| {
        object([
            ("name", t(name)),
            ("style", cut),
            ("when", ellipsis),
            ("slot", t(name)),
        ])
    };
    root.write("parts", list([words("content"), words("text")]));
    Ok(root)
}
fn image(f: Js, gtk: bool) -> Reply {
    let style = object([
        ("square", size(f, "icon")?.field("width")),
        (
            "color",
            facts::ink(f, t("icon"), t("image"), t("$text"), n(0.), n(0.))?,
        ),
    ]);
    let root = part("icon", style);
    root.write("parts", list([icon("content")]));
    if gtk {
        root.write("when", list([dim()]))
    }
    Ok(root)
}
fn entry(f: Js, gtk: bool, kind: &str) -> Reply {
    let root = match kind {
        "tab-strip" => strip(f, gtk),
        "tab" => tab(f, gtk),
        "page" => page(f, gtk),
        "navigation-sidebar" => sidebar(f, gtk),
        "navigation-sidebar-item" => sidebar_item(f, gtk),
        "group-box" => group(f, gtk),
        "expander" => expander(f, gtk),
        "message-bar" => return message(f, gtk),
        "status-bar" => status(f),
        "divider" => divider(f, gtk),
        "pane-divider" => split(f, gtk),
        "text-label" => inscription(f, gtk),
        "icon" => image(f, gtk),
        _ => return Err(format!("unknown GTK pane {kind}")),
    }?;
    Ok(measured(root, Js::array()))
}
pub(super) fn build_pane(f: Js, gtk: bool, kind: &str) -> Reply {
    entry(f, gtk, kind)
}
