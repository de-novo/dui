//! Resolve the facts around an element. Existing readers use numbered handle
//! slots, so each one runs through `enter` with a handle table of its own.
//! `bind` gives a Rust operation to a caller as a live JS function.
use super::builtins::{enter, global, missing, nil, parse, raised as failure, serialize};
use super::*;
use crate::views::live;
mod choices;
mod easing;
mod modules;
mod platforms;
mod scroll;
mod stopped;
mod surrounded;
mod tint;
mod views;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn assign(target: Js, source: Js);
}
fn absent(v: Js) -> bool {
    v == NONE || null(v)
}
fn or(v: Js, other: Js) -> Js {
    if absent(v) { other } else { v }
}
fn node(v: Js) -> bool {
    is_object(v) && !is_array(v)
}
/// Join the parts as JS strings, which also keeps lone surrogates.
fn joined(parts: &[Js]) -> Js {
    parts
        .iter()
        .fold(text(""), |all, &part| add(all, js_string(part)))
}
fn type_error(message: &str) -> Js {
    failure("TypeError", text(message))
}
fn is_missing(failed: Js) -> bool {
    builtins::is_missing(failed.field("error"))
}
/// Read a member. A missing owner fails as it does in JS.
fn member(owner: Js, key: &str) -> Outcome {
    if absent(owner) {
        let owner = string_value(js_string(owner));
        return Err(type_error(&format!(
            "Cannot read properties of {owner} (reading '{key}')"
        )));
    }
    Ok(owner.field(key))
}
/// Read a member of a destructured callback argument.
fn destructured(owner: Js, key: &str) -> Outcome {
    if absent(owner) {
        let name = string_value(js_string(owner));
        let source = if null(owner) {
            "object null"
        } else {
            "undefined"
        };
        return Err(type_error(&format!(
            "Cannot destructure property '{key}' of '{source}' as it is {name}."
        )));
    }
    Ok(owner.field(key))
}
/// Map the present members. `source` names the list in a failure.
fn mapped(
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
            set(out, key, apply(i, at(items, i))?)
        }
    }
    Ok(out)
}
/// Enter a reader that answers with `{value}` or `{failed, error}`.
fn replied(operation: &str, args: &[Js]) -> Outcome {
    let reply = enter(operation, args)?;
    if reply.yes("failed") {
        Err(reply)
    } else {
        Ok(reply.field("value"))
    }
}
/// Enter a reader that marks a gap or a failure on its result.
fn checked(operation: &str, args: &[Js]) -> Outcome {
    let out = enter(operation, args)?;
    if out.yes("failed") {
        return Err(out);
    }
    if out.yes("missing") {
        return Err(missing(out.field("missing")));
    }
    Ok(out)
}
fn bind(operation: &str, held: Js) -> Js {
    builtins::bound(&format!("around.{operation}"), &[held])
}
/// One live function for each name. All of them share the same `kit`.
fn rules(operation: &str, kit: Js, names: &[&str]) -> Js {
    let out = fresh();
    for name in names {
        set(out, text(name), bind(operation, list(&[text(name), kit])))
    }
    out
}
/// Ask the native converter directly. JSON keeps the limits of the wire.
fn native(request: Js) -> Outcome {
    let wire = string_value(serialize(request)?);
    let reply = crate::REGISTER.with(|register| {
        let register = register.as_ref().ok()?;
        crate::convert(register, wire.as_bytes()).ok()
    });
    match reply.and_then(|bytes| String::from_utf8(bytes).ok()) {
        Some(reply) if !reply.is_empty() => parse(text(&reply)),
        Some(_) | None => Err(failure("Error", text("Invalid native-map tool request"))),
    }
}
fn asked(kind: &str, action: Js, value: Js) -> Outcome {
    native(object([(kind, action), ("value", value)]))
}
fn appearance(family: Js, value: Js) -> Outcome {
    let action = object([("family", family)]);
    Ok(or(asked("resolution", action, value)?, NONE))
}
fn placement(kind: &str, name: Js, value: Js) -> Outcome {
    let result = asked("placement", object([(kind, name)]), value)?;
    if result.yes("error") {
        return Err(missing(result.field("error")));
    }
    Ok(result)
}
fn selection(kind: &str, name: Js, value: Js) -> Outcome {
    let select = object([("select", object([(kind, name)]))]);
    let plan = asked("android", select, value)?.field("output");
    if plan.yes("error") {
        return Err(missing(plan.field("error")));
    }
    Ok(plan)
}
/// Run a rule. `held` is what the caller bound to it, and `args` are what the
/// host gives when it calls the rule.
pub(super) fn run(op: &str, held: Js, args: Js) -> Outcome {
    let a = at(args, 0);
    match op {
        "missing" => Err(missing(a)),
        "table" => Ok(get(held.field("platforms"), a).field(&string_value(held.field("key")))),
        "plan" => views::plan(a, at(args, 1), at(args, 2), &mut None),
        _ => {
            let (family, name) = op.split_once('.').unwrap_or((op, ""));
            match family {
                "views" => views::apply(name, held, a),
                "choices" => choices::apply(name, a),
                "scroll" => scroll::apply(name, held, args),
                "platforms" => platforms::apply(name, held, a),
                "surrounded" => surrounded::apply(name, held, args),
                "modules" => modules::apply(name, held, args),
                _ => Err(failure("Error", text("Unknown surrounding operation"))),
            }
        }
    }
}
/// The rules that other converters ask for by name, without anything bound.
pub(super) fn moment(op: &str, a: Js, b: Js, c: Js) -> Outcome {
    match op {
        "eased" => easing::eased(a, b),
        "tint" => tint::at_widget(a, b, c),
        "isAnimation" => stopped::is_animation(a, b).map(boolean),
        "stoppedValue" => stopped::value(a, b),
        "withStoppedValues" => stopped::widget(a, b),
        "isMissing" => Ok(boolean(builtins::is_missing(a))),
        _ => Err(failure("Error", text("Unknown surrounding operation"))),
    }
}
