//! Lists, column views and trees share a palette but differ in selection
//! order, row separators, and how their headers divide the available width.
use super::*;
use parts::*;
const TREE: &str = "variant:tree-header";
const HEADER: &str = "variant:header";
const HEAD: &str = "variant:header|tree-header";
const BODY: &str = "!variant:header|tree-header";
const VIEW: &str = "$view";
const EMPTY: Js = Js::UNDEFINED;
fn ground() -> Js {
    object([("ground", t(VIEW))])
}
fn away() -> Js {
    object([("inactive", n(1.))])
}
fn bg(color: Js) -> Js {
    object([("background", color)])
}
fn ink(f: Js, id: &'static str, color: &'static str, index: f64) -> Reply {
    facts::ink(f, t(id), t("label"), t(color), n(index), n(0.))
}
fn label(f: Js, id: &'static str, i: f64) -> Reply {
    let labels = case(f, t(id))?.field("parts").field("labels");
    Ok(required(labels.at(n(i)), t("frame")))
}
fn rule(states: Js, style: Js) -> Js {
    object([("if", states), ("style", style)])
}
fn column() -> Js {
    object([("direction", t("column"))])
}
fn slot(name: &'static str, style: Js) -> Js {
    let p = object([("name", t(name))]);
    if style.yes() {
        p.write("style", style)
    }
    p.write("slot", t(name));
    p
}
fn container(f: Js, gtk: bool, id: &'static str) -> Reply {
    let is_list = id == "list";
    let inactive = is_list && gtk;
    if inactive {
        facts::paint(f, id, "view", t("$viewInactive"), away())?;
    }
    let view = facts::paint(f, id, "view", t(VIEW), EMPTY)?;
    let color = if gtk {
        t("$viewText")
    } else if is_list {
        ink(f, id, "$text", 0.)?
    } else {
        t("$text")
    };
    let root = part(
        if is_list { "list" } else { "table" },
        object([
            ("direction", t("column")),
            ("width", t("fill")),
            ("background", view),
            ("color", color),
        ]),
    );
    if inactive {
        root.write(
            "when",
            list([condition("inactive", bg(t("$viewInactive")))]),
        )
    }
    let content = if id == "table" {
        object([
            ("display", t("table")),
            ("tableLayout", t("grow")),
            ("width", t("fill")),
        ])
    } else {
        column()
    };
    let child = part(if is_list { "items" } else { "content" }, content);
    child.write("slot", t("content"));
    root.write("parts", list([child]));
    let out = measured(root, Js::array());
    if is_list {
        out.write("hands", list([t("number:lines")]))
    } else if !gtk || id == "table" {
        out.write(
            "hands",
            list([t("number:row-lines"), t("number:column-lines")]),
        )
    }
    Ok(out)
}
fn colors(f: Js, gtk: bool) -> Reply {
    let fill = |id, color, options| facts::paint(f, id, "fill", t(color), options).map(bg);
    let hover = fill(
        "list-row-hovered",
        if gtk { "$viewText/0.04" } else { "$text/0.04" },
        ground(),
    )?;
    let selected = if gtk {
        let s = fill("list-row-selected", "$accent", EMPTY)?;
        s.write("color", ink(f, "list-row-selected", "$onAccent", 0.)?);
        s
    } else {
        fill("list-row-selected", "$accent/0.25", ground())?
    };
    let both = if gtk {
        fill("list-row-selected-hovered", "$text/0.1 over $accent", EMPTY)?
    } else {
        fill("list-row-selected-hovered", "$accent/0.32", ground())?
    };
    Ok(list([
        condition("hovered", hover),
        condition("selected", selected),
        rule(list([t("selected"), t("hovered")]), both),
    ]))
}
fn list_row(f: Js, gtk: bool) -> Reply {
    let padding = label(f, "list-row", 0.)?.field("x");
    let color = if gtk {
        ink(f, "list-row", "$viewText", 0.)?
    } else {
        t("$text")
    };
    let style = object([
        ("alignItems", t("center")),
        ("width", t("fill")),
        ("padding", padding),
        ("gap", n(6.)),
        ("color", color),
    ]);
    let rules = colors(f, gtk)?;
    let texts = part(
        "texts",
        object([
            ("direction", t("column")),
            ("grow", n(1.)),
            ("shrink", n(1.)),
        ]),
    );
    if gtk {
        let view = list([t("variant:view"), t("selected")]);
        let selected = bg(t("$tableSelected"));
        selected.write("color", ink(f, "list-view", "$onAccent", 1.)?);
        push(rules, rule(view, selected));
        for (state, background) in [
            ("inactive", "$tableSelectedInactive"),
            ("focused", "$accent"),
        ] {
            let terms = copied(view);
            push(terms, t(state));
            push(rules, rule(terms, bg(t(background))))
        }
        push(
            rules,
            condition(
                "disabled",
                object([("color", ink(f, "list-row-disabled", "$dimText", 0.)?)]),
            ),
        )
    } else {
        texts.write(
            "when",
            list([condition("disabled", object([("opacity", n(0.5))]))]),
        )
    }
    push(
        rules,
        condition("has:lines", object([("marginBottom", n(1.))])),
    );
    let line = part(
        "row-line",
        object([
            ("position", t("absolute")),
            ("left", n(0.)),
            ("right", n(0.)),
            ("height", n(1.)),
            (
                "background",
                t(if gtk {
                    "$headLine"
                } else {
                    "$border over $view"
                }),
            ),
            ("bottom", n(-1.)),
        ]),
    );
    line.write("only", list([t("has:lines")]));
    texts.write(
        "parts",
        list([
            slot("title", EMPTY),
            slot("content", column()),
            slot("supporting-text", object([("opacity", n(0.55))])),
        ]),
    );
    let children = list([line, slot("leading", EMPTY), texts, slot("trailing", EMPTY)]);
    Ok(measured(
        object([
            ("name", t("row")),
            ("type", t("body")),
            ("style", style),
            ("when", rules),
            ("parts", children),
        ]),
        Js::array(),
    ))
}
struct TreeHead {
    height: Js,
    padding: f64,
    apart: f64,
    below: f64,
    line: Js,
}
fn tree_head(f: Js) -> Result<TreeHead, String> {
    let first = frame(f, "tree", "button", 1)?;
    let next = frame(f, "tree", "button", 0)?;
    let title = label(f, "tree", 1.)?;
    let beside = label(f, "tree", 0.)?;
    let padding = x(title) - x(first);
    let apart = x(beside) - x(next) - padding;
    let color = facts::paint(f, "tree", "headerLine", t("$border"), ground())?;
    let line = divider("edge", list([t(TREE)]), color, false, false);
    line.write(
        "when",
        list([condition("!first", object([("left", n(apart))]))]),
    );
    Ok(TreeHead {
        height: first.field("height"),
        padding,
        apart,
        below: first.field("height").n() - 2. * y(title) - title.field("height").n(),
        line,
    })
}
fn tree_item(f: Js, gtk: bool) -> Reply {
    let padding = if gtk {
        facts::paint(f, "tree", "arrow.color", t("$viewText/0.7"), ground())?;
        4.
    } else {
        tree_head(f)?.padding
    };
    let rows = colors(f, gtk)?;
    let plain = probe(f, "tree", "numbers", "light")?;
    let moved = probe(f, "tree-expander-second", "numbers", "light")?;
    let arrow = probe(f, "tree", "arrow", "light")?;
    let shown = probe(f, "drop-down-list", "arrow", "light")?;
    let picture = frame(f, "drop-down-list", "arrow", 0)?;
    let lower =
        y(shown) + shown.field("height").n() / 2. - y(picture) - picture.field("height").n() / 2.;
    let height = required(plain.at(n(1.)), t("y")).n() - required(plain.at(n(0.)), t("y")).n();
    let middle = y(arrow) + arrow.field("height").n() / 2.
        - frame(f, "tree", "button", 0)?.field("height").n();
    let start = x(arrow) + arrow.field("width").n() / 2. - 8. - padding;
    let top = middle - lower - 8.;
    let width = required(moved.at(n(0.)), t("x")).n() + moved.at(n(0.)).field("width").n()
        - x(plain.at(n(0.)))
        - plain.at(n(0.)).field("width").n();
    let shift = required(moved.at(n(1.)), t("x")).n() - x(plain.at(n(1.)));
    let (width, indent) = crate::gtk::tree_offsets(width, shift);
    let chevron = |name, glyph, only| {
        let style = object([
            ("square", n(16.)),
            ("position", t("absolute")),
            ("left", n(start)),
            ("top", n(top)),
            ("opacity", n(if gtk { 0.7 } else { 0.5 })),
        ]);
        object([
            ("name", t(name)),
            ("style", style),
            ("glyph", t(glyph)),
            ("only", only),
        ])
    };
    let arrows = list([
        chevron("open", "down", list([t("expanded")])),
        chevron("closed", "right", list([t("!expanded"), t("has:children")])),
    ]);
    let place = part(
        "place",
        object([
            ("width", n(width)),
            ("height", n(height)),
            (
                "marginStart",
                object([("times", t("depth")), ("by", n(indent))]),
            ),
        ]),
    );
    place.write("parts", arrows);
    place.write(
        "when",
        list([condition(
            "has:flat",
            object([("width", n(0.)), ("height", n(0.))]),
        )]),
    );
    let base = object([
        ("alignItems", t("center")),
        ("minWidth", n(0.)),
        ("paddingX", n(padding)),
    ]);
    let text = |name| slot(name, object([("whiteSpace", t("nowrap"))]));
    let icon = slot(
        "icon",
        object([
            ("square", n(16.)),
            ("marginStart", n(-2.)),
            ("marginEnd", n(2.)),
        ]),
    );
    let alone = object([
        ("name", t("alone")),
        ("only", list([t("!slot:cells")])),
        ("style", base),
        ("parts", list([place, icon, text("label"), text("title")])),
    ]);
    push(rows, condition("has:flat", object([("minHeight", n(0.))])));
    let row = object([
        ("name", t("row")),
        ("type", t("body")),
        (
            "style",
            object([("minHeight", n(height)), ("width", t("fill"))]),
        ),
        ("when", rows),
        ("parts", list([tree_cell(base, place, height), alone])),
    ]);
    let nested = list([
        condition("!expanded", object([("display", t("none"))])),
        condition("!slot:cells", object([("paddingStart", n(indent))])),
    ]);
    let content = object([
        ("name", t("content")),
        ("type", t("body")),
        ("style", column()),
        ("when", nested),
        ("slot", t("content")),
    ]);
    let root = part(
        "item",
        object([("direction", t("column")), ("width", t("fill"))]),
    );
    root.write("parts", list([row, content]));
    let entry = measured(root, Js::array());
    entry.write("defaults", object([("expander", n(0.)), ("depth", n(0.))]));
    Ok(entry)
}
fn tree_cell(base: Js, place: Js, height: f64) -> Js {
    let style = base.copy();
    style.write("grow", n(1.));
    style.write("flexBasis", n(0.));
    let cell = part("cell", style);
    let when = list([condition(
        "item:progress-bar",
        object([("alignItems", t("stretch"))]),
    )]);
    let item = part(
        "item",
        object([
            ("whiteSpace", t("pre")),
            ("grow", n(1.)),
            ("minWidth", n(0.)),
            ("paddingY", n(2.)),
        ]),
    );
    let inside = list([
        condition("item:progress-bar", object([("paddingY", n(0.))])),
        condition(
            "item:progress-ring",
            object([("justifyContent", t("center")), ("paddingY", n(1.))]),
        ),
    ]);
    // An editor overlays the following rows without increasing their height.
    for kind in ["item:number-field", "item:drop-down-list"] {
        push(
            when,
            condition(
                kind,
                object([
                    ("paddingX", n(0.)),
                    ("minHeight", n(height)),
                    ("alignItems", t("start")),
                ]),
            ),
        );
        push(
            inside,
            condition(
                kind,
                object([("zIndex", n(1.)), ("height", n(0.)), ("paddingY", n(0.))]),
            ),
        )
    }
    item.write("when", inside);
    item.write("slot", t("item"));
    cell.write("when", when);
    cell.write("repeat", t("slot:cells"));
    let expander = place.copy();
    expander.write("only", list([t("current:expander")]));
    cell.write("parts", list([expander, item]));
    cell
}
pub(super) fn build_list(f: Js, gtk: bool) -> Reply {
    container(f, gtk, "list")
}
pub(super) fn build_table(f: Js, gtk: bool) -> Reply {
    container(f, gtk, "table")
}
pub(super) fn build_tree(f: Js, gtk: bool) -> Reply {
    container(f, gtk, "tree")
}
pub(super) fn build_list_row(f: Js, gtk: bool) -> Reply {
    list_row(f, gtk)
}
pub(super) fn build_tree_item(f: Js, gtk: bool) -> Reply {
    tree_item(f, gtk)
}
fn divider(name: &'static str, only: Js, color: Js, vertical: bool, above: bool) -> Js {
    let style = object([("position", t("absolute")), ("left", n(0.))]);
    if vertical {
        merge(
            style,
            object([("top", n(0.)), ("bottom", n(0.)), ("width", n(1.))]),
        )
    } else {
        style.write("right", n(0.));
        style.write(if above { "top" } else { "bottom" }, n(0.));
        style.write("height", n(1.))
    }
    style.write("background", color);
    object([("name", t(name)), ("only", only), ("style", style)])
}
fn table_content(f: Js, gtk: bool) -> Reply {
    let item = part("item", object([("grow", n(1.))]));
    item.write("when", list([condition(HEADER, object([("grow", n(0.))]))]));
    item.write("slot", t("item"));
    let parts = list([item]);
    for (name, glyph, state) in [
        ("ascending", "down", "current:ascending"),
        ("descending", "up", "current:descending"),
    ] {
        let style = object([("square", n(16.))]);
        if !gtk {
            style.write("color", t("$text/0.15"))
        }
        push(
            parts,
            object([
                ("name", t(name)),
                ("style", style),
                ("glyph", t(glyph)),
                ("only", list([t(TREE), t(state)])),
            ]),
        )
    }
    let (token, options) = if gtk {
        ("$headText", EMPTY)
    } else {
        ("$text/0.15", ground())
    };
    let ink = facts::paint(
        f,
        "table-sorted-ascending",
        "sorted.color",
        t(token),
        options,
    )?;
    for mark in model_lists::sort(f, object([("color", ink)]))?.items() {
        push(parts, mark)
    }
    Ok(object([
        ("name", t("line")),
        (
            "style",
            object([("alignItems", t("center")), ("grow", n(1.))]),
        ),
        ("parts", parts),
    ]))
}
fn lined() -> Js {
    list([t("has:row-lines"), t(BODY)])
}
fn table_rules(f: Js, head: Js, row: Js, tree: Option<&TreeHead>) -> Reply {
    let rules = Js::array();
    let taller = rule(
        lined(),
        object([("height", n(row.field("height").n() + 1.))]),
    );
    let token = if tree.is_none() {
        push(
            rules,
            rule(list([t("inactive"), t(BODY)]), bg(t("$viewInactive"))),
        );
        let chosen = bg(facts::paint(
            f,
            "table",
            "selected",
            t("$tableSelected"),
            EMPTY,
        )?);
        chosen.write("color", ink(f, "table", "$onAccent", 2.)?);
        push(rules, condition("selected", chosen));
        let inactive = facts::paint(f, "table", "selected", t("$tableSelectedInactive"), away())?;
        push(
            rules,
            rule(list([t("selected"), t("inactive")]), bg(inactive)),
        );
        push(rules, taller);
        "$headText"
    } else {
        "$text/0.4"
    };
    let header = |state, s| object([("if", list([t(state)])), ("type", t("head")), ("style", s)]);
    push(
        rules,
        header(
            HEADER,
            object([
                ("height", head.field("height")),
                ("color", ink(f, "table", token, 0.)?),
            ]),
        ),
    );
    let style = object([("display", t("flex")), ("width", t("fill"))]);
    if let Some(tree) = tree {
        style.write("height", t("auto"));
        style.write("minHeight", tree.height)
    } else {
        style.write("height", frame(f, "tree", "button", 0)?.field("height"))
    }
    style.write("color", ink(f, "tree", token, 0.)?);
    push(rules, header(TREE, style));
    if tree.is_some() {
        for r in colors(f, false)?.items() {
            push(rules, r)
        }
        push(rules, taller)
    }
    Ok(rules)
}
struct Columns {
    padding: Js,
    when: Js,
    lines: Js,
    tree: Option<TreeHead>,
}
fn columns(f: Js, gtk: bool, head: Js) -> Result<Columns, String> {
    let when = list([condition("current:kept", object([("grow", n(0.))]))]);
    let flex = object([
        ("display", t("flex")),
        ("alignItems", t("center")),
        ("flexBasis", n(0.)),
    ]);
    if gtk {
        let titles = frame(f, "table", "button", 1)?;
        let first = label(f, "table", 0.)?;
        let second = label(f, "table", 1.)?;
        let cell = label(f, "table", 2.)?;
        crate::gtk::check_titles(x(first), x(second), x(titles))?;
        let color = facts::paint(f, "table", "headerLine", t("$headLine"), EMPTY)?;
        for (id, key, token) in [
            ("table", "columnLine", "$headLine"),
            ("table", "row", VIEW),
            ("tree", "headerLine", "$headLine"),
            ("tree", "columnLine", "$headLine"),
        ] {
            facts::paint(f, id, key, t(token), EMPTY)?;
        }
        facts::paint(f, "table", "row", t("$viewInactive"), away())?;
        push(
            when,
            condition("!first", object([("paddingStart", n(x(cell) + 1.))])),
        );
        push(when, rule(lined(), object([("paddingBottom", n(1.))])));
        push(
            when,
            condition(
                HEAD,
                object([("paddingStart", first.field("x")), ("paddingBottom", n(1.))]),
            ),
        );
        push(when, condition(TREE, flex));
        let lines = list([
            divider("edge", list([t(HEAD)]), color, false, false),
            divider("side", list([t(HEAD)]), color, true, false),
            divider("row-line", lined(), color, false, false),
            divider(
                "column-line",
                list([t("has:column-lines"), t(BODY), t("!first")]),
                color,
                true,
                false,
            ),
        ]);
        Ok(Columns {
            padding: cell.field("x"),
            when,
            lines,
            tree: None,
        })
    } else {
        let tree = tree_head(f)?;
        let first = label(f, "table", 0.)?;
        let second = label(f, "table", 1.)?;
        let edge = frame(f, "table", "button", 1)?;
        let below = head.field("height").n() - 2. * y(first) - first.field("height").n();
        push(
            when,
            condition(HEADER, object([("paddingBottom", n(below))])),
        );
        push(
            when,
            condition("!first", object([("paddingStart", n(x(second) - x(edge)))])),
        );
        push(when, rule(lined(), object([("paddingTop", n(1.))])));
        flex.write("paddingX", n(tree.padding));
        flex.write("paddingBottom", n(tree.below));
        push(when, condition(TREE, flex));
        push(
            when,
            rule(
                list([t(TREE), t("!first")]),
                object([("paddingStart", n(tree.padding + tree.apart))]),
            ),
        );
        let lines = list([
            tree.line,
            divider("row-line", lined(), t("$border over $view"), false, true),
            divider(
                "column-line",
                list([t("has:column-lines"), t("!first")]),
                t("$border"),
                true,
                false,
            ),
        ]);
        Ok(Columns {
            padding: first.field("x"),
            when,
            lines,
            tree: Some(tree),
        })
    }
}
fn table_row(f: Js, gtk: bool) -> Reply {
    let head = frame(f, "table", "header", 0)?;
    let row = frame(f, "table", "row", 0)?;
    let cols = columns(f, gtk, head)?;
    push(cols.lines, table_content(f, gtk)?);
    let color = if gtk {
        ink(f, "table", "$viewText", 4.)?
    } else {
        ink(f, "table", "$text", 2.)?
    };
    let style = object([
        ("display", t("table-row")),
        ("height", row.field("height")),
        ("color", color),
    ]);
    let rules = table_rules(f, head, row, cols.tree.as_ref())?;
    let inside = object([
        ("display", t("table-cell")),
        ("verticalAlign", t("middle")),
        ("paddingX", cols.padding),
        ("grow", n(1.)),
        ("pixelSnapping", t("auto")),
    ]);
    let cell = object([
        ("name", t("cell")),
        ("style", inside),
        ("when", cols.when),
        ("repeat", t("slot:content")),
        ("parts", cols.lines),
    ]);
    let root = object([
        ("name", t("row")),
        ("type", t("body")),
        ("style", style),
        ("when", rules),
        ("parts", list([cell])),
    ]);
    Ok(measured(root, Js::array()))
}
pub(super) fn build_table_row(f: Js, gtk: bool) -> Reply {
    table_row(f, gtk)
}
