//! Keyboard shortcuts use the widest key group as the first column. Derive
//! spacing from the tall example and window controls from the short one.
use super::*;
use parts::*;
const PAGE: &str = "keyboard-shortcuts-window-height-12";
use bars::PAGES;
const GROUP: &str = "has:in-group";
const GESTURE: &str = "keyboard-shortcuts-row-pinch";
struct Places {
    single: Js,
    room: f64,
    groups: f64,
    columns: f64,
    below: f64,
    rows: f64,
    keys: f64,
    beside: f64,
    padding: f64,
    foot: f64,
    lead: f64,
}
fn places(f: Js) -> Result<Places, String> {
    let at = |name, index| frame(f, PAGE, name, index);
    let group = at("shortcuts-group", 0)?;
    let second = at("shortcuts-group", 1)?;
    let parts = case(f, t(PAGE))?.field("parts");
    let other = parts
        .field("nodes")
        .items()
        .find(|node| {
            node.field("name").text() == "shortcuts-group" && x(node.field("frame")) > x(group)
        })
        .unwrap_or(Js::UNDEFINED);
    let besides = required(other, t("frame"));
    let label = |i| at("label", i);
    let (title, key, plus, single, name) = (label(0)?, label(1)?, label(2)?, label(3)?, label(4)?);
    let first = at("shortcut", 0)?;
    let next = at("shortcut", 2)?;
    let word = required(parts.field("labels").at(n(1.)), t("frame"));
    let section = at("shortcuts-section", 0)?;
    let stack = at("stack", 0)?;
    Ok(Places {
        single,
        room: x(section) - x(stack),
        groups: y(second) - low(group),
        columns: x(besides) - right(group),
        below: y(first) - low(title),
        rows: y(next) - low(first),
        keys: x(plus) - right(key),
        beside: x(name) - right(single),
        padding: x(word) - x(key),
        foot: 2. * (y(key) - y(word)) + key.field("height").n() - word.field("height").n(),
        lead: y(key) - y(first),
    })
}
fn measured(root: Js) -> Js {
    object([("source", t("measured")), ("root", root)])
}
fn section(p: Places) -> Js {
    let style = || object([("alignItems", t("start")), ("gap", n(p.columns))]);
    let root = part("section", style());
    let content = part("content", style());
    content.write("slot", t("content"));
    root.write("parts", list([content]));
    measured(root)
}
fn column(p: Places) -> Js {
    let content = part(
        "content",
        object([("direction", t("column")), ("gap", n(p.groups))]),
    );
    content.write("slot", t("content"));
    measured(object([("name", t("column")), ("parts", list([content]))]))
}
fn group(p: Places) -> Js {
    let root = part(
        "group",
        object([("direction", t("column")), ("color", t("$text"))]),
    );
    let title = object([
        ("name", t("title")),
        ("type", t("bold")),
        (
            "style",
            object([
                ("whiteSpace", t("nowrap")),
                ("paddingBottom", n(p.below - p.rows)),
            ]),
        ),
        ("slot", t("title")),
    ]);
    let content = object([
        ("name", t("content")),
        ("type", t("body")),
        ("style", object([("display", t("table"))])),
        ("slot", t("content")),
    ]);
    root.write("parts", list([title, content]));
    let entry = measured(root);
    entry.write("hands", list([t("number:in-group=1")]));
    entry
}
fn center() -> Js {
    object([("alignItems", t("center"))])
}
fn line(p: &Places, cap: Js, slot: &str) -> Js {
    let plus = object([
        ("name", t("plus")),
        ("only", list([t("!first")])),
        (
            "style",
            object([("opacity", n(0.55)), ("marginEnd", n(p.keys))]),
        ),
        ("text", t("+")),
    ]);
    let style = object([
        ("alignItems", t("center")),
        ("justifyContent", t("center")),
        ("width", p.single.field("width")),
        ("height", p.single.field("height")),
        ("marginTop", n(p.lead)),
        ("paddingBottom", n(p.foot)),
    ]);
    merge(style, cap);
    let border = cap.field("border");
    let padding = p.padding
        - if border == Js::UNDEFINED {
            0.
        } else {
            border.n()
        };
    let word = condition(
        "current:word",
        object([("width", t("auto")), ("paddingX", n(padding))]),
    );
    let key = object([
        ("name", t("key")),
        ("type", t("small")),
        ("style", style),
        ("when", list([word])),
        ("slot", t("item")),
    ]);
    let pair = part("pair", center());
    pair.write(
        "when",
        list([condition("!last", object([("marginEnd", n(p.keys))]))]),
    );
    pair.write("repeat", Js::str(&format!("slot:{slot}")));
    pair.write("parts", list([plus, key]));
    let root = part("line", center());
    root.write("parts", list([pair]));
    root
}
fn label(p: Places, cap: Js) -> Js {
    let root = line(&p, cap, "content");
    root.write("name", t("row"));
    root.write("type", t("body"));
    root.field("style").write("color", t("$text"));
    measured(root)
}
fn row(f: Js, cap: Js) -> Reply {
    let p = places(f)?;
    let image = frame(f, GESTURE, "image", 0)?;
    let words = frame(f, GESTURE, "box", 1)?;
    if x(words) - right(image) != p.beside {
        return Err("a key and a gesture stand apart from their titles by other distances".into());
    }
    let cell = condition(
        GROUP,
        object([
            ("display", t("table-cell")),
            ("verticalAlign", t("middle")),
            ("paddingTop", n(p.rows)),
        ]),
    );
    let side = object([("square", image.field("width"))]);
    let icons = Js::array();
    let icon = part("icon", side.copy());
    icon.field("style").write("fontSize", image.field("width"));
    icon.write("slot", t("icon"));
    icons.set(n(0.), icon);
    for (i, (name, _)) in glyphs::gestures().into_iter().enumerate() {
        icons.set(
            n((i + 1) as f64),
            object([
                ("name", t(name)),
                (
                    "only",
                    list([Js::str(&format!("variant:{name}")), t("!slot:icon")]),
                ),
                ("style", side),
                ("glyph", Js::str(&format!("gesture-{name}"))),
            ]),
        );
    }
    let place = part("place", side);
    place.write("parts", icons);
    let left = |name, only, item| {
        object([
            ("name", t(name)),
            ("only", list([t(only)])),
            ("when", list([cell])),
            ("parts", list([item])),
        ])
    };
    let title = part("title", object([("whiteSpace", t("nowrap"))]));
    title.write("slot", t("title"));
    let subtitle = part(
        "subtitle",
        object([("whiteSpace", t("nowrap")), ("opacity", n(0.55))]),
    );
    subtitle.write("slot", t("subtitle"));
    let lines = part("lines", object([("direction", t("column"))]));
    lines.write(
        "parts",
        list([
            title,
            subtitle,
            object([("name", t("content")), ("slot", t("content"))]),
        ]),
    );
    let text = part("words", object([("paddingStart", n(p.beside))]));
    text.write("when", list([cell]));
    text.write("parts", list([lines]));
    let parts = list([
        left("keys", "!has:gesture", line(&p, cap, "keys")),
        left("picture", "has:gesture", place),
        text,
    ]);
    let root = object([
        ("name", t("row")),
        ("type", t("body")),
        (
            "style",
            object([("alignItems", t("center")), ("color", t("$text"))]),
        ),
        (
            "when",
            list([condition(GROUP, object([("display", t("table-row"))]))]),
        ),
        ("parts", parts),
    ]);
    let gap = object([
        ("if", list([t("has:gesture"), t("!slot:icon")])),
        (
            "what",
            t(
                "The hand that shows a gesture is artwork of the toolkit, which dui does not have; a plain shape of dui stands in for it",
            ),
        ),
    ]);
    Ok(object([
        ("source", t("measured")),
        ("open", list([gap])),
        ("root", root),
    ]))
}
pub(super) fn build_shortcuts_group(f: Js, _gtk: bool) -> Reply {
    places(f).map(group)
}
pub(super) fn build_shortcuts_column(f: Js, _gtk: bool) -> Reply {
    places(f).map(column)
}
pub(super) fn build_shortcuts_section(f: Js, _gtk: bool) -> Reply {
    places(f).map(section)
}
fn has_class(node: Js, name: &str) -> bool {
    node.field("classes")
        .items()
        .any(|class| class.text() == name)
}
fn section_button(f: Js, own: Js) -> Reply {
    let nodes = case(f, t("keyboard-shortcuts-window-sections"))?
        .field("parts")
        .field("nodes");
    let index = nodes
        .items()
        .position(|node| has_class(node, "arrow-button"))
        .unwrap_or_else(|| nodes.items().len().saturating_sub(1));
    let at = |offset: usize| nodes.at(n((index + offset) as f64)).field("frame");
    let (button, label, arrow) = (at(0), at(2), at(3));
    let root = object([
        ("name", t("section")),
        ("only", list([t("slot:section")])),
        ("type", t("bold")),
    ]);
    merge(root, own);
    let border = own.field("style").field("border");
    let padding = x(label)
        - x(button)
        - if border == Js::UNDEFINED {
            0.
        } else {
            border.n()
        };
    let style = object([
        ("alignItems", t("center")),
        ("width", button.field("width")),
        ("height", button.field("height")),
        ("paddingX", n(padding)),
        ("gap", n(x(arrow) - x(label) - label.field("width").n())),
    ]);
    merge(style, own.field("style"));
    root.write("style", style);
    let word = part(
        "word",
        object([
            ("grow", n(1.)),
            ("justifyContent", t("center")),
            ("whiteSpace", t("nowrap")),
        ]),
    );
    word.write("slot", t("section"));
    let arrow = part("arrow", object([("square", n(16.))]));
    arrow.write("glyph", t("down"));
    root.write("parts", list([word, arrow]));
    Ok(root)
}
fn header(f: Js, spec: Js, above: Js, padding: f64) -> Reply {
    let bar = spec.field("bar").copy();
    let parts = Js::array();
    for item in bar.field("parts").items() {
        let updated = item.copy();
        let children = match item.field("name").text().as_str() {
            "start" => list([spec.field("find")]),
            "end" => {
                let controls = spec.field("controls").copy();
                let buttons = Js::array();
                for button in controls.field("parts").items() {
                    if !matches!(button.field("name").text().as_str(), "maximize" | "restore") {
                        push(buttons, button)
                    }
                }
                controls.write("name", t("buttons"));
                controls.write("parts", buttons);
                list([controls])
            }
            _ => {
                let title = item.field("parts").at(n(0.)).copy();
                title.write("only", list([t("!slot:section")]));
                title.write("text", t("Shortcuts"));
                list([title, section_button(f, spec.field("sections"))?])
            }
        };
        updated.write("parts", children);
        push(parts, updated)
    }
    bar.write("name", t("header"));
    let style = bar.field("style").copy();
    style.write("position", t("relative"));
    bar.write("style", style);
    let when = copied(bar.field("when"));
    push(
        when,
        condition(
            "has:solid",
            object([
                ("height", above.field("height")),
                ("paddingTop", n(padding)),
            ]),
        ),
    );
    bar.write("when", when);
    bar.write("parts", parts);
    Ok(bar)
}
fn pages(page: Js, first: Js, second: Js, body: Js) -> Js {
    let style = object([
        ("alignItems", t("center")),
        ("justifyContent", t("center")),
        ("square", first.field("width")),
        ("borderRadius", n(first.field("width").n() / 2.)),
    ]);
    merge(style, page.field("style"));
    let when = list([condition("first", page.field("on"))]);
    for away in page.field("away").items() {
        push(when, away)
    }
    let number = object([
        ("name", t("number")),
        ("type", page.field("type")),
        ("slot", t("item")),
    ]);
    let item = part("page", style);
    item.write("when", when);
    item.write("repeat", t("slot:pages"));
    item.write("parts", list([number]));
    object([
        ("name", t("pages")),
        ("only", list([t("slot:pages")])),
        (
            "style",
            object([
                ("justifyContent", t("center")),
                ("gap", n(x(second) - right(first))),
                ("paddingBottom", n(low(body) - low(first))),
            ]),
        ),
        ("parts", list([item])),
    ])
}
fn window(f: Js, spec: Js) -> Reply {
    let room = places(f)?.room;
    let body = frame(f, PAGES, "stack", 0)?;
    let above = frame(f, PAGES, "headerbar", 0)?;
    let button = frame(f, PAGES, "button", 3)?;
    let center = |rect: Js| y(rect) + rect.field("height").n() / 2.;
    let padding = (2. * (center(button) - center(above))).max(0.);
    let nodes = case(f, t(PAGES))?.field("parts").field("nodes");
    let mut buttons = nodes
        .items()
        .filter(|&node| has_class(node, "text-button"))
        .map(|node| node.field("frame"));
    let frame = transfer(&window_host::frame(f, PAGE, above, spec)?.framed())?;
    let parts = frame.field("parts");
    push(parts, header(f, spec, above, padding)?);
    let content = part("content", object([("grow", n(1.)), ("padding", n(room))]));
    content.write(
        "when",
        list([condition(
            "has:solid",
            object([("paddingStart", n(room + x(body) - x(above)))]),
        )]),
    );
    content.write("slot", t("content"));
    push(parts, content);
    let first = buttons.next().unwrap_or(Js::UNDEFINED);
    let second = buttons.next().unwrap_or(Js::UNDEFINED);
    required(second, t("x"));
    push(parts, pages(spec.field("page"), first, second, body));
    let root = object([("name", t("window")), ("type", t("body"))]);
    merge(root, frame);
    let gap = |what| object([("what", t(what))]);
    let open = list([
        gap("The exact shadow of a window"),
        gap("The outline of the symbolic icon; an equivalent simple shape is drawn"),
    ]);
    Ok(object([
        ("source", t("measured")),
        ("open", open),
        ("root", root),
    ]))
}
fn cap(f: Js, gtk: bool) -> Reply {
    let style = Js::object();
    let (fill, ground, foot, color) = if gtk {
        facts::paint(f, PAGES, "keyLines.0.2", t("$keyLine"), Js::UNDEFINED)?;
        facts::paint(f, PAGES, "keyLines.2.2", t("$keyFoot"), Js::UNDEFINED)?;
        style.write("border", n(1.));
        style.write("borderColor", t("$keyLine"));
        ("$view", Js::UNDEFINED, "keyLines.2.1", "$keyFoot")
    } else {
        (
            "$text/0.1",
            object([("ground", t("$window"))]),
            "keyLines.1.1",
            "#00000010",
        )
    };
    style.write(
        "borderRadius",
        facts::radius(f, t(PAGES), t("keyRadius"), f.field("radiusScale"))?,
    );
    style.write(
        "background",
        facts::paint(f, PAGES, "key", t(fill), ground)?,
    );
    let height = probe(f, PAGES, foot, "light")?.text();
    style.write(
        "boxShadow",
        Js::str(&format!("inset 0px -{height}px 0px 0px {color}")),
    );
    Ok(style)
}
fn keys(f: Js, width: Js, button: Js) -> Reply {
    let gtk = button.yes();
    let search = part("search", object([("square", n(16.))]));
    search.write("glyph", t("search"));
    let spec = if gtk {
        let away =
            |key, color| facts::paint(f, PAGES, key, t(color), object([("inactive", n(1.))]));
        let off = boxes::flat(away("pageOff", "$window")?);
        merge(
            off,
            object([
                ("borderColor", t("$dimLine")),
                ("boxShadow", t("none")),
                ("color", t("$dimText")),
            ]),
        );
        let first = object([
            ("if", list([t("inactive"), t("first")])),
            (
                "style",
                object([("background", away("pageOn", "$onInactive")?)]),
            ),
        ]);
        let dimmed = list([condition("inactive", off), first]);
        let spec = bars::window_parts(f, true)?;
        let find = button.field("style").copy();
        merge(
            find,
            object([("minWidth", n(0.)), ("width", width), ("paddingX", n(0.))]),
        );
        spec.write(
            "find",
            object([
                ("name", t("find")),
                ("style", find),
                ("when", inactive(button)),
                ("parts", list([search])),
            ]),
        );
        let raised = |sections: bool| -> Reply {
            let style = object([("border", n(1.))]);
            if sections {
                style.write(
                    "borderRadius",
                    facts::radius(f, t("menu-button"), t("radius"), f.field("radiusScale"))?,
                )
            }
            style.write("borderColor", t("$line"));
            style.write("boxShadow", t("0px 1px 0px 0px #00000011"));
            merge(style, boxes::graded("raised"));
            Ok(style)
        };
        spec.write(
            "sections",
            object([
                ("type", t("body")),
                ("style", raised(true)?),
                ("when", inactive(button)),
            ]),
        );
        let on = boxes::flat(t("$on"));
        on.write("boxShadow", t("none"));
        spec.write(
            "page",
            object([
                ("type", t("body")),
                ("style", raised(false)?),
                ("on", on),
                ("away", dimmed),
            ]),
        );
        spec
    } else {
        let spec = bars::window_parts(f, false)?;
        let find = part(
            "find",
            object([
                ("alignItems", t("center")),
                ("justifyContent", t("center")),
                ("square", width),
            ]),
        );
        find.write("parts", list([search]));
        spec.write("find", find);
        let style = |key, token| {
            facts::paint(f, PAGES, key, t(token), object([("ground", t("$window"))]))
                .map(|bg| object([("background", bg)]))
        };
        spec.write(
            "page",
            object([
                ("type", t("bold")),
                ("style", style("pageOff", "$text/0.1")?),
                ("on", style("pageOn", "$text/0.3")?),
            ]),
        );
        spec
    };
    window(f, spec)
}
pub(super) fn build_shortcut_label(f: Js, gtk: bool) -> Reply {
    cap(f, gtk).and_then(|cap| places(f).map(|p| label(p, cap)))
}
pub(super) fn build_shortcuts_row(f: Js, gtk: bool) -> Reply {
    cap(f, gtk).and_then(|cap| row(f, cap))
}
fn shortcut_window(f: Js, gtk: bool) -> Reply {
    let width = frame(f, PAGES, "button", 3)?.field("width");
    let plain = if gtk {
        buttons::button(f, true, "icon-button")?.field("root")
    } else {
        Js::UNDEFINED
    };
    keys(f, width, plain)
}
pub(super) fn build_shortcuts_window(f: Js, gtk: bool) -> Reply {
    shortcut_window(f, gtk)
}
