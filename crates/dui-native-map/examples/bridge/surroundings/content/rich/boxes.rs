//! Replace named inline calls as a unit. On one unknown box retain the
//! original node and its argument map.
use super::*;
fn size(v: Js) -> Option<Js> {
    let n = v.field("value");
    let unit = v.field("unit");
    (finite(n) && (equal(unit, text("sp")) || equal(unit, text("em"))))
        .then(|| object([("kind", text("length")), ("value", n), ("unit", unit)]))
}
fn boxed(value: Js) -> Option<Js> {
    let args = value.field("arguments");
    let info = args.field("placeholder").field("arguments");
    let written = info.field("placeholderVerticalAlign");
    let align = if written == NONE {
        "baseline"
    } else {
        match string_value(written).rsplit('.').next()? {
            "Top" => "top",
            "Bottom" => "bottom",
            "TextTop" => "text-top",
            "TextBottom" => "text-bottom",
            "AboveBaseline" => "baseline",
            _ => return None,
        }
    };
    let declarations = array();
    for (key, v) in [
        ("display", text("inline-block")),
        ("width", size(info.field("width"))?),
        ("height", size(info.field("height"))?),
        ("overflowX", text("hidden")),
        ("overflowY", text("hidden")),
        ("verticalAlign", text(align)),
    ] {
        append(declarations, list(&[text(key), v]))
    }
    Some(object([
        ("type", text("InlineTextContent")),
        ("arguments", object([("children", args.field("children"))])),
        ("declares", declarations),
    ]))
}
pub(super) fn replace(rules: Js, node: Js, name_of: Js) -> Outcome {
    let args = node.field("arguments");
    let key = rules.field("map");
    let map = get(args, key);
    if !truth(rules) || !is_object(map) {
        return Ok(node);
    }
    let source = builtins::without(args, list(&[key]))?;
    let holder = fresh();
    let root = text("arguments");
    let mut todo = vec![(holder, root, source, false)];
    let mut known = true;
    let mut active = Vec::new();
    while let Some((parent, key, item, closing)) = todo.pop() {
        if closing {
            active.pop();
            continue;
        }
        if !is_object(item) {
            define(parent, key, item);
            continue;
        }
        let array_value = is_array(item);
        if !array_value
            && truth(pair(
                name_of,
                item.field("type"),
                keyed(rules.field("call"), boolean(true)),
            )?)
        {
            let id = item.field("arguments").field("id");
            if own(map, id) {
                if let Some(b) = boxed(get(map, id)) {
                    define(parent, key, b)
                } else {
                    known = false
                }
                continue;
            }
        }
        if active.iter().any(|&a| equal(a, item)) {
            return Err(builtins::cycle());
        }
        active.push(item);
        todo.push((parent, key, item, true));
        let out = if array_value { array() } else { fresh() };
        define(parent, key, out);
        if array_value {
            resize(out, length(item));
            for i in (0..length(item)).rev() {
                let index = numeric(f64::from(i));
                if has(item, index) {
                    todo.push((out, index, at(item, i), false))
                }
            }
        } else {
            for k in entries(keys(item)).rev() {
                todo.push((out, k, get(item, k), false))
            }
        }
    }
    Ok(if known { spread(node, holder) } else { node })
}
