//! Bind SDK arguments one write at a time. Sibling callbacks run only
//! after earlier writes have accepted their values.
use super::*;
pub(in super::super) fn optional(fact: Js) -> Outcome {
    let value = fact.field("value");
    if fact.yes("problem")
        || fact.field("unit") != NONE
        || (!is_object(value) && !null(value))
        || is_array(value)
    {
        return Ok(fact);
    }
    let rule = rule(input(fact))?;
    if !rule.yes("emptyIsAbsent") {
        return Ok(fact);
    }
    let valid = truth(readers::names::fits(rule.field("input"), value)?);
    let args = array();
    let mut undefined = false;
    for key in fallback(value, fresh).fields() {
        let arg = get(value, key);
        undefined |= arg == NONE;
        let empty = null(arg)
            || readers::names::only(arg, list(&[text("value")]))? && null(arg.field("value"));
        append(args, boolean(empty))
    }
    let observation = object([
        ("null", boolean(null(value))),
        ("undefined", boolean(undefined)),
        ("valid", boolean(valid)),
        ("args", args),
    ]);
    let action = actions::resolved(text("optional"), observation)?;
    Ok(if equal(action, text("drop")) {
        write(fact, "dropped", boolean(true))
    } else if equal(action, text("invalid")) {
        write(fact, "value", NONE)
    } else {
        fact
    })
}
fn primitive(v: Js) -> Js {
    if is_object(v) || equal(type_of(v), text("function")) || is_number(v) && !finite(v) {
        fresh()
    } else {
        v
    }
}
fn values(args: Js) -> Outcome {
    let out = fresh();
    for key in args.fields() {
        let v = get(args, key).field("value");
        let value = if is_array(v) {
            mapped(v, |_, x| Ok(primitive(x)))?
        } else {
            primitive(v)
        };
        define(out, key, wrap(value))
    }
    Ok(out)
}
/// Ask for another input of the element, when the fact can name one.
fn other_input(fact: Js, args: &[Js]) -> Outcome {
    let ask = fact.field("siblings");
    if absent(ask) {
        return Ok(NONE);
    }
    builtins::called_on(ask, fact, args)
}
fn bind(rule: Js, fact: Js) -> Outcome {
    let value = fact.field("value");
    let unit = fact.field("unit");
    let named = if is_object(value) && !is_array(value) {
        value
    } else {
        fresh()
    };
    let mut valid = truth(readers::names::fits(rule.field("input"), value)?);
    if valid {
        let keys = list(&[text("value"), text("unit")]);
        for name in named.fields() {
            let arg = get(named, name);
            if !readers::names::only(arg, keys)? || !own(arg, text("value")) {
                valid = false;
                break;
            }
        }
    }
    let request = object([
        ("rule", rule),
        ("args", values(named)?),
        ("unit", boolean(unit != NONE)),
        ("absent", boolean(absent(value))),
        ("undefined", boolean(value == NONE)),
        ("valid", boolean(valid)),
    ]);
    let plan = actions::resolved(text("arguments"), request)?;
    if !truth(plan) {
        return Ok(NONE);
    }
    Ok(if plan.is("status", "whole") {
        object([("", object([("value", value), ("unit", unit)]))])
    } else {
        spread(named, plan.field("changed"))
    })
}
fn observe(write: Js, args: Js, fact: Js) -> Result<(Js, Js), Js> {
    let by = write.field("by");
    let key = by.field("input");
    let source = if equal(key, text("@parent")) {
        let parent = fact.field("parent");
        if truth(parent) { wrap(parent) } else { parent }
    } else if truth(key) {
        other_input(fact, &[key])?
    } else {
        key
    };
    let sibling = if truth(by) {
        let value = source.field("value");
        object([
            ("missing", boolean(source == NONE)),
            ("key", builtins::written(value)?),
            ("exact", if is_string(value) { value } else { NONE }),
            (
                "plain",
                boolean(!source.yes("problem") && source.field("unit") == NONE),
            ),
        ])
    } else {
        by
    };
    let arg = get(args, fallback(write.field("field"), || text("")));
    let same = |other: Js| {
        boolean(
            truth(other)
                && equal(other.field("value"), arg.field("value"))
                && equal(other.field("unit"), arg.field("unit")),
        )
    };
    let paired = if write.yes("equalInput")
        && fact.field("direction") == NONE
        && truth(arg)
        && !write.yes("fields")
    {
        let own = object([("own", boolean(true))]);
        other_input(fact, &[write.field("equalInput"), own])?
    } else {
        NONE
    };
    let owner = fact.field("owner");
    Ok((
        source,
        object([
            ("owner", if is_string(owner) { owner } else { NONE }),
            ("sibling", sibling),
            ("direction", fact.field("direction")),
            ("swapSides", swapped(fact)),
            ("equal", same(get(args, write.field("equal")))),
            ("equalInput", same(paired)),
        ]),
    ))
}
fn argument(plan: Js, args: Js) -> Js {
    let arg = plan.field("argument");
    let roles = arg.field("roles");
    if !truth(roles) {
        return if arg.yes("always") {
            wrap(boolean(true))
        } else {
            get(args, arg.field("field"))
        };
    }
    let values = copy(plan.field("write").field("defaults"));
    for key in roles.fields() {
        define(values, key, get(args, get(roles, key)))
    }
    wrap(values)
}
/// The writes of a rule and the names of those that have no value. Nothing when one of them
/// cannot be read.
pub(super) fn compound(rule: Js, fact: Js) -> Result<Option<(Js, Js)>, Js> {
    let input = rule.field("input");
    if rule.yes("list") && is_array(fact.field("value")) {
        let options = rule.field("list");
        let result = convert::value(
            options.field("kind"),
            fact.field("value"),
            fact.field("unit"),
            options,
            object([("input", input), ("list", boolean(true))]),
            NONE,
        )?;
        return Ok(truth(result).then(|| (list(&[result]), array())));
    }
    let args = bind(rule, fact)?;
    if args == NONE {
        return Ok(None);
    }
    let observed = values(args)?;
    let results = array();
    let sources = array();
    let steps = array();
    for (i, declared) in populated(rule.field("writes")) {
        let (source, items) = observe(declared, args, fact)?;
        append(sources, source);
        let request = spread(
            object([
                ("input", input),
                ("index", numeric(f64::from(i))),
                ("args", observed),
            ]),
            items,
        );
        let plan = declare("bind", request, false)?;
        if !truth(plan) {
            return Ok(None);
        }
        if plan.yes("step") {
            append(steps, plan.field("step"));
            continue;
        }
        let write = plan.field("write");
        let selection = plan.field("selection");
        let arg = argument(plan, args);
        let v = arg.field("value");
        let options = spread(write, convert::options(fact));
        let result = convert::value(
            write.field("kind"),
            v,
            arg.field("unit"),
            options,
            selection,
            plan.field("observation"),
        )?;
        if result.yes("style") {
            let style = result.field("style");
            append(
                steps,
                object([
                    ("property", style.field("property")),
                    ("precedence", result.field("precedence")),
                    ("default", result.field("default")),
                    ("value", style.field("value")),
                    ("component", plan.field("component")),
                ]),
            );
            append(results, result)
        } else {
            let key = if !truth(result) && plan.yes("checkKey") {
                builtins::written(v)?
            } else {
                NONE
            };
            let missed = declare(
                "missed",
                object([
                    ("selection", selection),
                    ("inert", boolean(equal(result, builtins::nothing()))),
                    ("key", key),
                ]),
                false,
            )?;
            if !truth(missed) {
                return Ok(None);
            }
            append(steps, missed)
        }
    }
    let plan = declare(
        "finish",
        object([("input", input), ("steps", steps), ("args", observed)]),
        false,
    )?;
    if !truth(plan) {
        return Ok(None);
    }
    let kept = mapped(plan.field("kept"), |_, item| {
        let result = get(results, item.field("index"));
        if result.yes("default") {
            set(result, text("precedence"), numeric(f64::NEG_INFINITY))
        }
        if item.field("component") != NONE {
            set(
                result,
                text("component"),
                get(sources, item.field("component")),
            )
        }
        Ok(result)
    })?;
    Ok(Some((kept, plan.field("missing"))))
}
