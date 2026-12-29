//! Live constraint bindings for Android and Apple layout observations.
use super::*;
mod anchors;
mod placement;
mod siblings;
mod tree;
fn plan(action: &str, value: Js) -> Outcome {
    readers::wire::accept(readers::wire::place(text(action), value)?)
}
fn id(raw: Js) -> Option<String> {
    if !is_string(raw) {
        return None;
    }
    let raw = string_value(raw);
    let tail = raw.strip_prefix('@')?;
    let tail = tail.strip_prefix('+').unwrap_or(tail);
    let valid = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'))
    };
    let tail = if let Some((pkg, rest)) = tail.split_once(':') {
        if !valid(pkg) {
            return None;
        }
        rest
    } else {
        tail
    };
    let name = tail.strip_prefix("id/")?;
    valid(name).then(|| name.to_owned())
}
fn literal(v: Js, key: &str) -> Js {
    v.field("literals").field(key)
}
fn lookup(v: Js, key: &str) -> Js {
    let path = text(&format!("R.attr.{key}"));
    entries(v.field("facts"))
        .rev()
        .find(|f| equal(f.field("path"), path))
        .unwrap_or(NONE)
}
fn put(map: Js, i: u32, value: Js) -> Outcome {
    builtins::method(map, "set", &[numeric(f64::from(i)), value])
}
pub(super) fn apply(op: &str, a: Js, b: Js, c: Js) -> Outcome {
    match op {
        "marginsOf" => siblings::margins(siblings::Reader::Callback(a), b),
        "siblingConstraint" => siblings::constraint(a, siblings::Reader::Callback(b), c),
        "siblingEdges" => siblings::edges(a),
        "siblingFacts" => siblings::facts(a, b),
        "placeChildren" => placement::children(a, b, c),
        "clipAtPadding" => placement::clip(a, b, c),
        "anchoredViews" => anchors::views(a, b, c),
        "alignmentDimensions" => tree::dimensions(a, b),
        "withOwnConstraints" => tree::apply(a),
        "withModelNames" => tree::names(a, b),
        _ => Err(actions::unknown(op)),
    }
}
