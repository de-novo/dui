//! Resolve only SDK names. Bounded inspection keeps malformed input local to
//! the owning fact and preserves identity on facts with no named values.
use super::*;
mod recipes;
mod shapes;
fn appearance(env: Js) -> Js {
    object([
        ("colorScheme", env.field("colorScheme")),
        ("contrast", env.field("contrast")),
        ("level", env.field("level")),
        ("accentColor", env.field("accentColor")),
    ])
}
fn mentions(v: Js, depth: u32) -> bool {
    is_object(v)
        && depth < 24
        && (is_string(v.field("api")) || v.fields().any(|k| mentions(get(v, k), depth + 1)))
}
fn well_formed(v: Js) -> Result<bool, Js> {
    Ok(truth(builtins::method(v, "isWellFormed", &[])?))
}
fn readable(v: Js, depth: u32) -> Result<bool, Js> {
    if !is_object(v) {
        return if is_string(v) {
            well_formed(v)
        } else {
            Ok(!equal(builtins::kind(v), text("bigint")))
        };
    }
    if depth > 96 {
        return Ok(false);
    }
    for key in v.fields() {
        if !well_formed(key)? || !readable(get(v, key), depth + 1)? {
            return Ok(false);
        }
    }
    Ok(true)
}
fn checked(fact: Js) -> Outcome {
    if readable(fact.field("value"), 0)? && readable(fact.field("environment"), 0)? {
        return Ok(fact);
    }
    let reason = text("Unreadable SDK value");
    let rest = builtins::without(fact, list(&[text("environment")]))?;
    Ok(spread(
        spread(rest, issue(reason)?),
        object([("problem", reason)]),
    ))
}
fn problem(fact: Js) -> Outcome {
    let value = fact.field("value");
    let direct = marked(value)?;
    if truth(direct) {
        return Ok(direct);
    }
    if record(value) {
        for k in value.fields() {
            let reason = marked(get(value, k).field("value"))?;
            if truth(reason) {
                return Ok(reason);
            }
        }
    }
    Ok(NONE)
}
fn only(v: Js, names: &[Js]) -> Result<bool, Js> {
    content::readers::names::only(v, list(names))
}
fn arg(item: Js, platform: Js, env: Js, depth: u32) -> Outcome {
    let v = item.field("value");
    if record(v) && is_string(v.field("api")) && item.field("unit") == NONE {
        if depth > 16 || !only(v, &[text("api"), text("args")])? {
            return issue(text("Unreadable SDK value"));
        }
        return named(v, platform, env, depth);
    }
    Ok(spread(item, wrap(resolve(v, platform, env, depth)?)))
}
fn inner(item: Js, platform: Js, env: Js, depth: u32) -> Outcome {
    if record(item) {
        let wrapped = own(item, text("value"));
        if is_string(item.field("api")) && !wrapped {
            return Ok(arg(wrap(item), platform, env, depth)?.field("value"));
        }
        if wrapped && only(item, &[text("value"), text("unit")])? {
            return arg(item, platform, env, depth);
        }
    }
    resolve(item, platform, env, depth)
}
fn resolve(v: Js, platform: Js, env: Js, depth: u32) -> Outcome {
    if depth > 16 || !is_object(v) || tag(v)? != NONE || marked(v)? != NONE {
        return Ok(v);
    }
    if is_array(v) {
        let out = array();
        resize(out, length(v));
        for i in 0..length(v) {
            let key = numeric(f64::from(i));
            if has(v, key) {
                set(out, key, inner(at(v, i), platform, env, depth + 1)?)
            }
        }
        for item in entries(out) {
            if truth(marked(item)?) {
                return Ok(item);
            }
        }
        return Ok(out);
    }
    let out = fresh();
    for k in v.fields() {
        define(out, k, inner(get(v, k), platform, env, depth + 1)?)
    }
    Ok(out)
}
fn named(value: Js, platform: Js, env: Js, depth: u32) -> Outcome {
    let args = if value.field("args") == NONE {
        fresh()
    } else {
        value.field("args")
    };
    let mut fields = vec![];
    let arguments = if record(args) {
        let items = array();
        for name in args.fields() {
            let arg = get(args, name);
            fields.push((name, arg));
            append(
                items,
                if record(arg) {
                    keys(arg)
                } else {
                    builtins::nil()
                },
            )
        }
        items
    } else {
        NONE
    };
    let result = request(
        "named",
        object([
            ("api", value.field("api")),
            ("platform", platform),
            ("environment", appearance(env)),
            ("arguments", arguments),
        ]),
    )?;
    if result.yes("reason") {
        return issue(result.field("reason"));
    }
    if result.yes("colors") {
        let colors = array();
        for color in entries(result.field("colors")) {
            append(colors, typed(text("color"), color, NONE)?.field("value"))
        }
        return Ok(wrap(colors));
    }
    let entry = result.field("entry");
    let next = depth + as_number(result.field("depth")) as u32 + 1;
    if !truth(entry) {
        let kind = result.field("type");
        let v = result.field("value");
        let unit = result.field("unit");
        if truth(kind) {
            return typed(kind, resolve(v, platform, env, next)?, unit);
        }
        return Ok(object([("value", v), ("unit", unit)]));
    }
    let given = single(builtins::global("Object").field("create"), builtins::nil())?;
    for (i, (name, item)) in fields.into_iter().enumerate() {
        if equal(numeric(i as f64), result.field("invalid")) {
            return issue(add(text("Unreadable arguments of "), result.field("api")));
        }
        let resolved = arg(item, platform, env, next)?;
        let reason = marked(resolved.field("value"))?;
        if truth(reason) {
            return issue(reason);
        }
        define(given, name, resolved)
    }
    let bound = bind(entry, given)?;
    let context = spread(
        entry.field("options"),
        object([
            ("written", args),
            ("platform", platform),
            ("environment", env),
        ]),
    );
    let made = recipes::make(entry.field("make"), bound, context)?;
    if absent(made) {
        issue(add(text("Unresolved arguments of "), result.field("api")))
    } else {
        Ok(made)
    }
}
fn fact(input: Js) -> Outcome {
    if !mentions(input.field("value"), 0) {
        return Ok(input);
    }
    let valid = checked(input)?;
    if !equal(valid, input) {
        return Ok(valid);
    }
    let env = input.field("environment");
    let item = object([
        ("value", input.field("value")),
        ("unit", input.field("unit")),
    ]);
    let result = arg(
        item,
        input.field("platform"),
        if absent(env) { fresh() } else { env },
        0,
    )?;
    let out = spread(input, wrap(result.field("value")));
    let unit = result.field("unit");
    if unit == NONE {
        builtins::without(out, list(&[text("unit")]))
    } else {
        set(out, text("unit"), unit);
        Ok(out)
    }
}
pub(super) fn apply(op: &str, v: Js, edges: Js) -> Outcome {
    match op {
        "entries" => recipes::catalog(),
        "tags" => tags(v, array(), array()),
        "checked" => {
            if mentions(v.field("value"), 0) {
                checked(v)
            } else {
                Ok(v)
            }
        }
        "problem" => problem(v),
        "clear" => {
            let given = object([("by", v), ("edges", edges)]);
            content::actions::prepared_value(text("clear"), given)
        }
        "resolve" => {
            let out = array();
            resize(out, length(v));
            for i in 0..length(v) {
                let key = numeric(f64::from(i));
                if has(v, key) {
                    set(out, key, fact(at(v, i))?)
                }
            }
            Ok(out)
        }
        _ => Err(content::actions::unknown(op)),
    }
}

// Inspect tags while the live SDK WeakMaps still contain their owners.
fn tags(value: Js, path: Js, rows: Js) -> Outcome {
    if is_object(value) {
        let kind = tag(value)?;
        let reason = marked(value)?;
        if truth(kind) || truth(reason) {
            append(rows, list(&[path, kind, reason]))
        }
        for key in value.fields() {
            let next = array();
            for part in entries(path) {
                append(next, part)
            }
            append(next, key);
            tags(get(value, key), next, rows)?;
        }
    }
    Ok(rows)
}
