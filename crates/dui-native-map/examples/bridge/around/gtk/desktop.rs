//! Bind measured appearance plans to the original GTK arguments and targets.
use super::*;
pub(super) fn appearance(op: Js, input: Js) -> Outcome {
    select("appearance", spread(object([("op", op)]), input))
}
fn hide(c: Context, target: Js) -> Outcome {
    one(c, c.rule("gives"), boolean(false), object([("on", target)]))
}
fn hidden(c: Context, targets: Js) -> Outcome {
    let rows = array();
    for target in entries(targets) {
        append(
            rows,
            c.write(c.rule("gives"), boolean(false), object([("on", target)]))?,
        )
    }
    Ok(gives(rows))
}
fn box_facts(c: Context, fact: Js) -> Outcome {
    let v = fact.field("value");
    let args = or(v.field("args"), fresh());
    // A text names no argument. It stays one unread argument, and an empty one is none.
    let args = match (is_string(args), truth(args)) {
        (true, true) => object([("args", args)]),
        (true, false) => fresh(),
        (false, _) => args,
    };
    let names = keys(args);
    let params = array();
    let values = array();
    for name in entries(names) {
        let item = get(args, name);
        append(values, item);
        append(
            params,
            object([("name", name), ("numeric", boolean(is_number(item)))]),
        )
    }
    let path = fact.field("path");
    let plan = appearance(
        text("layoutObject"),
        object([
            ("path", path),
            ("owner", fact.field("owner")),
            ("api", js_string(or(v.field("api"), v))),
            ("args", params),
        ]),
    )?;
    let children = array();
    for (i, row) in entries(plan.field("fields")).enumerate() {
        append(
            children,
            c.write(
                row.field("path"),
                at(values, i as u32),
                object([("unit", row.field("unit"))]),
            )?,
        )
    }
    let out = list(&[c.write(path, NONE, object([("model", plan.field("display"))]))?]);
    for row in entries(super::values::apply(children)?) {
        append(out, row)
    }
    Ok(gives(out))
}
fn own_member(table: Js, key: Js) -> Js {
    if truth(table) && own(table, key) {
        get(table, key)
    } else {
        NONE
    }
}
fn icon(c: Context) -> Outcome {
    let plan = appearance(
        c.rule("by"),
        object([
            ("source", c.given("-gtk-icon-source")?),
            ("near", c.near("icon-name")?),
            ("style", c.given("-gtk-icon-style")?),
            ("theme", c.given("gtk-icon-theme-name")?),
        ]),
    )?;
    if !truth(plan) {
        return Ok(fresh());
    }
    if plan.yes("hide") {
        return one(
            c,
            c.rule("gives").field("shown"),
            boolean(false),
            object([("on", text("icon"))]),
        );
    }
    if plan.yes("take") {
        single(c.field("take"), text("icon-name"))?;
    }
    let mut path = plan.field("path");
    if plan.yes("keys") {
        let icons = c.around("icons", "the files of the icon theme")?;
        let theme = plan.field("theme");
        let files = if theme == NONE {
            icons
        } else {
            own_member(icons, theme)
        };
        for key in entries(plan.field("keys")) {
            path = own_member(files, key);
            if truth(path) {
                break;
            }
        }
    }
    let rows = appearance(
        text("picture"),
        object([
            ("path", path),
            ("icons", c.rule("icons")),
            ("name", plan.field("name")),
        ]),
    )?;
    let out = array();
    for model in entries(rows) {
        append(
            out,
            c.write(
                c.rule("gives").field("image"),
                NONE,
                object([("on", text("icon")), ("model", model)]),
            )?,
        )
    }
    Ok(gives(out))
}
pub(super) fn apply(c: Context, name: &str) -> Outcome {
    let op = c.rule("by");
    let r = c.field("rule");
    let last = || entries(c.field("read")).next_back().unwrap_or(NONE);
    Ok(match name {
        "cssRules" => selectors::apply(c)?,
        "partShown" => {
            let hide_part = appearance(
                op,
                object([
                    ("rule", r),
                    ("value", value(last())),
                    ("path", at(c.field("read"), 0).field("path")),
                ]),
            )?;
            if truth(hide_part) {
                hide(c, c.rule("on"))?
            } else {
                fresh()
            }
        }
        "fontLevel" => hidden(
            c,
            select(
                "fontParts",
                object([("rule", r), ("value", last().field("value"))]),
            )?,
        )?,
        "shownPage" => {
            let raw = last().field("value");
            let pages = c.around("pages", "the names of the pages")?;
            let name = or(raw.field("value"), or(raw.field("name"), raw));
            hidden(
                c,
                appearance(op, object([("rule", r), ("name", name), ("pages", pages)]))?,
            )?
        }
        "layoutObject" => box_facts(c, last())?,
        "textResolution" => {
            let dpi = c.given("gtk-xft-dpi")?;
            if truth(appearance(op, object([("rule", r), ("dpi", dpi)]))?) {
                object([("dpi", dpi)])
            } else {
                fresh()
            }
        }
        "ownMenubar" => {
            let wants = c.given("show-menubar")?;
            let wants = if absent(wants) {
                c.near("show-menubar")?
            } else {
                wants
            };
            let shell = or(c.given("gtk-shell-shows-menubar")?, NONE);
            let v = measured(
                c,
                "appearance",
                object([("wants", wants), ("shell", shell)]),
            )?;
            one(c, c.rule("gives"), v, object([("on", c.rule("on"))]))?
        }
        "menuArrow" => one(
            c,
            c.rule("gives"),
            measured(
                c,
                "appearance",
                object([("always", c.given("always-show-arrow")?)]),
            )?,
            object([("on", text("arrow"))]),
        )?,
        "shrinkingLabel" => {
            let rows = measured(
                c,
                "appearance",
                object([("enabled", c.given("can-shrink")?)]),
            )?;
            let out = array();
            for row in entries(rows) {
                append(
                    out,
                    c.write(
                        row.field("path"),
                        row.field("value"),
                        object([("on", text("label")), ("unit", row.field("unit"))]),
                    )?,
                )
            }
            gives(out)
        }
        "alwaysSensitive" => {
            let state = appearance(
                op,
                object([("rule", r), ("enabled", c.given("draw-sensitive")?)]),
            )?;
            if null(state) {
                fresh()
            } else {
                object([("state", state)])
            }
        }
        "treeIndent" => {
            let depth = c.around("depth", "the depth of the row in the tree")?;
            let model = select(
                "geometry",
                object([
                    ("op", op),
                    ("depth", depth),
                    ("step", c.given("level-indentation")?),
                ]),
            )?;
            one(c, c.rule("gives"), NONE, object([("model", model)]))?
        }
        "iconFile" => icon(c)?,
        _ => NONE,
    })
}
pub(super) fn change(c: Context, result: Js, fact: Js) -> Outcome {
    if has(result, text("state")) {
        if equal(fact.field("state"), result.field("state")) {
            return Ok(spread(fact, object([("dropped", boolean(true))])));
        }
    } else if includes(c.rule("sizes"), fact.field("path")) {
        let value = appearance(
            c.rule("by"),
            object([
                ("rule", c.field("rule")),
                ("dpi", result.field("dpi")),
                ("path", fact.field("path")),
                ("size", fact.field("value")),
            ]),
        )?;
        return Ok(spread(fact, wrap(value)));
    }
    Ok(fact)
}
