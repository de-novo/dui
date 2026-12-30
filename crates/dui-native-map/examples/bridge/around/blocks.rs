//! Expand state blocks in source order. Only scalar observations cross the
//! serialized planning port. Provenance, owners and nested SDK data stay live.
use super::*;

fn scalar(v: Js) -> Js {
    let kind = builtins::kind(v);
    if equal(kind, text("bigint")) || is_number(v) && !finite(v) {
        return if truth(v) { fresh() } else { builtins::nil() };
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
fn states(around: Js, platform: Js, table: Js) -> Outcome {
    let observed = array();
    let members = table.field("members");
    let custom = table.field("custom");
    for fact in entries(around) {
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
    operation(
        "plans.control",
        &[
            text("states"),
            object([
                ("facts", table.field("facts")),
                ("members", members),
                ("custom", custom),
                ("around", observed),
            ]),
        ],
    )
}
fn holds(table: Js, rule: Js, input: Js, known: Js) -> Outcome {
    let active = input.field("active");
    let key = if rule.yes("byKey") && active == NONE {
        input.field("key")
    } else {
        NONE
    };
    let name = if key == NONE || is_string(key) {
        last_name(key)
    } else {
        // A key of another type has no name.
        member(key, "split")?;
        return Err(type_error("path.split is not a function"));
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
    operation("plans.control", &[text("block"), request])
}
fn problem(fact: Js, message: Js) -> Js {
    spread(fact, object([("value", NONE), ("problem", message)]))
}
/// The facts around the element, with the tables of the states and what they say.
struct States {
    world: Js,
    around: Js,
    known: Vec<(Js, Js)>,
}
fn visit(fact: Js, cache: &mut States, out: Js) -> Result<(), Js> {
    let platform = fact.field("platform");
    let table = surrounded::table(cache.world, "states", platform);
    if !truth(table) {
        append(out, fact);
        return Ok(());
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
                visit(spread(base, child), cache, nested)?
            }
            append(
                out,
                spread(fact, wrap(spread(input, object([("facts", nested)])))),
            )
        } else {
            append(out, fact)
        }
        return Ok(());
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
        return Ok(());
    }
    let known = if let Some((_, known)) = cache.known.iter().find(|(p, _)| equal(*p, platform)) {
        *known
    } else {
        let known = states(cache.around, platform, table)?;
        cache.known.push((platform, known));
        known
    };
    let result = holds(table, block, input, known)?;
    if result.yes("problem") {
        append(out, problem(fact, result.field("problem")));
        return Ok(());
    }
    if truth(result) {
        set(base, text("from"), fact.field("from"));
        for k in ["on", "owner"] {
            if fact.yes(k) {
                set(base, text(k), fact.field(k))
            }
        }
        for child in entries(inner) {
            visit(spread(base, child), cache, out)?
        }
    }
    Ok(())
}
/// The facts with those of each block whose state the element has.
pub(super) fn expanded(world: Js, facts: Js, around: Js) -> Outcome {
    let out = array();
    let mut cache = States {
        world,
        around,
        known: Vec::new(),
    };
    for fact in entries(facts) {
        visit(fact, &mut cache, out)?
    }
    Ok(out)
}
