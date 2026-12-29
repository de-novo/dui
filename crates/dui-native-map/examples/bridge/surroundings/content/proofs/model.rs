//! Project the model to the facts that look tables can display, then compare
//! those facts in declaration order.
use super::*;
pub(super) fn sans(v: Js, omit: &str) -> Js {
    let out = fresh();
    for k in entries(keys(v)) {
        if !equal(k, text(omit)) {
            define(out, k, get(v, k))
        }
    }
    out
}
pub(super) fn widget(platform: Js, input: Js) -> Outcome {
    let root = spread(object([("platform", platform)]), input);
    set(root, text("location"), port("location"));
    let result = pair(port("controlScreen"), root, port("empty"))?;
    Ok(spread(short(result.field("node"))?, sans(result, "node")))
}
pub(super) fn short(node: Js) -> Outcome {
    if node.is("kind", "text") {
        return pair(
            port("join"),
            mapped(node.field("parts"), |_, v| Ok(v.field("value")))?,
            text(""),
        );
    }
    let by_id = callback(port("map"), &[])?;
    for child in entries(fallback(node.field("children"), array)) {
        triple(port("put"), by_id, child.field("id"), short(child)?)?;
    }
    let out = object([("tag", node.field("tag"))]);
    let control = node.field("control");
    if truth(control) {
        set(out, text("control"), sans(control, "slots"));
        let slots = control.field("slots");
        if truth(slots) {
            let mapped_slots = fresh();
            for k in entries(keys(slots)) {
                define(
                    mapped_slots,
                    k,
                    mapped(get(slots, k), |_, id| pair(port("find"), by_id, id))?,
                )
            }
            set(out, text("slots"), mapped_slots);
            for k in entries(keys(slots)) {
                for id in entries(get(slots, k)) {
                    pair(port("drop"), by_id, id)?;
                }
            }
        }
    }
    let symbol = node.field("symbol");
    if truth(symbol) {
        let name = symbol.field("name");
        let value = if symbol.yes("glyph") {
            field_name(name, " of ", at(symbol.field("glyph").field("families"), 0))
        } else {
            name
        };
        set(out, text("symbol"), value)
    }
    let src = node.field("props").field("src");
    if truth(src) {
        set(out, text("image"), src.field("value"))
    }
    if node.yes("style") {
        let style = fresh();
        for row in entries(node.field("style")) {
            let value = row.field("value");
            define(
                style,
                row.field("property"),
                fallback(value.field("value"), || value),
            )
        }
        set(out, text("style"), style)
    }
    if by_id.yes("size") {
        set(out, text("content"), single(port("values"), by_id)?)
    }
    if node.yes("unresolvedStyle") {
        set(
            out,
            text("open"),
            mapped(node.field("unresolvedStyle"), |_, issue| {
                Ok(issue.field("reason"))
            })?,
        )
    }
    Ok(out)
}
pub(super) fn reasons(v: Js, out: Js) {
    if is_string(v) {
        return;
    }
    extend_array(out, v.field("open"));
    let slots = fallback(v.field("slots"), fresh);
    for key in entries(keys(slots)) {
        for value in entries(flat_one(list(&[get(slots, key)]))) {
            reasons(value, out)
        }
    }
    for value in entries(flat_one(list(&[fallback(v.field("content"), array)]))) {
        reasons(value, out)
    }
}
fn unique(left: Js, right: Js) -> Js {
    let out = array();
    for v in entries(left).chain(entries(right)) {
        if !includes(out, v) {
            append(out, v)
        }
    }
    out
}
fn label(field: &str, value: Js) -> Js {
    add(text(&format!("{field} ")), value)
}
fn path(control: Js, place: Js) -> Js {
    list(&[control.field("look"), control.field("kind"), place])
}
fn changes(a: Js, b: Js, out: Js) -> Outcome {
    for k in ["variant", "size"] {
        let x = a.field(k);
        let y = b.field(k);
        if !equal(x, y) {
            for v in [x, y] {
                if truth(v) {
                    append(out, path(a, label(k, v)))
                }
            }
        }
    }
    let left = fallback(a.field("state"), array);
    let right = fallback(b.field("state"), array);
    for v in entries(unique(left, right)) {
        if includes(left, v) != includes(right, v) {
            append(out, path(a, label("state", v)))
        }
    }
    for (field, name) in [("numbers", "number"), ("colors", "color")] {
        let l = fallback(a.field(field), fresh);
        let r = fallback(b.field(field), fresh);
        for k in entries(unique(keys(l), keys(r))) {
            let x = get(l, k);
            let y = get(r, k);
            let same = if field == "colors" {
                truth(pair(port("same"), x, y)?)
            } else {
                equal(x, y)
            };
            if !same {
                append(out, path(a, label(name, k)))
            }
        }
    }
    if !equal(a.field("scheme"), b.field("scheme")) {
        append(out, path(a, text("scheme")))
    }
    Ok(out)
}
fn items(v: Js) -> Js {
    if v == NONE {
        array()
    } else {
        flat_one(list(&[v]))
    }
}
pub(super) fn differences(a: Js, b: Js, holder: Js, out: Js) -> Outcome {
    if truth(pair(port("same"), a, b)?) {
        return Ok(out);
    }
    if is_string(a) || is_string(b) || equal(a, NONE) || equal(b, NONE) {
        append(out, holder);
        return Ok(out);
    }
    let left = a.field("control");
    let right = b.field("control");
    if !equal(left.field("kind"), right.field("kind"))
        || !equal(left.field("look"), right.field("look"))
    {
        append(
            out,
            if truth(left) {
                path(left, text("kind"))
            } else {
                holder
            },
        );
        return Ok(out);
    }
    if truth(left) {
        changes(left, right, out)?;
    }
    for k in ["symbol", "image", "style", "textSelection"] {
        if !truth(pair(port("same"), a.field(k), b.field(k))?) {
            append(out, array())
        }
    }
    let slots = |v: Js| write(v.field("slots"), "content", v.field("content"));
    let l = slots(a);
    let r = slots(b);
    for k in entries(unique(keys(l), keys(r))) {
        let place = if truth(left) {
            path(left, label("slot", k))
        } else {
            holder
        };
        let old = items(get(l, k));
        let now = items(get(r, k));
        if length(old) != length(now) {
            append(out, place)
        } else {
            for (i, item) in populated(old) {
                differences(item, at(now, i), place, out)?;
            }
        }
    }
    Ok(out)
}
