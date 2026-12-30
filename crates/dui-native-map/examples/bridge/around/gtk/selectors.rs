//! Cascade GTK CSS declarations per part and state. Errors on one CSS node
//! stay attached to its last input, leaving other nodes independent.
use super::{desktop::appearance, *};
fn node_path(v: Js) -> bool {
    v.is("path", "Widget.css-name") || v.is("path", "Widget.css-classes")
}
fn declarations(rows: Js, key: Js) -> Result<Js, Js> {
    if !is_array(rows) || entries(rows).any(|row| !is_array(row) || !is_string(at(row, 0))) {
        return Err(missing(add(
            text("Invalid declarations for "),
            js_string(key),
        )));
    }
    Ok(rows)
}
fn resolve(c: Context, node: Js, selectors: Js, sheet: Js) -> Result<Js, Js> {
    let name = node.field("name");
    let classes = node.field("classes");
    if (truth(name) && value(name) == NONE) || (truth(classes) && value(classes) == NONE) {
        return Err(issue("Missing GTK CSS node value"));
    }
    let request = object([
        ("name", value(name)),
        ("classes", value(classes)),
        ("selectors", selectors),
    ]);
    let matches = select("selectors", request)?;
    let out = array();
    for m in entries(matches) {
        let source = or(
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
            let args = [
                add(text("Gtk."), at(row, 0)),
                at(row, 1),
                spread(more, at(row, 2)),
            ];
            append(out, callback(c.field("like"), &args)?)
        }
    }
    Ok(out)
}
fn nodes(c: Context, sheet: Js) -> Outcome {
    if !is_object(sheet) || is_array(sheet) {
        return Err(issue("CssProvider.rules is not a sheet"));
    }
    let selectors = keys(sheet);
    let nodes = fresh();
    let take = array();
    for (i, fact) in entries(c.field("facts")).enumerate() {
        if !fact.is("platform", "GTK") || !node_path(fact) || fact.yes("dropped") {
            continue;
        }
        append(take, numeric(i as f64));
        let key = builtins::serialize(list(&[fact.field("on"), fact.field("state")]))?;
        let node = or(get(nodes, key), fresh());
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
        let rows = match resolve(c, node, selectors, sheet) {
            Ok(rows) => rows,
            Err(failed) => {
                let reason = builtins::reason_of(failed)?;
                list(&[spread(last, object([("value", NONE), ("problem", reason)]))])
            }
        };
        append(instead, list(&[last, rows]))
    }
    Ok(object([("take", take), ("instead", instead)]))
}
pub(super) fn apply(c: Context) -> Outcome {
    let first = at(c.field("read"), 0);

    if node_path(first) {
        return nodes(
            c,
            c.around("sheet", "the declarations of the style sheets")?,
        );
    }
    let v = value(entries(c.field("read")).next_back().unwrap_or(NONE));
    let words = flat_one(list(&[v]));
    let strings = array();
    for w in entries(words) {
        append(strings, js_string(w))
    }
    let plan = appearance(
        c.rule("by"),
        object([
            ("rule", c.field("rule")),
            ("path", first.field("path")),
            ("value", js_string(v)),
            ("words", strings),
            ("missing", boolean(includes(words, NONE))),
        ]),
    )?;
    if !truth(plan) {
        return Ok(fresh());
    }
    let source = c.around("sheet", "the declarations of the style sheets")?;
    let found = array();
    for key in entries(plan.field("keys")) {
        if !truth(source) || !own(source, key) {
            continue;
        }
        for row in entries(declarations(get(source, key), key)?) {
            append(found, row)
        }
    }
    if truth(c.rule("required")) && length(found) == 0 {
        let names = entries(plan.field("words"))
            .map(string_value)
            .collect::<Vec<_>>()
            .join(" and ");
        return Err(issue(&format!(
            "{} has no declarations for {names}",
            string_value(c.rule("sheet"))
        )));
    }
    let out = array();
    for row in entries(found) {
        let extra = if truth(c.rule("on")) {
            object([("on", c.rule("on"))])
        } else {
            fresh()
        };
        append(
            out,
            c.write(
                add(text("Gtk."), at(row, 0)),
                at(row, 1),
                spread(extra, at(row, 2)),
            )?,
        )
    }
    Ok(gives(out))
}
