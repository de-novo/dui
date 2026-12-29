//! The most recent fact supplies each declared margin. Keep an unresolved
//! declaration distinct from an attribute absent from the layout.
use super::*;
const MARGINS: [&str; 9] = [
    "margin",
    "marginHorizontal",
    "marginVertical",
    "marginLeft",
    "marginRight",
    "marginStart",
    "marginEnd",
    "marginTop",
    "marginBottom",
];
const OTHER: [&str; 11] = [
    "width",
    "height",
    "centerHorizontal",
    "centerVertical",
    "centerInParent",
    "alignParentLeft",
    "alignParentRight",
    "alignParentTop",
    "alignParentBottom",
    "alignParentStart",
    "alignParentEnd",
];
pub(super) enum Reader {
    Callback(Js),
    Element(Js),
    Sibling(Js),
}
impl Reader {
    fn observe(&self, all: bool) -> Outcome {
        let out = fresh();
        for &key in MARGINS.iter().chain(OTHER.iter().filter(|_| all)) {
            let name = format!("layout_{key}");
            let value = match *self {
                Reader::Element(v) => lookup(v, &name),
                Reader::Callback(f) => single(f, text(&name))?,
                Reader::Sibling(f) => pair(
                    f,
                    text(&format!("Android/R.attr.{name}")),
                    object([("own", boolean(true))]),
                )?,
            };
            if truth(value) {
                set(
                    out,
                    text(key),
                    object([
                        ("value", value.field("value")),
                        ("unit", value.field("unit")),
                    ]),
                )
            }
        }
        Ok(out)
    }
}
pub(super) fn is_rule(key: Js) -> Result<bool, Js> {
    let cache = port("cache");
    let mut names = cache.field("siblings");
    if names == NONE {
        names = plan("relativeNames", fresh())?;
        set(cache, text("siblings"), names)
    }
    Ok(includes(names, key))
}
pub(super) fn margins(reader: Reader, direction: Js) -> Outcome {
    let input = object([("direction", direction), ("facts", reader.observe(false)?)]);
    let values = plan("margins", input)?;
    let out = fresh();
    for (i, name) in ["left", "right", "start", "end", "top", "bottom"]
        .iter()
        .enumerate()
    {
        set(out, text(name), fallback(at(values, i as u32), || NONE))
    }
    Ok(out)
}
fn resolve(action: &str, rules: Js, reader: Reader, direction: Js) -> Outcome {
    let result = plan(
        action,
        object([
            ("direction", direction),
            ("rules", rules),
            ("facts", reader.observe(true)?),
        ]),
    )?;
    Ok(fallback(result, || NONE))
}
pub(super) fn constraint(rules: Js, reader: Reader, direction: Js) -> Outcome {
    resolve("relative", rules, reader, direction)
}
pub(super) fn edges(input: Js) -> Outcome {
    let rules = mapped(input, |_, v| {
        Ok(spread(
            object([("name", v.field("rule").field("part"))]),
            v.field("fact").field("value"),
        ))
    })?;
    if entries(rules).any(|v| !is_string(v.field("id")) || !v.yes("margins")) {
        return Ok(NONE);
    }
    let fact = at(input, 0).field("fact");
    resolve(
        "siblingEdges",
        rules,
        Reader::Sibling(fact.field("siblings")),
        fact.field("direction"),
    )
}
pub(super) fn facts(elements: Js, directions: Js) -> Outcome {
    let facts = mapped(elements, |_, v| Ok(v.field("facts")))?;
    let constraints = callback(port("map"), &[])?;
    for (parent, node) in populated(elements) {
        if !node.is("tag", "RelativeLayout") {
            continue;
        }
        let direction = at(directions, parent);
        let children: Vec<_> = populated(elements)
            .filter(|(_, v)| equal(v.field("parent"), numeric(f64::from(parent))))
            .collect();
        let mut named = std::collections::BTreeMap::new();
        let mut ruled = Vec::new();
        for &(i, v) in &children {
            if let Some(key) = id(literal(v, "id")) {
                named.insert(key, v);
            }
            for fact in entries(v.field("facts")) {
                if is_rule(slice(fact.field("path"), 7., f64::INFINITY))? {
                    ruled.push(i);
                    break;
                }
            }
        }
        if ruled.is_empty() {
            continue;
        }
        for (i, v) in children {
            if !ruled.contains(&i) {
                let result = constraint(array(), Reader::Element(v), direction)?;
                let size = lookup(v, "layout_width");
                if truth(result) && truth(size) {
                    put(
                        constraints,
                        i,
                        object([("from", size.field("from")), ("text", result)]),
                    )?;
                }
                continue;
            }
            let next = mapped(v.field("facts"), |_, fact| {
                let name = slice(fact.field("path"), 7., f64::INFINITY);
                if !is_rule(name)? {
                    return Ok(fact);
                }
                let Some(key) = id(get(v.field("literals"), name)) else {
                    return Ok(fact);
                };
                let Some(&other) = named.get(&key) else {
                    return Ok(fact);
                };
                if other.field("literals").is("visibility", "gone") {
                    return Ok(fact);
                }
                let value = object([
                    ("id", text(&key)),
                    ("margins", margins(Reader::Element(other), direction)?),
                ]);
                Ok(write(fact, "value", value))
            })?;
            set(facts, numeric(f64::from(i)), next)
        }
    }
    Ok(object([("facts", facts), ("constraints", constraints)]))
}
