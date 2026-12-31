//! Small steps on plain values that the converters and the builders of the looks share.
use super::values::*;

/// A converted value, or the record of a failure.
pub(super) type Outcome = Result<Js, Js>;

pub(super) fn absent(v: Js) -> bool {
    v == NONE || null(v)
}
pub(super) fn entries(v: Js) -> impl DoubleEndedIterator<Item = Js> {
    (0..length(v)).map(move |i| at(v, i))
}
pub(super) fn joined(parts: &[Js]) -> Js {
    text(
        &parts
            .iter()
            .map(|&part| string_value(part))
            .collect::<String>(),
    )
}
pub(super) fn failure(kind: &str, message: Js) -> Js {
    joined(&[text(kind), text(": "), message])
}
pub(super) fn type_error(message: &str) -> Js {
    failure("TypeError", text(message))
}
/// Read a member. A missing owner is an error that names the member.
pub(super) fn member(owner: Js, name: &str) -> Outcome {
    if absent(owner) {
        let owner = string_value(owner);
        return Err(type_error(&format!(
            "Cannot read properties of {owner} (reading '{name}')"
        )));
    }
    Ok(owner.field(name))
}
/// Read a member of an item that a list must have.
pub(super) fn destructured(owner: Js, name: &str) -> Outcome {
    member(owner, name)
}

pub(super) fn fallback(v: Js, default: impl FnOnce() -> Js) -> Js {
    if absent(v) { default() } else { v }
}
pub(super) fn write(v: Js, name: &str, item: Js) -> Js {
    spread(v, object([(name, item)]))
}
pub(super) fn mapped(v: Js, mut apply: impl FnMut(u32, Js) -> Outcome) -> Outcome {
    let out = array();
    for place in 0..length(v) {
        append(out, apply(place, at(v, place))?)
    }
    Ok(out)
}
/// The items of a list with their places.
pub(super) fn populated(v: Js) -> impl Iterator<Item = (u32, Js)> {
    (0..length(v)).map(move |place| (place, at(v, place)))
}
/// Whether a value has this member. No plain value inherits one.
pub(super) fn has(v: Js, name: Js) -> bool {
    own(v, name)
}
pub(super) fn wrap(v: Js) -> Js {
    object([("value", v)])
}
/// A record with this one member.
pub(super) fn keyed(name: Js, item: Js) -> Js {
    let out = fresh();
    define(out, name, item);
    out
}
pub(super) fn copy(v: Js) -> Js {
    spread(v, NONE)
}
/// Add the items of a list to another one. No other value has items to add.
pub(super) fn extend_array(out: Js, items: Js) {
    if is_array(items) {
        for item in entries(items) {
            append(out, item)
        }
    }
}
/// Add the items of a list to another one.
pub(super) fn extend(out: Js, items: Js) {
    extend_array(out, items)
}
pub(super) fn valid_node(v: Js) -> bool {
    is_object(v) && is_string(v.field("type"))
}
/// The last part of a name with dots. Any other value stays as it is.
pub(super) fn last_name(v: Js) -> Js {
    if !is_string(v) {
        return v;
    }
    let name = string_value(v);
    text(name.rsplit('.').next().unwrap_or_default())
}
pub(super) fn single(operation: Js, item: Js) -> Outcome {
    callback(operation, &[item])
}
pub(super) fn pair(operation: Js, first: Js, second: Js) -> Outcome {
    callback(operation, &[first, second])
}
pub(super) fn triple(operation: Js, first: Js, second: Js, third: Js) -> Outcome {
    callback(operation, &[first, second, third])
}
/// Two texts as one, or the sum of two numbers.
pub(super) fn add(a: Js, b: Js) -> Js {
    if is_number(a) && is_number(b) {
        numeric(as_number(a) + as_number(b))
    } else {
        joined(&[a, b])
    }
}
pub(super) fn field_name(a: Js, separator: &str, b: Js) -> Js {
    joined(&[a, text(separator), b])
}
