//! Look up classes, constructors and arguments in the joined content tables.
//! The tables are the host's own objects, so a rule keeps its identity.
use super::*;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
};

type Names = BTreeMap<(String, String), Vec<String>>;
thread_local! {static OTHERS: RefCell<Names> = const {RefCell::new(BTreeMap::new())};}

thread_local! {static READY: Cell<bool> = const {Cell::new(false)};}
/// Join the tables before the first operation, because the serializing reader
/// keeps a copy that every widget needs.
pub(super) fn ready() -> Result<(), Js> {
    if !READY.replace(true) {
        builtins::lasting("catalog", install)?;
    }
    Ok(())
}
fn catalog() -> Js {
    builtins::host("catalog")
}
fn listed(name: &str, platform: Js) -> Js {
    member(catalog().field(name), platform)
}
fn table(platform: Js) -> Js {
    listed("tables", platform)
}
fn index(platform: Js) -> Js {
    listed("index", platform)
}
pub(super) fn environment(platform: Js) -> Js {
    fallback(index(platform).field("environment_inputs"), array)
}
pub(super) fn entries_named(platform: Js, key: Js) -> Js {
    member(table(platform).field("entries"), key)
}
pub(super) fn binding(platform: Js, kind: Js) -> Js {
    let data = index(platform);
    let key = member(data.field("aliases"), kind);
    if !is_string(key) {
        return NONE;
    }
    spread(
        get(data.field("bindings"), key),
        object([("shared", data.field("shared"))]),
    )
}
/// The names of a class that no table lists, in the packages of the platform.
fn others(platform: Js, kind: Js, prefixes: Js) -> Result<Vec<String>, Js> {
    let key = (
        string_value(js_string(platform)),
        string_value(js_string(kind)),
    );
    if let Some(known) = OTHERS.with_borrow(|names| names.get(&key).cloned()) {
        return Ok(known);
    }
    let reader = object([("op", text("candidates")), ("prefixes", prefixes)]);
    let reply = wire(object([("reader", reader), ("value", kind)]))?;
    let names = entries(reply).map(string_value).collect::<Vec<_>>();
    OTHERS.with_borrow_mut(|all| {
        if all.len() >= 4096 {
            all.clear()
        }
        all.insert(key, names.clone())
    });
    Ok(names)
}
fn find(platform: Js, kind: Js, accept: impl Fn(Js) -> bool) -> Outcome {
    if !truth(kind) {
        return Ok(NONE);
    }
    let known = member(index(platform).field("names"), kind);
    if is_array(known) {
        return Ok(entries(known).find(|&name| accept(name)).unwrap_or(NONE));
    }
    let prefixes = table(platform).field("prefixes");
    if !truth(prefixes) {
        return Ok(if accept(kind) { kind } else { NONE });
    }
    let names = others(platform, kind, prefixes)?;
    Ok(names
        .iter()
        .map(|name| text(name))
        .find(|&name| accept(name))
        .unwrap_or(NONE))
}
pub(super) fn name_in(platform: Js, kind: Js, rules: Js) -> Outcome {
    let name = find(platform, kind, |name| truth(member(rules, name)))?;
    Ok(if name == NONE { kind } else { name })
}
/// The rules of the class itself, and those for every class of its kind.
fn rules(platform: Js, class: Js, kind: Js) -> Result<(Js, Js), Js> {
    let types = table(platform).field("types");
    let name = find(platform, class, |name| {
        !equal(name, text("*")) && truth(member(types, name))
    })?;
    let exact = if truth(name) { get(types, name) } else { NONE };
    let common = index(platform).field("common");
    let any = fallback(member(common, kind), || fallback(common.field("*"), fresh));
    Ok((exact, any))
}
pub(super) fn exact(platform: Js, class: Js) -> Outcome {
    let class = fallback(class, || text(""));
    Ok(rules(platform, class, text(""))?.0)
}
fn argument(platform: Js, class: Js, key: Js, kind: Js) -> Outcome {
    let (exact, any) = rules(platform, class, kind)?;
    let result = wire(object([
        ("reader", object([("op", text("argument"))])),
        (
            "value",
            object([("exact", member(exact, key)), ("any", member(any, key))]),
        ),
    ]))?;
    Ok(pick(result, ["rule", "exact"]))
}
const FOLDER: &str = "rules/input/content/";
fn concepts() -> Outcome {
    let files = builtins::folder(FOLDER)?;
    let mut names = entries(files).map(string_value).collect::<Vec<_>>();
    names.sort();
    let out = array();
    for name in &names {
        let name = text(name);
        append(
            out,
            list(&[
                name,
                builtins::data(&format!("{FOLDER}{}", string_value(name)))?,
            ]),
        )
    }
    Ok(out)
}
fn install() -> Outcome {
    let tables = mapped(concepts()?, |_, row| Ok(at(row, 1)))?;
    let reader = object([("op", text("content"))]);
    wire(object([("reader", reader), ("value", tables)]))
}
pub(super) fn apply(op: &str, [a, b, c, d, _]: [Js; 5]) -> Outcome {
    Ok(match op {
        "concepts" => return concepts(),
        "platforms" => catalog().field("platforms"),
        "changes" => fallback(table(a), fresh),
        "themes" => table(a).field("themes"),
        "entries" => entries_named(a, b),
        "environment" => environment(a),
        "look" => index(a).field("look"),
        "binding" => binding(a, b),
        "name" => return name_in(a, b, c),
        "composed" => {
            let rules = table(a).field("composes");
            member(rules, name_in(a, b, rules)?)
        }
        "rules" => {
            let (exact, any) = rules(a, b, c)?;
            object([("exact", exact), ("any", any)])
        }
        "argument" => return argument(a, b, c, d),
        _ => return Err(unknown(op)),
    })
}
