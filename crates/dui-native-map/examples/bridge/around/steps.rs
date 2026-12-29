//! Small steps that every rule around an element shares, on live and on plain values.
use super::*;

/// The most items that one rule writes.
const MOST_ITEMS: f64 = 65_536.;

pub(super) fn or(v: Js, other: Js) -> Js {
    if absent(v) { other } else { v }
}
pub(super) fn node(v: Js) -> bool {
    is_object(v) && !is_array(v)
}
pub(super) fn fallback(v: Js, other: impl FnOnce() -> Js) -> Js {
    if absent(v) { other() } else { v }
}
/// A record whose members a rule needs all.
pub(super) fn whole(v: Js) -> Outcome {
    if absent(v) {
        return Err(type_error("Cannot convert undefined or null to object"));
    }
    Ok(v)
}
/// Add the items of a list, and nothing for another value.
pub(super) fn extend_list(out: Js, items: Js) {
    if is_array(items) {
        for item in entries(items) {
            append(out, item)
        }
    }
}
/// The value of a record that has one, and otherwise the value itself.
pub(super) fn bare(v: Js) -> Js {
    if node(v) && length(keys(v)) == 1 && has(v, text("value")) {
        v.field("value")
    } else {
        v
    }
}
/// Map the present members. `source` names the list in a failure.
pub(super) fn mapped(
    items: Js,
    source: &str,
    method: &str,
    mut apply: impl FnMut(u32, Js) -> Outcome,
) -> Outcome {
    let out = array();
    if !is_array(items) {
        member(items, method)?;
        return Err(type_error(&format!("{source}.{method} is not a function")));
    }
    resize(out, length(items));
    for i in 0..length(items) {
        let key = numeric(f64::from(i));
        if has(items, key) {
            define(out, key, apply(i, at(items, i))?)
        }
    }
    Ok(out)
}
/// One function for each name. All of them share the same `kit`.
pub(super) fn rules(operation: &str, kit: Js, names: &[&str]) -> Js {
    let out = fresh();
    for name in names {
        set(out, text(name), bind(operation, list(&[text(name), kit])))
    }
    out
}
/// A list that holds one item several times.
pub(super) fn repeated(count: Js, item: Js) -> Outcome {
    let number = as_number(count);
    if !integer(count) || number < 0. {
        return Err(builtins::failure("RangeError", "Invalid array length"));
    }
    if number > MOST_ITEMS {
        let message = format!("{number} items are too many");
        return Err(builtins::failure("RangeError", &message));
    }
    let out = array();
    for _ in 0..number as u32 {
        append(out, item)
    }
    Ok(out)
}
pub(super) fn in_record(name: Js, args: Js) -> Result<bool, Js> {
    if is_object(args) {
        return Ok(has(args, name));
    }
    let (name, args) = (string_value(js_string(name)), string_value(js_string(args)));
    Err(type_error(&format!(
        "Cannot use 'in' operator to search for '{name}' in {args}"
    )))
}
pub(super) fn replaced(pattern: Js, key: Js) -> Outcome {
    member(pattern, "replace")?;
    let key = string_value(js_string(key));
    Ok(text(
        &string_value(js_string(pattern)).replacen('*', &key, 1),
    ))
}
/// The first three parts of a color, which can lack some.
pub(super) fn channels(color: Js) -> Outcome {
    let refusal = "observed is not iterable (cannot read property Symbol(Symbol.iterator))";
    let parts = builtins::items(color, refusal, Some(3))?;
    Ok(list(&[at(parts, 0), at(parts, 1), at(parts, 2)]))
}
pub(super) fn is_negative_zero(v: Js) -> bool {
    let number = as_number(v);
    is_number(v) && number == 0. && number.is_sign_negative()
}
/// The number of a value or of its `value` member. `name` is what the reason calls it.
pub(super) fn number(v: Js, name: Js) -> Outcome {
    let scalar = if is_object(v) { v.field("value") } else { v };
    if finite(scalar) {
        return Ok(scalar);
    }
    let name = string_value(js_string(name));
    Err(missing(text(&format!("{name} is not one number"))))
}
/// Ask the shipped crate for one kind of plan.
pub(super) fn asked(kind: &str, action: Js, value: Js) -> Outcome {
    native(object([(kind, action), ("value", value)]))
}
pub(super) fn appearance(family: Js, value: Js) -> Outcome {
    let action = object([("family", family)]);
    Ok(or(asked("resolution", action, value)?, NONE))
}
pub(super) fn placement(kind: &str, name: Js, value: Js) -> Outcome {
    let result = asked("placement", object([(kind, name)]), value)?;
    if result.yes("error") {
        return Err(missing(result.field("error")));
    }
    Ok(result)
}
pub(super) fn selection(kind: &str, name: Js, value: Js) -> Outcome {
    let select = object([("select", object([(kind, name)]))]);
    let plan = asked("android", select, value)?.field("output");
    if plan.yes("error") {
        return Err(missing(plan.field("error")));
    }
    Ok(plan)
}
/// What a rule gets: itself, the facts that it reads, and readers of the others.
#[derive(Clone, Copy)]
pub(super) struct Context(pub(super) Js);
impl Context {
    pub(super) fn field(self, name: &str) -> Js {
        self.0.field(name)
    }
    pub(super) fn rule(self, name: &str) -> Js {
        self.field("rule").field(name)
    }
    /// The first fact that the rule reads.
    pub(super) fn first(self) -> Js {
        at(self.field("read"), 0)
    }
    /// The last fact that the rule reads.
    pub(super) fn last(self) -> Js {
        entries(self.field("read")).next_back().unwrap_or(NONE)
    }
    pub(super) fn given(self, name: &str) -> Outcome {
        single(self.field("given"), text(name))
    }
    pub(super) fn near(self, name: &str) -> Outcome {
        single(self.field("near"), text(name))
    }
    /// A fact around the element. `what` is how a missing one is named in the reason.
    pub(super) fn read(self, name: Js, what: &str) -> Outcome {
        pair(self.field("around"), name, text(what))
    }
    pub(super) fn around(self, name: &str, what: &str) -> Outcome {
        self.read(self.rule(name), what)
    }
    /// A fact of the element that the rule writes.
    pub(super) fn like(self, name: Js, value: Js) -> Outcome {
        pair(self.field("like"), name, value)
    }
    pub(super) fn write(self, name: Js, value: Js, more: Js) -> Outcome {
        triple(self.field("like"), name, value, more)
    }
}
