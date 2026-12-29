//! Headers, tree rows, sorting marks and grid cells shared by both GTK themes.
use super::*;
use parts::*;
const ICONS: &str = "variant:icons";
const VIEW: &str = "grid-list-view";
const TEXT: &str = "grid-list-icons-text";
fn label(f: Js, id: &'static str) -> Reply {
    let first = case(f, t(id))?.field("parts").field("labels").at(n(0.));
    required(first, t("frame"))
}
fn section(f: Js, spec: Js) -> Reply {
    let id = "list-view-sections";
    let header = frame(f, id, "header", 0)?;
    let title = label(f, id)?;
    let color = spec.field("ink");
    let color = if color == Js::UNDEFINED {
        t("$text")
    } else {
        color
    };
    let ink = facts::ink(f, t(id), t("label"), color, n(0.), Js::FALSE)?;
    let room = object([
        ("paddingX", title.field("x")),
        ("paddingTop", title.field("y")),
        (
            "paddingBottom",
            n(header.field("height").n() - y(title) - title.field("height").n()),
        ),
    ]);
    let inside = list([object([
        ("name", t("content")),
        ("style", object([("grow", n(1.))])),
        ("slot", t("content")),
    ])]);
    let item = |name, only, style| {
        merge(style, room);
        object([
            ("name", t(name)),
            ("only", list([t(only)])),
            ("style", style),
            ("parts", inside),
        ])
    };
    let plain = item("title", "!variant:table", object([("grow", n(1.))]));
    let across = item(
        "across",
        "variant:table",
        object([("display", t("table-cell")), ("columnSpan", t("all"))]),
    );
    let kind = spec.field("type");
    let root = object([
        ("name", t("header")),
        (
            "type",
            if kind == Js::UNDEFINED {
                t("bold")
            } else {
                kind
            },
        ),
        ("style", object([("width", t("fill")), ("color", ink)])),
        (
            "when",
            list([condition(
                "variant:table",
                object([("display", t("table-row"))]),
            )]),
        ),
        ("parts", list([plain, across])),
    ]);
    Ok(object([("source", t("measured")), ("root", root)]))
}
fn mark(name: Js, glyph: &'static str, more: Js, only: Js) -> Js {
    let style = object([("square", n(16.))]);
    merge(style, more);
    object([
        ("name", name),
        ("style", style),
        ("glyph", t(glyph)),
        ("only", only),
    ])
}
fn tree(f: Js, ink: Js) -> Reply {
    let id = "list-view-tree";
    let arrow = frame(f, id, "expander", 0)?;
    let step = frame(f, id, "indent", 0)?;
    let gap = x(frame(f, id, "label", 0)?) - x(arrow) - arrow.field("width").n();
    let color = facts::paint(f, id, "arrow.color", ink, object([("ground", t("$view"))]))?;
    let chevron = |name, glyph, condition| {
        mark(
            t(name),
            glyph,
            object([("color", color)]),
            list([t("has:children"), t(condition)]),
        )
    };
    let width = object([
        ("times", t("depth")),
        ("by", n(step.field("width").n() + gap)),
        ("plus", n(-gap)),
    ]);
    let indent = object([
        ("name", t("indent")),
        ("only", list([t("has:depth")])),
        ("style", object([("shrink", n(0.)), ("width", width)])),
    ]);
    let leaf = object([
        ("name", t("leaf")),
        ("only", list([t("!has:children"), t("!has:bare")])),
        (
            "style",
            object([("shrink", n(0.)), ("width", step.field("width"))]),
        ),
    ]);
    let content = object([
        ("name", t("content")),
        ("style", object([("grow", n(1.)), ("minWidth", n(0.))])),
        ("slot", t("content")),
    ]);
    let parts = list([
        indent,
        chevron("open", "down", "expanded"),
        chevron("closed", "right", "!expanded"),
        leaf,
        content,
    ]);
    let root = object([
        ("name", t("row")),
        ("type", t("body")),
        (
            "style",
            object([
                ("alignItems", t("center")),
                ("width", t("fill")),
                ("gap", n(gap)),
            ]),
        ),
        ("parts", parts),
    ]);
    Ok(object([("source", t("measured")), ("root", root)]))
}
pub(super) fn sort(f: Js, colors: Js) -> Reply {
    let id = "table-sorted-ascending";
    let title = label(f, id)?;
    let place = frame(f, id, "sort-indicator", 0)?;
    let head = frame(f, id, "header", 0)?;
    let plain = label(f, "table")?;
    let height = head.field("height").n();
    let below = height - 2. * y(plain) - plain.field("height").n();
    let width = place.field("width");
    let top = y(place) + (place.field("height").n() - width.n()) / 2.;
    let apart = object([
        ("shrink", n(0.)),
        (
            "marginStart",
            n(x(place) - x(title) - title.field("width").n()),
        ),
    ]);
    let style = Js::object();
    merge(style, colors);
    merge(style, apart);
    style.write("marginTop", n(2. * top + width.n() - (height - below)));
    let sorted = |order: &str, glyph| {
        mark(
            Js::str(&format!("sorted-{order}")),
            glyph,
            style,
            list([t("variant:header"), Js::str(&format!("current:{order}"))]),
        )
    };
    apart.write("width", width);
    let only = list([
        t("variant:header"),
        t("current:sortable"),
        t("!current:ascending"),
        t("!current:descending"),
    ]);
    Ok(list([
        sorted("ascending", "up"),
        sorted("descending", "down"),
        object([("name", t("sorted-room")), ("only", only), ("style", apart)]),
    ]))
}
fn grid(f: Js, more: Js) -> Reply {
    let first = probe(f, TEXT, "cell", "light")?;
    let below = frame(f, VIEW, "child", 2)?;
    let height = frame(f, VIEW, "child", 0)?.field("height").n();
    let room = crate::gtk::grid_gap(
        x(first),
        y(first),
        first.field("width").n(),
        y(below),
        height,
    )?;
    let style = object([("width", t("fill"))]);
    merge(style, more);
    let item = part("items", object([("wrap", t("wrap")), ("width", t("fill"))]));
    item.write(
        "when",
        list([condition(
            ICONS,
            object([
                ("padding", first.field("y")),
                ("gap", n(room)),
                ("alignContent", t("start")),
            ]),
        )]),
    );
    item.write("slot", t("content"));
    let root = object([
        ("name", t("list")),
        ("style", style),
        ("parts", list([item])),
    ]);
    let gap = object([
        ("if", list([t(ICONS)])),
        (
            "what",
            t("A number of columns that the app sets below the one that fits"),
        ),
    ]);
    Ok(object([
        ("source", t("measured")),
        ("open", list([gap])),
        ("root", root),
    ]))
}
fn cell(f: Js, chosen: Js, scale: Js) -> Reply {
    let cell = frame(f, VIEW, "child", 0)?;
    let label = label(f, VIEW)?;
    if cell.field("height").n() != label.field("height").n() + 2. * y(label) {
        return Err("a cell of a grid has more room below its text than above it".into());
    }
    let plain = probe(f, TEXT, "cell", "light")?;
    let framed = probe(f, "grid-list-icons", "cell", "light")?;
    let padding = (plain.field("height").n() - label.field("height").n()) / 2.;
    let picture = case(f, t("grid-list-icons"))?
        .field("content")
        .at(n(0.))
        .field("numbers")
        .field("picture");
    if framed.field("height").n() != plain.field("height").n() + picture.n() {
        return Err("an icon view leaves room between a picture and its text".into());
    }
    let radius = |id| facts::radius(f, t(id), t("radius"), scale);
    let icons = object([
        ("direction", t("column")),
        ("alignItems", t("center")),
        ("width", plain.field("width")),
        ("padding", n(padding - 2.)),
        ("borderRadius", radius(TEXT)?),
    ]);
    let style = object([
        ("alignItems", t("center")),
        ("padding", label.field("x")),
        ("borderRadius", radius(VIEW)?),
    ]);
    let share = object([("times", t("share")), ("percent", n(100.))]);
    let when = list([
        condition("has:share", object([("width", share)])),
        condition(ICONS, icons),
        condition("selected", chosen),
    ]);
    let icon = object([
        ("name", t("icon")),
        ("style", object([("square", n(16.))])),
        ("slot", t("icon")),
    ]);
    let image = object([
        ("name", t("picture")),
        ("only", list([t(ICONS), t("slot:icon")])),
        (
            "style",
            object([
                ("shrink", n(0.)),
                ("alignItems", t("center")),
                ("justifyContent", t("center")),
                ("minHeight", n(16.)),
            ]),
        ),
        (
            "when",
            list([condition(
                "has:picture",
                object([("height", object([("times", t("picture")), ("by", n(1.))]))]),
            )]),
        ),
        ("parts", list([icon])),
    ]);
    let title = object([
        ("name", t("title")),
        ("only", list([t(ICONS)])),
        (
            "style",
            object([
                ("width", t("fill")),
                ("minWidth", n(0.)),
                ("justifyContent", t("center")),
                ("textAlign", t("center")),
                ("paddingY", n(2.)),
            ]),
        ),
        ("slot", t("title")),
    ]);
    let content = object([
        ("name", t("content")),
        ("only", list([t("!variant:icons")])),
        (
            "style",
            object([
                ("direction", t("column")),
                ("grow", n(1.)),
                ("minWidth", n(0.)),
            ]),
        ),
        ("slot", t("content")),
    ]);
    let root = object([
        ("name", t("cell")),
        ("type", t("body")),
        ("style", style),
        ("when", when),
        ("parts", list([image, title, content])),
    ]);
    let gap = object([
        ("if", list([t(ICONS), t("slot:icon"), t("!has:picture")])),
        (
            "what",
            t("The height of the picture, which the cell keeps free"),
        ),
    ]);
    Ok(object([
        ("source", t("measured")),
        ("open", list([gap])),
        ("root", root),
    ]))
}
pub(super) fn build_section_title(f: Js, gtk: bool) -> Reply {
    let spec = if gtk {
        object([("type", t("body")), ("ink", t("$viewText"))])
    } else {
        Js::UNDEFINED
    };
    section(f, spec)
}
pub(super) fn build_tree_expander(f: Js, gtk: bool) -> Reply {
    let ink = t(if gtk { "$viewText" } else { "$text" });
    tree(f, ink)
}
fn grid_style(f: Js, gtk: bool, selected: bool) -> Reply {
    let (key, token, ground) = match (selected, gtk) {
        (false, _) => ("view", "$view", Js::UNDEFINED),
        (true, true) => ("chosen", "$accent", Js::UNDEFINED),
        (true, false) => ("chosen", "$accent/0.25", object([("ground", t("$view"))])),
    };
    let style = object([("background", facts::paint(f, VIEW, key, t(token), ground)?)]);
    if !selected || gtk {
        let (ink, index) = if selected {
            ("$onAccent", 1.)
        } else if gtk {
            ("$viewText", 0.)
        } else {
            ("$text", 0.)
        };
        style.write(
            "color",
            facts::ink(f, t(VIEW), t("label"), t(ink), n(index), n(0.))?,
        )
    }
    Ok(style)
}
pub(super) fn build_grid(f: Js, gtk: bool) -> Reply {
    grid_style(f, gtk, false).and_then(|style| grid(f, style))
}
pub(super) fn build_grid_cell(f: Js, gtk: bool) -> Reply {
    grid_style(f, gtk, true).and_then(|style| cell(f, style, f.field("radiusScale")))
}
