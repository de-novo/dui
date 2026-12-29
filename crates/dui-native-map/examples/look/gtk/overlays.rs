//! Popovers, menu rows, bars and message dialogs.
use super::*;
use crate::gtk::shadow;
use parts::*;
const NONE: Js = Js::UNDEFINED;
const ALERT: &str = "alert-dialog-info";
const MENU: &str = "menu";
const BAR: &str = "menu-bar";
fn size(f: Js, id: &'static str) -> Reply {
    Ok(case(f, t(id))?.field("geometry").field("frame"))
}
fn label(f: Js, id: &'static str, index: f64) -> Reply {
    required(
        case(f, t(id))?.field("parts").field("labels").at(n(index)),
        t("frame"),
    )
}
fn column() -> Js {
    object([("direction", t("column"))])
}
fn content() -> Js {
    object([
        ("name", t("content")),
        ("type", t("body")),
        ("style", column()),
        ("slot", t("content")),
    ])
}
fn popup(f: Js, id: &'static str, gtk: bool) -> Reply {
    let paint = |key, color| facts::paint(f, id, key, t(color), NONE);
    if gtk {
        paint("column.edge.0", "$popoverLine")?;
        paint("column.below", "#0000004c")?;
        let radius = facts::radius(f, t(id), t("radius"), f.field("radiusScale"))?;
        let fill = object([("kind", t("solid")), ("color", paint("fill", "$popover")?)]);
        let layer = object([("paint", fill), ("clip", t("paddingBox"))]);
        let layers = object([("kind", t("fillLayers")), ("layers", list([layer]))]);
        Ok(object([
            ("direction", t("column")),
            ("border", n(1.)),
            ("borderColor", t("$popoverLine")),
            ("borderRadius", radius),
            ("fillLayers", layers),
            ("boxShadow", t("0px 1px 0px 0px #0000004c")),
            ("color", t("$text")),
        ]))
    } else {
        let area = size(f, id)?;
        let samples = probe(f, id, "shadow", "light")?;
        let side = |side| -> Result<Vec<f64>, String> {
            let values = samples.field(side);
            required(values, t("filter"))?;
            Ok(values.items().map(Js::n).collect())
        };
        let sides = [side("above")?, side("beside")?, side("below")?];
        shadow::check(id, area.field("width").n(), area.field("height").n(), sides)?;
        Ok(object([
            ("direction", t("column")),
            (
                "borderRadius",
                n(crate::nearest(probe(f, id, "radius", "light")?.n())),
            ),
            ("background", paint("fill", "$popover")?),
            ("color", t("$text")),
            ("boxShadow", Js::str(&shadow::style())),
        ]))
    }
}
fn popover(f: Js, gtk: bool) -> Reply {
    let style = popup(f, "popover", gtk)?;
    style.write("padding", n(x(label(f, "popover", 0.)?) - f64::from(gtk)));
    let root = part("popover", style);
    root.write("parts", list([content()]));
    Ok(measured(
        root,
        list([t("The arrow that points at the widget")]),
    ))
}
fn menu(f: Js, gtk: bool) -> Reply {
    let area = size(f, MENU)?;
    let item = frame(f, MENU, "modelbutton", 0)?;
    let style = popup(f, MENU, gtk)?;
    let edge = f64::from(gtk);
    style.write("padding", n(x(item) - edge));
    style.write("minWidth", area.field("width"));
    let id = "menu-completion";
    let completion = object([
        ("padding", n(x(frame(f, id, "treeview", 0)?) - edge)),
        ("minWidth", n(0.)),
        ("minHeight", size(f, id)?.field("height")),
        ("color", t(if gtk { "$viewText" } else { "$text" })),
    ]);
    let root = part("menu", style);
    let state = "variant:completion";
    root.write("when", list([condition(state, completion)]));
    let items = part("items", column());
    items.write(
        "when",
        list([condition(
            state,
            object([("grow", n(1.)), ("background", t("$view"))]),
        )]),
    );
    items.write("slot", t("content"));
    root.write("parts", list([items]));
    let out = measured(root, Js::array());
    out.write("plain", list([t("combo")]));
    Ok(out)
}
fn menu_item(f: Js, gtk: bool) -> Reply {
    let item = frame(f, MENU, "modelbutton", 0)?;
    let word = label(f, MENU, 0.)?;
    let id = "menu-pointed-hovered";
    let radius = facts::radius(f, t(id), t("itemRadius"), f.field("radiusScale"))?;
    let style = object([
        ("alignItems", t("center")),
        ("minHeight", item.field("height")),
        ("width", t("fill")),
        ("paddingX", n(x(word) - x(item))),
        ("gap", n(8.)),
        ("borderRadius", radius),
    ]);
    let hover = if gtk {
        t("$sidebarSelected")
    } else {
        facts::paint(
            f,
            id,
            "hovered",
            t("$text/0.1"),
            object([("ground", t("$popover"))]),
        )?
    };
    let combo = frame(f, "menu-combo", "modelbutton", 0)?;
    let cell = frame(f, "menu-combo", "cellview", 0)?;
    let rules = list([
        condition("hovered", object([("background", hover)])),
        condition(
            "has:cell",
            object([("paddingStart", n(x(cell) - x(combo) + 2.))]),
        ),
    ]);
    let disabled = if gtk {
        push(
            rules,
            object([
                ("if", list([t("has:cell"), t("hovered")])),
                ("style", object([("color", t("$viewText"))])),
            ]),
        );
        object([(
            "color",
            facts::ink(f, t(MENU), t("label"), t("$dimText"), n(1.), n(0.))?,
        )])
    } else {
        object([("opacity", n(0.5))])
    };
    push(rules, condition("disabled", disabled));
    let square = object([("square", n(16.))]);
    let checked = list([t("checked")]);
    let mark = object([
        ("name", t("mark")),
        ("style", square),
        ("glyph", t("itemCheck")),
        ("only", checked),
    ]);
    let slot = |name, style| object([("name", t(name)), ("style", style), ("slot", t(name))]);
    let text = object([("whiteSpace", t("nowrap")), ("grow", n(1.))]);
    let shortcut = slot(
        "shortcut",
        object([("opacity", n(0.55)), ("paddingStart", n(8.))]),
    );
    let children = list([
        mark,
        slot("icon", square),
        slot("label", text),
        slot("content", text),
        shortcut,
    ]);
    let gap = object([
        ("if", checked),
        (
            "what",
            t("The outline of the symbolic icon; an equivalent simple shape is drawn"),
        ),
    ]);
    Ok(measured(
        object([
            ("name", t("item")),
            ("type", t("body")),
            ("style", style),
            ("when", rules),
            ("parts", children),
        ]),
        list([gap]),
    ))
}
fn separator(f: Js, gtk: bool) -> Reply {
    let line = frame(f, MENU, "separator", 0)?;
    let above = frame(f, MENU, "modelbutton", 1)?;
    let color = if gtk {
        t("$menuDivider")
    } else {
        facts::paint(
            f,
            MENU,
            "separator",
            t("$border"),
            object([("ground", t("$popover"))]),
        )?
    };
    let style = object([
        ("height", line.field("height")),
        ("width", t("fill")),
        ("marginY", n(y(line) - y(above) - above.field("height").n())),
        ("background", color),
    ]);
    Ok(measured(part("line", style), Js::array()))
}
fn bar(f: Js, gtk: bool) -> Reply {
    let style = object([("alignItems", t("center"))]);
    if gtk {
        let edge = facts::paint(f, BAR, "edge", t("#00000019"), NONE)?;
        style.write("height", size(f, BAR)?.field("height"));
        style.write(
            "boxShadow",
            Js::str(&format!("inset 0px -1px 0px 0px {}", edge.text())),
        )
    } else {
        style.write("minHeight", size(f, BAR)?.field("height"));
        style.write("borderBottom", n(1.));
        style.write(
            "borderBottomColor",
            facts::paint(f, BAR, "line", t("$border"), NONE)?,
        )
    }
    style.write("color", t("$text"));
    let child = object([
        ("name", t("item")),
        ("repeat", t("slot:content")),
        ("slot", t("item")),
    ]);
    Ok(measured(
        object([
            ("name", t("bar")),
            ("type", t("body")),
            ("style", style),
            ("parts", list([child])),
        ]),
        Js::array(),
    ))
}
fn bar_item(f: Js) -> Reply {
    let item = frame(f, BAR, "item", 0)?;
    let word = label(f, BAR, 0.)?;
    let style = object([
        ("alignItems", t("center")),
        ("justifyContent", t("center")),
        ("height", item.field("height")),
        ("paddingX", n(x(word) - x(item))),
        (
            "color",
            facts::ink(f, t(BAR), t("label"), t("$text"), n(0.), n(0.))?,
        ),
    ]);
    let text = |name| {
        object([
            ("name", t(name)),
            ("style", object([("whiteSpace", t("nowrap"))])),
            ("slot", t(name)),
        ])
    };
    Ok(measured(
        object([
            ("name", t("item")),
            ("type", t("body")),
            ("style", style),
            ("parts", list([text("label"), text("content")])),
        ]),
        Js::array(),
    ))
}
fn alert(f: Js) -> Reply {
    let area = size(f, ALERT)?;
    let words = frame(f, ALERT, "box", 3)?;
    let title = label(f, ALERT, 0.)?;
    let detail = label(f, ALERT, 1.)?;
    let first = frame(f, ALERT, "button", 0)?;
    let second = frame(f, ALERT, "button", 1)?;
    let style = object([
        ("direction", t("column")),
        (
            "background",
            facts::paint(f, ALERT, "fill", t("$dialog"), NONE)?,
        ),
        ("color", t("$text")),
        ("overflow", t("hidden")),
    ]);
    let texts = part(
        "texts",
        object([
            ("direction", t("column")),
            ("alignItems", t("center")),
            ("paddingX", words.field("x")),
            (
                "paddingBottom",
                n(words.field("height").n() - y(detail) - detail.field("height").n()),
            ),
            ("gap", n(y(detail) - y(title) - title.field("height").n())),
            ("textAlign", t("center")),
        ]),
    );
    let heading = object([
        ("name", t("title")),
        ("type", t("heading")),
        ("style", object([("minHeight", title.field("height"))])),
        ("slot", t("title")),
    ]);
    let text = object([
        ("name", t("text")),
        ("type", t("body")),
        ("slot", t("text")),
    ]);
    texts.write("parts", list([heading, text, content()]));
    let padding = list([
        n(y(first) - words.field("height").n()),
        first.field("x"),
        n(area.field("height").n() - y(first) - first.field("height").n()),
        first.field("x"),
    ]);
    let action = part(
        "action",
        object([
            ("grow", n(1.)),
            ("flexBasis", n(0.)),
            ("direction", t("column")),
        ]),
    );
    action.write("repeat", t("slot:actions"));
    action.write("slot", t("item"));
    action.write("stretch", Js::TRUE);
    let spacing = object([
        ("padding", padding),
        ("gap", n(x(second) - x(first) - first.field("width").n())),
    ]);
    let actions = object([
        ("name", t("actions")),
        ("only", list([t("slot:actions")])),
        ("style", spacing),
        ("parts", list([action])),
    ]);
    let root = part("dialog", style);
    root.write("parts", list([texts, actions]));
    let out = measured(
        root,
        list([t("The window around the dialog and its shadow")]),
    );
    out.write(
        "plain",
        list(["info", "warning", "question", "error", "other"].map(t)),
    );
    Ok(out)
}
pub(super) fn action(f: Js, button: Js) -> Reply {
    let out = Js::object();
    for key in button.keys() {
        if key.text() != "root" {
            out.set(key, button.at(key))
        }
    }
    let root = button.field("root").copy();
    let style = root.field("style").copy();
    style.write(
        "background",
        facts::paint(
            f,
            ALERT,
            "action",
            t("$text/0.1"),
            object([("ground", t("$dialog"))]),
        )?,
    );
    root.write("style", style);
    out.write("root", root);
    Ok(out)
}
pub(super) fn build_menu(f: Js, gtk: bool) -> Reply {
    menu(f, gtk)
}
pub(super) fn build_menu_bar(f: Js, gtk: bool) -> Reply {
    bar(f, gtk)
}
pub(super) fn build_menu_item(f: Js, gtk: bool) -> Reply {
    menu_item(f, gtk)
}
pub(super) fn build_menu_separator(f: Js, gtk: bool) -> Reply {
    separator(f, gtk)
}
pub(super) fn build_popover(f: Js, gtk: bool) -> Reply {
    popover(f, gtk)
}
pub(super) fn build_menu_bar_item(f: Js, _gtk: bool) -> Reply {
    bar_item(f)
}
pub(super) fn build_alert_dialog(f: Js, _gtk: bool) -> Reply {
    alert(f)
}
