//! Cascade GTK CSS declarations per part and state. Errors on one CSS node
//! stay attached to its last input, leaving other nodes independent.
use super::*;
fn node_path(v: Js) -> bool {
    v.is("path", "Widget.css-name") || v.is("path", "Widget.css-classes")
}
fn declarations(rows: Js, key: Js) -> Result<Js, Js> {
    if !is_array(rows) || entries(rows).any(|row| !is_array(row) || !is_string(at(row, 0))) {
        return Err(add(text("Invalid declarations for "), js_string(key)));
    }
    Ok(rows)
}
fn checked(f: Js, args: Js) -> Result<Js, Js> {
    let reply = invoke(f, args);
    if reply.yes("failed") {
        Err(single(port("reason"), reply.field("error")).unwrap_or_else(|failure| failure))
    } else {
        Ok(reply.field("value"))
    }
}
fn resolve(node: Js, selectors: Js, sheet: Js) -> Result<Js, Js> {
    let name = node.field("name");
    let classes = node.field("classes");
    if (truth(name) && value(name) == NONE) || (truth(classes) && value(classes) == NONE) {
        return Err(text("Missing GTK CSS node value"));
    }
    let request = object([
        ("name", value(name)),
        ("classes", value(classes)),
        ("selectors", selectors),
    ]);
    let matches = checked(
        port("place"),
        list(&[object([("gtk", text("selectors"))]), request]),
    )?;
    let out = array();
    for m in entries(matches) {
        let source = fallback(
            if m.yes("byClass") { classes } else { name },
            node.field("last"),
        );
        let key = get(selectors, m.field("index"));
        for row in entries(declarations(get(sheet, key), key)?) {
            let more = spread(
                source,
                object([
                    ("unit", NONE),
                    ("on", source.field("on")),
                    ("state", source.field("state")),
                ]),
            );
            let args = list(&[
                add(text("Gtk."), at(row, 0)),
                at(row, 1),
                spread(more, at(row, 2)),
            ]);
            append(out, checked(field("like"), args)?)
        }
    }
    Ok(out)
}
fn nodes(sheet: Js) -> Outcome {
    if !is_object(sheet) || is_array(sheet) {
        return Ok(issue("CssProvider.rules is not a sheet"));
    }
    let selectors = keys(sheet);
    let nodes = fresh();
    let take = array();
    for (i, fact) in entries(field("facts")).enumerate() {
        if !fact.is("platform", "GTK") || !node_path(fact) || fact.yes("dropped") {
            continue;
        }
        append(take, numeric(i as f64));
        let key = single(
            port("serialize"),
            list(&[fact.field("on"), fact.field("state")]),
        )?;
        let node = fallback(get(nodes, key), fresh());
        put(
            node,
            if fact.is("path", "Widget.css-name") {
                "name"
            } else {
                "classes"
            },
            fact,
        );
        put(node, "last", fact);
        define(nodes, key, node)
    }
    let instead = array();
    for key in nodes.fields() {
        let node = get(nodes, key);
        let last = node.field("last");
        let rows = match resolve(node, selectors, sheet) {
            Ok(rows) => rows,
            Err(reason) if is_string(reason) => {
                list(&[spread(last, object([("value", NONE), ("problem", reason)]))])
            }
            Err(failure) => return Err(failure),
        };
        append(instead, list(&[last, rows]))
    }
    Ok(object([("take", take), ("instead", instead)]))
}
pub(super) fn apply() -> Outcome {
    let first = at(field("read"), 0);

    if node_path(first) {
        return nodes(around("sheet", "the declarations of the style sheets")?);
    }
    let v = value(entries(field("read")).next_back().unwrap_or(NONE));
    let words = flat_one(list(&[v]));
    let strings = array();
    for w in entries(words) {
        append(strings, js_string(w))
    }
    let plan = appearance(
        rule("by"),
        object([
            ("rule", field("rule")),
            ("path", first.field("path")),
            ("value", js_string(v)),
            ("words", strings),
            ("missing", boolean(includes(words, NONE))),
        ]),
    )?;
    if !truth(plan) {
        return Ok(fresh());
    }
    let source = around("sheet", "the declarations of the style sheets")?;
    let found = array();
    for key in entries(plan.field("keys")) {
        if !truth(source) || !super::super::super::own(source, key) {
            continue;
        }
        match declarations(get(source, key), key) {
            Ok(rows) => {
                for row in entries(rows) {
                    append(found, row)
                }
            }
            Err(error) => return Ok(object([("error", error)])),
        }
    }
    if truth(rule("required")) && length(found) == 0 {
        let names = entries(plan.field("words"))
            .map(string_value)
            .collect::<Vec<_>>()
            .join(" and ");
        return Ok(issue(&format!(
            "{} has no declarations for {names}",
            string_value(rule("sheet"))
        )));
    }
    let out = array();
    for row in entries(found) {
        let extra = if truth(rule("on")) {
            object([("on", rule("on"))])
        } else {
            fresh()
        };
        append(
            out,
            like(
                add(text("Gtk."), at(row, 0)),
                at(row, 1),
                spread(extra, at(row, 2)),
            )?,
        )
    }
    Ok(gives(out))
}
