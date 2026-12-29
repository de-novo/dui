//! Resolve the facts around an element. Existing readers use numbered handle
//! slots, so each one runs through `enter` with a handle table of its own.
//! `bind` gives a Rust operation to a caller as a live JS function.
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
fn host(key: &str) -> Js {
    Js(4).field(key)
}
fn nil() -> Js {
    host("nil")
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
fn failure(kind: &str, message: Js) -> Js {
    let error = apply_pair(host("error"), text(kind), message);
    object([("failed", boolean(true)), ("error", error)])
}
fn missing(message: Js) -> Js {
    failure("Missing", message)
}
fn type_error(message: &str) -> Js {
    failure("TypeError", text(message))
}
fn is_missing(failed: Js) -> bool {
    truth(apply_one(host("isMissing"), failed.field("error")))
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
fn enter(operation: &str, args: &[Js]) -> Outcome {
    let all = list(&[text(operation)]);
    for &arg in args {
        append(all, arg)
    }
    let reply = invoke(host("enter"), all);
    if reply.yes("failed") {
        Err(reply)
    } else {
        Ok(reply.field("value"))
    }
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
    apply_pair(host("bind"), text(operation), held)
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
    let wire = string_value(single(host("serialize"), request)?);
    let reply = crate::REGISTER.with(|register| {
        let register = register.as_ref().ok()?;
        crate::convert(register, wire.as_bytes()).ok()
    });
    match reply.and_then(|bytes| String::from_utf8(bytes).ok()) {
        Some(reply) if !reply.is_empty() => single(host("parse"), text(&reply)),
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
fn run() -> Outcome {
    let (held, args) = (Js(2), Js(3));
    let arg = |i| at(args, i);
    let (a, b, c) = (arg(0), arg(1), arg(2));
    let op = string_value(Js(1));
    match op.as_str() {
        "missing" => Err(missing(a)),
        "table" => Ok(get(held.field("platforms"), a).field(&string_value(held.field("key")))),
        "eased" => easing::eased(a, b),
        "tint" => tint::at_widget(held, a, b, c),
        "isAnimation" => stopped::is_animation(a, b).map(boolean),
        "stoppedValue" => stopped::value(held, a, b),
        "withStoppedValues" => stopped::widget(held, a, b),
        "plan" => views::plan(a, b, c, &mut None),
        _ => {
            let (family, name) = op.split_once('.').unwrap_or((op.as_str(), ""));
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
#[unsafe(no_mangle)]
pub extern "C" fn around_rule() -> u32 {
    reply(run())
}
