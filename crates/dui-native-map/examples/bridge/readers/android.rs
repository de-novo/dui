//! Android values and their siblings. The host owns the token that says a
//! value sets nothing, because callers compare it by identity.
use super::*;
use crate::observations::Observation;
use serde_json::Value as V;
const OPTIONS: [&str; 14] = [
    "aspect",
    "axis",
    "axes",
    "backdrop",
    "base",
    "corner",
    "direction",
    "inset",
    "mode",
    "parent",
    "part",
    "side",
    "size",
    "tint",
];
fn pick<const N: usize>(value: Js, fields: [&str; N]) -> Js {
    let out = fresh();
    for key in fields {
        set(out, text(key), value.field(key))
    }
    out
}
pub(in super::super) fn value(action: Js, value: Js, binding: Js) -> Outcome {
    if truth(binding) {
        let reply = ask(object([
            ("reader", elements::declaration("write")),
            ("value", write(binding, "android", value)),
        ]))?;
        return Ok(if reply.yes("skip") {
            builtins::nothing()
        } else {
            fallback(reply, || NONE)
        });
    }
    let reply = ask(object([("android", action), ("value", value)]))?;
    Ok(if reply.is("tag", "skip") {
        builtins::nothing()
    } else {
        reply.field("output")
    })
}
/// The query names an input, or the rule member that holds its name.
fn path(query: &V, options: Js) -> Js {
    if let Some(option) = query["option"].as_str() {
        options.field(option)
    } else {
        query["path"].as_str().map_or(NONE, text)
    }
}
fn sibling(kind: Js, v: Js, unit: Js, options: Js) -> Outcome {
    let siblings = options.field("siblings");
    if !truth(siblings) {
        return Ok(NONE);
    }
    let query = Observation::AndroidSibling {
        kind: string_value(kind),
        unit: unit != NONE,
        foreground: options.is("aspect", "foreground"),
        enabled: equal(v, boolean(true)),
    }
    .reply();
    if query.is_null() {
        return Ok(NONE);
    }
    let member = if query["own"] == true {
        pair(siblings, path(&query, options), own_fact())?
    } else {
        single(siblings, path(&query, options))?
    };
    Ok(if truth(member) {
        pick(member, ["value", "unit"])
    } else {
        member
    })
}
pub(in super::super) fn convert(kind: Js, v: Js, unit: Js, options: Js, binding: Js) -> Outcome {
    let extra = sibling(kind, v, unit, options)?;
    value(
        object([("value", kind)]),
        object([
            ("value", v),
            ("unit", unit),
            ("extra", extra),
            ("options", pick(options, OPTIONS)),
        ]),
        binding,
    )
}
pub(super) fn drawable(writes: Js, items: Js) -> Outcome {
    let items = mapped(items, |_, item| {
        Ok(object([
            ("fact", item.field("fact")),
            ("part", item.field("rule").field("part")),
        ]))
    })?;
    value(
        text("drawableFields"),
        object([("entries", items), ("writes", writes)]),
        NONE,
    )
}
pub(super) fn transform(items: Js) -> Outcome {
    let items = mapped(items, |_, item| {
        Ok(object([
            ("fact", pick(item.field("fact"), ["value", "unit"])),
            ("rule", pick(item.field("rule"), ["part", "unit"])),
        ]))
    })?;
    value(text("group"), object([("entries", items)]), NONE)
}
/// JSON turns a non-finite number into `null`. Send an unreadable value.
fn observed(v: Js) -> Js {
    if is_number(v) && !finite(v) {
        fresh()
    } else {
        v
    }
}
/// The view reader requests siblings in SDK order. An observed missing
/// sibling is distinct from one that has not been requested yet.
pub(in super::super) fn view(kind: Js, v: Js, unit: Js, options: Js, binding: Js) -> Outcome {
    let siblings = options.field("siblings");
    let known = pick(
        options,
        [
            "target",
            "owner",
            "direction",
            "container",
            "axis",
            "along",
            "aspect",
            "flags",
            "edge",
        ],
    );
    let key = if equal(kind, text("showDividers")) {
        builtins::written(v)?
    } else {
        NONE
    };
    let owner = fallback(options.field("owner"), || text(""));
    set(known, text("owner"), builtins::written(owner)?);
    let seen = fresh();
    let input = object([
        ("value", observed(v)),
        ("unit", unit),
        ("seen", seen),
        ("key", key),
        ("options", known),
    ]);
    let action = object([("view", kind)]);
    loop {
        let result = value(action, input, binding)?;
        if equal(result, builtins::nothing()) {
            return Ok(result);
        }
        if result.yes("error") {
            return Err(builtins::raised("TypeError", result.field("error")));
        }
        let name = result.field("ask");
        if !truth(name) {
            return Ok(result);
        }
        let query = Observation::ViewSibling {
            name: string_value(name),
        }
        .reply();
        let member = if absent(siblings) {
            NONE
        } else {
            pair(siblings, path(&query, options), own_fact())?
        };
        let found = if truth(member) {
            object([
                ("value", observed(member.field("value"))),
                ("unit", member.field("unit")),
            ])
        } else {
            builtins::nil()
        };
        set(seen, name, found)
    }
}
