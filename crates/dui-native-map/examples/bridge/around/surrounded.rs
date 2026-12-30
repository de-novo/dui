//! Facts whose meaning depends on what stands around the element: the safe
//! area, the keyboard, the direction of the text, or another fact of the same
//! element. rules/input/native-surroundings.v1.json says which rule reads which
//! inputs. A rule puts facts that the registry converts in their place. What is
//! not given is an error with its name, never a guess.
use super::*;

/// The registry with every rule, held by the caller between calls. `choices` are the values that
/// something around the element chooses, and `prepared` changes the facts before the rules.
pub(super) fn world(modules: Js, platforms: Js, choices: Js, prepared: Js) -> Outcome {
    let registry = engine::index(modules, platforms)?;
    Ok(object([
        ("platforms", platforms),
        ("index", registry.field("index")),
        ("operations", registry.field("operations")),
        ("choices", choices),
        ("prepared", prepared),
    ]))
}
/// A table of one platform in the registry.
pub(super) fn table(world: Js, key: &str, platform: Js) -> Js {
    get(world.field("platforms"), platform).field(key)
}
/// Read a surrounding fact of one platform by any of its names. A live reader also has
/// `ifGiven` as a member, for the rules that get no context.
pub(super) fn reader(world: Js, platform: Js, around: Js) -> Js {
    let held = list(&[world, platform, around]);
    let read = bind("surrounded.read", held);
    let optional = object([("ifGiven", bind("surrounded.ifGiven", held))]);
    assign(read, optional);
    read
}
fn find(held: Js, names: Js) -> Outcome {
    let (world, platform, around) = (at(held, 0), at(held, 1), at(held, 2));
    engine::read(platform, around, names, table(world, "screen", platform))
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
/// Select the SDK values. A fact without one keeps the reason.
fn chosen(world: Js, facts: Js, around: Js) -> Outcome {
    mapped(facts, "facts", "map", |_, fact| {
        let failed = match picked::chosen(world, around, fact) {
            Ok(fact) => return Ok(fact),
            Err(failed) => failed,
        };
        let problem = builtins::reason_of(failed)?;
        let gap = object([("value", NONE), ("problem", problem)]);
        Ok(spread(fact, gap))
    })
}
/// Run one rule on the facts that it reads and put its answer in their place.
fn changed(world: Js, rule: Js, found: Js, (read, others): (Js, Js), around: Js) -> Outcome {
    let used = array();
    for fact in entries(read) {
        append(used, fact)
    }
    let first = at(read, 0);
    let platform = first.field("platform");
    let context = object([
        ("rule", rule),
        ("read", read),
        ("given", bind("surrounded.named", read)),
        ("near", bind("surrounded.named", others)),
        ("take", bind("surrounded.take", list(&[others, used]))),
        ("facts", found),
        ("environment", around),
        ("around", reader(world, platform, around)),
        (
            "ifGiven",
            bind("surrounded.ifGiven", list(&[world, platform, around])),
        ),
        ("like", bind("surrounded.like", first)),
    ]);
    let operation = get(world.field("operations"), rule.field("by"));
    let change = single(operation, context)?;
    let error = member(change, "error")?;
    if truth(error) {
        return Err(missing(error));
    }
    engine::apply(found, read, used, change)
}
pub(super) fn surround(world: Js, facts: Js, around: Js) -> Outcome {
    let around = if around == NONE { array() } else { around };
    let held = blocks::expanded(world, facts, around)?;
    let held = single(world.field("prepared"), held)?;
    let mut found = chosen(world, held, around)?;
    let index = world.field("index");
    for rule in entries(engine::rules_of(found, index)) {
        let group = engine::group(found, index, rule);
        if length(group.0) == 0 {
            continue;
        }
        found = match changed(world, rule, found, group, around) {
            Ok(facts) => facts,
            Err(failed) => engine::problem(found, group.0, builtins::reason_of(failed)?),
        };
    }
    Ok(engine::finish(found))
}
pub(super) fn apply(name: &str, held: Js, args: Js) -> Outcome {
    let (a, b, c) = (at(args, 0), at(args, 1), at(args, 2));
    match name {
        "blocks" => blocks::expanded(held, a, b),
        "facts" => surround(held, a, b),
        "read" => read(held, a, b),
        "ifGiven" => Ok(find(held, a)?.field("value")),
        "named" => Ok(engine::named(held, a, false)),
        "take" => {
            let (others, used) = (at(held, 0), at(held, 1));
            let fact = engine::named(others, a, true);
            if !includes(used, fact) {
                append(used, fact)
            }
            Ok(used)
        }
        "like" => engine::like(held, a, b, c),
        _ => Err(builtins::failure("Error", "Unknown surrounding step")),
    }
}
