//! Expand state blocks in source order. Only scalar observations cross the
//! serialized planning port. Provenance, owners and nested SDK data stay live.
use super::*;

fn scalar(v: Js) -> Js {
    let kind = apply_one(Js(4).field("kind"), v);
    if equal(kind, text("bigint")) || is_number(v) && !finite(v) {
        return if truth(v) { fresh() } else { Js(5) };
    }
    if truth(v) && (is_object(v) || equal(kind, text("function")) || equal(kind, text("symbol"))) {
        fresh()
    } else {
        v
    }
}
fn value(v: Js) -> Js {
    let result = v.field("result");
    if result == NONE || null(result) {
        v
    } else {
        result
    }
}
fn states(platform: Js, table: Js) -> Js {
    let observed = array();
    let members = table.field("members");
    let custom = table.field("custom");
    for fact in entries(Js(2)) {
        let path = fact.field("path");
        if !equal(fact.field("platform"), platform) || !is_string(path) {
            continue;
        }
        let v = value(fact.field("value"));
        let items = if includes(members, path) || includes(custom, path) {
            let rows = array();
            for key in v.fields() {
                append(rows, list(&[key, scalar(get(v, key))]))
            }
            rows
        } else {
            NONE
        };
        append(
            observed,
            object([("path", path), ("value", scalar(v)), ("members", items)]),
        )
    }
    apply_pair(
        Js(4).field("plan"),
        text("states"),
        object([
            ("facts", table.field("facts")),
            ("members", members),
            ("custom", custom),
            ("around", observed),
        ]),
    )
}
fn holds(table: Js, rule: Js, input: Js, known: Js) -> Js {
    let active = input.field("active");
    let key = if rule.yes("byKey") && active == NONE {
        input.field("key")
    } else {
        NONE
    };
    let name = if key == NONE || is_string(key) {
        last_name(key)
    } else {
        apply_one(Js(4).field("lastName"), key)
    };
    let request = object([
        ("rule", rule),
        ("keys", table.field("keys")),
        ("facts", table.field("facts")),
        ("known", known),
        ("key", key),
        ("keyName", name),
        ("active", scalar(value(active))),
    ]);
    apply_pair(Js(4).field("plan"), text("block"), request)
}
fn problem(fact: Js, message: Js) -> Js {
    spread(fact, object([("value", NONE), ("problem", message)]))
}
fn visit(fact: Js, cache: &mut Vec<(Js, Js)>, out: Js) {
    let platform = fact.field("platform");
    let table = apply_one(Js(3), platform);
    if !truth(table) {
        append(out, fact);
        return;
    }
    let path = fact.field("path");
    let input = fact.field("value");
    let inner = input.field("facts");
    let blocks = table.field("blocks");
    let block = if truth(blocks) && own(blocks, path) {
        get(blocks, path)
    } else {
        NONE
    };
    let base = object([("platform", platform)]);
    if !truth(block) {
        if is_array(inner) {
            let nested = array();
            for child in entries(inner) {
                visit(spread(base, child), cache, nested)
            }
            append(
                out,
                spread(fact, wrap(spread(input, object([("facts", nested)])))),
            )
        } else {
            append(out, fact)
        }
        return;
    }
    if !is_array(inner) {
        append(
            out,
            problem(
                fact,
                add(
                    js_string(path),
                    text(
                        " is code of the app, and the facts do not include the properties it sets",
                    ),
                ),
            ),
        );
        return;
    }
    let known = if let Some((_, known)) = cache.iter().find(|(p, _)| equal(*p, platform)) {
        *known
    } else {
        let known = states(platform, table);
        cache.push((platform, known));
        known
    };
    let result = holds(table, block, input, known);
    if result.yes("problem") {
        append(out, problem(fact, result.field("problem")));
        return;
    }
    if truth(result) {
        set(base, text("from"), fact.field("from"));
        for k in ["on", "owner"] {
            if fact.yes(k) {
                set(base, text(k), fact.field(k))
            }
        }
        for child in entries(inner) {
            visit(spread(base, child), cache, out)
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn state_blocks() -> u32 {
    let out = array();
    let mut cache = Vec::new();
    for fact in entries(Js(1)) {
        visit(fact, &mut cache, out)
    }
    out.0
}
