//! The control must have a visible place for the change. An identical
//! result or a gap in either required conversion cannot establish proof.
use super::*;
pub(super) fn other(widget: Js, path: &str, replacement: Js) -> Outcome {
    let copy = single(port("clone"), widget)?;
    let mut keys = path.split('/');
    let last = text(keys.next_back().unwrap_or_default());
    let owner = keys.fold(copy, |v, k| v.field(k));
    if !truth(owner) || !own(owner, last) {
        return Ok(NONE);
    }
    if replacement != NONE {
        set(owner, last, replacement)
    } else if is_array(owner) {
        pair(port("splice"), owner, last)?;
    } else {
        pair(port("remove"), owner, last)?;
    }
    Ok(copy)
}
pub(super) fn lookup(tables: Js, look: Js, kind: Js) -> Js {
    let table = get(tables, look);
    let base = if table.yes("extends") {
        get(tables, table.field("extends"))
    } else {
        NONE
    };
    for table in [table, base] {
        let control = get(table.field("controls"), kind);
        if truth(control) {
            return object([("table", table), ("control", control)]);
        }
    }
    NONE
}
fn locations(look: Js, kind: Js) -> Js {
    let tables = port("tables");
    let found = lookup(tables, look, kind);
    if !truth(found) {
        return NONE;
    }
    let out = places::observed(found.field("control"), false);
    if equal(kind, text("list-row")) {
        for k in ["list", "list-section"] {
            let entry = lookup(tables, look, text(k));
            if truth(entry) {
                extend_array(out, places::observed(entry.field("control"), true))
            }
        }
    }
    out
}
fn first(s: &str) -> String {
    if let Some((base, n)) = s.rsplit_once('-')
        && !n.is_empty()
        && n.bytes().all(|c| c.is_ascii_digit())
    {
        if base == "number index" {
            return base.to_owned();
        }
        return format!("{base}-1");
    }
    s.to_owned()
}
pub(super) fn has(look: Js, kind: Js, place: Js) -> Result<bool, Js> {
    if !truth(look) || equal(place, text("scheme")) {
        return Ok(true);
    }
    let s = string_value(place);
    if let Some(name) = s.strip_prefix("color ") {
        return Ok(truth(pair(
            port("has"),
            pair(port("colorsOf"), look, kind)?,
            text(name),
        )?));
    }
    let key = field_name(look, "/", kind);
    let cache = port("cache");
    if !own(cache, key) {
        define(cache, key, locations(look, kind))
    }
    let choices = get(cache, key);
    Ok(truth(choices)
        && (s == "kind" || includes(choices, place) || includes(choices, text(&first(&s)))))
}
fn whole(short: Js) -> Outcome {
    let c = short.field("control");
    if !truth(c) {
        return Ok(
            if short.yes("symbol") || short.yes("image") || short.yes("content") {
                found("child elements")
            } else {
                reason("it shows nothing")
            },
        );
    }
    let look = c.field("look");
    let kind = c.field("kind");
    let mut names = vec!["kind".to_owned()];
    for k in ["variant", "size"] {
        if c.yes(k) {
            names.push(format!("{k} {}", string_value(c.field(k))))
        }
    }
    for (field, rows) in [
        ("state", fallback(c.field("state"), array)),
        ("number", keys(fallback(c.field("numbers"), fresh))),
        ("slot", keys(fallback(short.field("slots"), fresh))),
    ] {
        for key in entries(rows) {
            names.push(format!("{field} {}", string_value(key)))
        }
    }
    for p in names {
        if !has(look, kind, text(&p))? {
            let l = string_value(look);
            let k = string_value(kind);
            return Ok(if p == "kind" {
                reason(&format!("the {l} look has no description of a {k}"))
            } else {
                reason(&format!("the {l} look of a {k} has no place for the {p}"))
            });
        }
    }
    Ok(found(&format!("control {}", string_value(kind))))
}
fn words(change: Js) -> String {
    if !truth(at(change, 0)) {
        return "child elements".into();
    }
    let kind = string_value(at(change, 1));
    let place = string_value(at(change, 2));
    if place == "kind" {
        format!("control {kind}")
    } else {
        format!("control {kind}: {place}")
    }
}
fn first_gap(v: Js) -> Js {
    let out = array();
    model::reasons(v, out);
    at(out, 0)
}
pub(super) fn proof(entry: Js, path: Js) -> Outcome {
    let gives = entry.field("gives");
    let gap = first_gap(gives);
    if truth(gap) {
        return Ok(object([("reason", gap)]));
    }
    let name = string_value(path);
    if name.is_empty() {
        return whole(gives);
    }
    let replacement = get(entry.field("instead"), path);
    let rest = other(entry.field("widget"), &name, replacement)?;
    if !truth(rest) {
        return Ok(reason(&format!("the widget has no {name}")));
    }
    let next = shown::widget(entry.field("platform"), rest)?;
    if replacement != NONE {
        let gap = first_gap(next);
        if truth(gap) {
            return Ok(reason(&format!(
                "the other value stays open: {}",
                string_value(gap)
            )));
        }
    }
    let changes = model::differences(gives, next, array(), array())?;
    if length(changes) == 0 {
        return Ok(reason("it changes nothing"));
    }
    let mut shown = Vec::new();
    let mut all = Vec::new();
    for row in entries(changes) {
        let desc = words(row);
        if has(at(row, 0), at(row, 1), at(row, 2))? && !shown.contains(&desc) {
            shown.push(desc.clone())
        }
        if !all.contains(&desc) {
            all.push(desc)
        }
    }
    if !shown.is_empty() {
        return Ok(found(&shown.join("; ")));
    }
    let row = at(changes, 0);
    let look = at(row, 0);
    let kind = at(row, 1);
    let l = string_value(look);
    let k = string_value(kind);
    if !has(look, kind, text("kind"))? {
        return Ok(reason(&format!("the {l} look has no description of a {k}")));
    }
    Ok(reason(&format!(
        "the value reaches the model ({}), but the {l} look of a {k} has no place for it",
        all.join("; ")
    )))
}
