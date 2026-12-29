//! Facts whose meaning depends on what stands around the element: the safe
//! area, the keyboard, the direction of the text, or another fact of the same
//! element. rules/input/native-surroundings.v1.json says which rule reads which
//! inputs. A rule puts facts that the registry converts in their place. What is
//! not given is an error with its name, never a guess.
use super::*;

/// The registry with every live rule, held by the caller between calls.
fn world(modules: Js, platforms: Js, ports: Js) -> Outcome {
    let registry = enter("surrounding_index", &[modules, platforms])?;
    if registry.yes("duplicate") {
        let message = joined(&[text("Two rules are called "), registry.field("duplicate")]);
        return Err(failure("Error", message));
    }
    let choices = fresh();
    for group in [
        ports.field("appleChoices"),
        ports.field("composeChoices"),
        choices::flutter(),
    ] {
        assign(choices, group)
    }
    let table = |key: &str| {
        let held = object([("platforms", platforms), ("key", text(key))]);
        bind("table", held)
    };
    Ok(object([
        ("platforms", platforms),
        ("index", registry.field("index")),
        ("operations", registry.field("operations")),
        ("selection", spread(ports, object([("choices", choices)]))),
        (
            "blocks",
            spread(
                ports,
                object([("lastName", bind("surrounded.lastName", NONE))]),
            ),
        ),
        ("states", table("states")),
        ("values", table("values")),
        ("gtkValues", ports.field("gtkValues")),
        ("lookup", ports.field("lookup")),
    ]))
}
fn blocks(world: Js, facts: Js, around: Js, tables: Js) -> Outcome {
    let ports = world.field("blocks");
    enter("state_blocks", &[facts, around, tables, ports, nil()])
}
/// Read a surrounding fact of one platform by any of its names.
fn reader(world: Js, platform: Js, around: Js) -> Js {
    let held = list(&[world, platform, around]);
    let read = bind("surrounded.read", held);
    let optional = object([("ifGiven", bind("surrounded.ifGiven", held))]);
    assign(read, optional);
    read
}
fn find(held: Js, names: Js) -> Outcome {
    let (world, platform, around) = (at(held, 0), at(held, 1), at(held, 2));
    let screen = get(world.field("platforms"), platform).field("screen");
    let ports = world.field("blocks");
    enter(
        "surrounding_read",
        &[platform, around, names, screen, ports, nil()],
    )
}
fn read(held: Js, names: Js, what: Js) -> Outcome {
    let result = find(held, names)?;
    if !has(result, text("missing")) {
        return Ok(result.field("value"));
    }
    Err(missing(joined(&[
        text("It depends on "),
        what,
        text(", and the facts around the element do not include "),
        result.field("missing"),
    ])))
}
fn problem_of(failed: Js) -> Outcome {
    if is_missing(failed) {
        Ok(failed.field("error").field("message"))
    } else {
        Err(failed)
    }
}
/// Select the SDK values. A fact without one keeps the reason.
fn chosen(world: Js, facts: Js, around: Js) -> Outcome {
    let readers = bind("surrounded.reader", list(&[world, around]));
    let (values, choices) = (world.field("values"), world.field("selection"));
    mapped(facts, "facts", "map", |_, fact| {
        let picked = enter("surrounding_pick", &[fact, values, readers, choices, nil()]);
        let problem = match picked {
            Ok(result) if !result.yes("problem") => return Ok(result.field("value")),
            Ok(result) => js_string(result.field("problem")),
            Err(failed) => problem_of(failed)?,
        };
        Ok(spread(
            fact,
            object([("value", NONE), ("problem", problem)]),
        ))
    })
}
fn named(facts: Js, name: Js, whole: bool) -> Outcome {
    enter("surrounding_named", &[facts, name, boolean(whole)])
}
/// Run one rule on the facts that it reads and put its answer in their place.
fn changed(world: Js, rule: Js, found: Js, group: Js, around: Js) -> Outcome {
    let (read, others) = (group.field("read"), group.field("others"));
    let used = array();
    for fact in entries(read) {
        append(used, fact)
    }
    let first = at(read, 0);
    let context = object([
        ("rule", rule),
        ("read", read),
        ("given", bind("surrounded.named", read)),
        ("near", bind("surrounded.named", others)),
        ("take", bind("surrounded.take", list(&[others, used]))),
        ("facts", found),
        ("environment", around),
        ("around", reader(world, first.field("platform"), around)),
        ("like", bind("surrounded.like", first)),
    ]);
    let operation = get(world.field("operations"), rule.field("by"));
    let change = single(operation, context)?;
    let error = member(change, "error")?;
    if truth(error) {
        return Err(missing(error));
    }
    replied(
        "surrounding_apply",
        &[found, read, used, change, world.field("lookup")],
    )
}
fn surround(world: Js, facts: Js, around: Js) -> Outcome {
    let around = if around == NONE { array() } else { around };
    let held = blocks(world, facts, around, world.field("states"))?;
    let held = single(world.field("gtkValues"), held)?;
    let mut found = chosen(world, held, around)?;
    let index = world.field("index");
    for rule in entries(enter("surrounding_rules", &[found, index])?) {
        let group = enter("surrounding_group", &[found, index, rule])?;
        let read = group.field("read");
        if length(read) == 0 {
            continue;
        }
        found = match changed(world, rule, found, group, around) {
            Ok(facts) => facts,
            Err(failed) => enter("surrounding_problem", &[found, read, problem_of(failed)?])?,
        };
    }
    enter("surrounding_finish", &[found])
}
pub(super) fn apply(name: &str, held: Js, args: Js) -> Outcome {
    let (a, b, c) = (at(args, 0), at(args, 1), at(args, 2));
    match name {
        "world" => world(a, b, c),
        "blocks" => blocks(held, a, b, c),
        "facts" => surround(held, a, b),
        "reader" => Ok(reader(at(held, 0), a, at(held, 1))),
        "read" => read(held, a, b),
        "ifGiven" => Ok(find(held, a)?.field("value")),
        "named" => named(held, a, false),
        "take" => {
            let (others, used) = (at(held, 0), at(held, 1));
            let fact = named(others, a, true)?;
            if !includes(used, fact) {
                append(used, fact)
            }
            Ok(used)
        }
        "like" => enter("surrounding_like", &[held, a, b, c]),
        // The reader names string keys on its own.
        "lastName" => {
            member(a, "split")?;
            Err(type_error("path.split is not a function"))
        }
        _ => Err(failure("Error", text("Unknown surrounding step"))),
    }
}
