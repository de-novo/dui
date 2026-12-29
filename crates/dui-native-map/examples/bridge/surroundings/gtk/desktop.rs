//! Bind measured appearance plans to the original GTK arguments and targets.
use super::*;
mod selectors;
fn appearance(op: Js, input: Js) -> Outcome {
    select("appearance", spread(object([("op", op)]), input))
}
fn hide(target: Js) -> Outcome {
    one(rule("gives"), boolean(false), object([("on", target)]))
}
fn hidden(targets: Js) -> Outcome {
    let rows = array();
    for target in entries(targets) {
        append(
            rows,
            like(rule("gives"), boolean(false), object([("on", target)]))?,
        )
    }
    Ok(gives(rows))
}
fn box_facts(fact: Js) -> Outcome {
    let v = fact.field("value");
    let args = fallback(v.field("args"), fresh());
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
            ("api", js_string(fallback(v.field("api"), v))),
            ("args", params),
        ]),
    )?;
    let children = array();
    for (i, row) in entries(plan.field("fields")).enumerate() {
        append(
            children,
            like(
                row.field("path"),
                at(values, i as u32),
                object([("unit", row.field("unit"))]),
            )?,
        )
    }
    let out = list(&[like(
        path,
        NONE,
        object([("model", plan.field("display"))]),
    )?]);
    for row in entries(super::values::apply(children)?) {
        append(out, row)
    }
    Ok(gives(out))
}
fn own(table: Js, key: Js) -> Js {
    if truth(table) && super::super::own(table, key) {
        get(table, key)
    } else {
        NONE
    }
}
fn icon() -> Outcome {
    let plan = appearance(
        rule("by"),
        object([
            ("source", given("-gtk-icon-source")?),
            ("near", near("icon-name")?),
            ("style", given("-gtk-icon-style")?),
            ("theme", given("gtk-icon-theme-name")?),
        ]),
    )?;
    if !truth(plan) {
        return Ok(fresh());
    }
    if plan.yes("hide") {
        return one(
            rule("gives").field("shown"),
            boolean(false),
            object([("on", text("icon"))]),
        );
    }
    if plan.yes("take") {
        single(field("take"), text("icon-name"))?;
    }
    let mut path = plan.field("path");
    if plan.yes("keys") {
        let icons = around("icons", "the files of the icon theme")?;
        let theme = plan.field("theme");
        let files = if theme == NONE {
            icons
        } else {
            own(icons, theme)
        };
        for key in entries(plan.field("keys")) {
            path = own(files, key);
            if truth(path) {
                break;
            }
        }
    }
    let rows = appearance(
        text("picture"),
        object([
            ("path", path),
            ("icons", rule("icons")),
            ("name", plan.field("name")),
        ]),
    )?;
    let out = array();
    for model in entries(rows) {
        append(
            out,
            like(
                rule("gives").field("image"),
                NONE,
                object([("on", text("icon")), ("model", model)]),
            )?,
        )
    }
    Ok(gives(out))
}
pub(super) fn apply(name: &str) -> Outcome {
    let op = rule("by");
    let r = field("rule");
    let last = || entries(field("read")).next_back().unwrap_or(NONE);
    Ok(match name {
        "cssRules" => selectors::apply()?,
        "partShown" => {
            let hide_part = appearance(
                op,
                object([
                    ("rule", r),
                    ("value", value(last())),
                    ("path", at(field("read"), 0).field("path")),
                ]),
            )?;
            if truth(hide_part) {
                hide(rule("on"))?
            } else {
                fresh()
            }
        }
        "fontLevel" => hidden(select(
            "fontParts",
            object([("rule", r), ("value", last().field("value"))]),
        )?)?,
        "shownPage" => {
            let raw = last().field("value");
            let pages = around("pages", "the names of the pages")?;
            let name = fallback(raw.field("value"), fallback(raw.field("name"), raw));
            hidden(appearance(
                op,
                object([("rule", r), ("name", name), ("pages", pages)]),
            )?)?
        }
        "layoutObject" => box_facts(last())?,
        "textResolution" => {
            let dpi = given("gtk-xft-dpi")?;
            if truth(appearance(op, object([("rule", r), ("dpi", dpi)]))?) {
                object([("dpi", dpi)])
            } else {
                fresh()
            }
        }
        "ownMenubar" => {
            let wants = given("show-menubar")?;
            let wants = if absent(wants) {
                near("show-menubar")?
            } else {
                wants
            };
            let shell = fallback(given("gtk-shell-shows-menubar")?, NONE);
            let v = measured("appearance", object([("wants", wants), ("shell", shell)]))?;
            one(rule("gives"), v, object([("on", rule("on"))]))?
        }
        "menuArrow" => one(
            rule("gives"),
            measured(
                "appearance",
                object([("always", given("always-show-arrow")?)]),
            )?,
            object([("on", text("arrow"))]),
        )?,
        "shrinkingLabel" => {
            let rows = measured("appearance", object([("enabled", given("can-shrink")?)]))?;
            let out = array();
            for row in entries(rows) {
                append(
                    out,
                    like(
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
                object([("rule", r), ("enabled", given("draw-sensitive")?)]),
            )?;
            if null(state) {
                fresh()
            } else {
                object([("state", state)])
            }
        }
        "treeIndent" => {
            let depth = around("depth", "the depth of the row in the tree")?;
            let model = select(
                "geometry",
                object([
                    ("op", op),
                    ("depth", depth),
                    ("step", given("level-indentation")?),
                ]),
            )?;
            one(rule("gives"), NONE, object([("model", model)]))?
        }
        "iconFile" => icon()?,
        _ => NONE,
    })
}
pub(super) fn change(result: Js, fact: Js) -> Outcome {
    if has(result, text("state")) {
        if equal(fact.field("state"), result.field("state")) {
            return Ok(spread(fact, object([("dropped", boolean(true))])));
        }
    } else if includes(rule("sizes"), fact.field("path")) {
        let value = appearance(
            rule("by"),
            object([
                ("rule", field("rule")),
                ("dpi", result.field("dpi")),
                ("path", fact.field("path")),
                ("size", fact.field("value")),
            ]),
        )?;
        return Ok(spread(fact, wrap(value)));
    }
    Ok(fact)
}
