//! Prepare the ordered rule tables once. A class can contribute arguments
//! in several concept files. An argument's own object is always indivisible.
use crate::FactValue as F;
use serde::Serialize;
use std::collections::BTreeMap;

pub mod arguments;
pub mod bindings;
mod dates;
pub mod dialog;
pub mod environment;
mod locale;
pub mod masks;
mod names;
pub mod parts;
pub mod password;
pub mod sheet;
pub mod widgets;
mod words;
pub use locale::language;
use names::Index;
pub use names::{candidates, constructors};
pub use words::localize;

#[derive(Serialize)]
pub struct Catalog {
    platforms: F,
    inputs: F,
    tables: BTreeMap<String, F>,
    index: BTreeMap<String, Index>,
}

fn overlay(base: &F, other: &F) -> F {
    let mut output = F::Record(base.pairs().to_vec());
    join(&mut output, other, 0);
    output
}

fn join(base: &mut F, more: &F, depth: usize) {
    for (name, value) in more.pairs() {
        let Some(before) = base.field(name) else {
            base.put(name, value.clone());
            continue;
        };
        let next = if depth == 2 && matches!((before, value), (F::List(_), F::List(_))) {
            F::List([before.items(), value.items()].concat())
        } else if depth > 0 && before.is_object() && value.is_object() {
            let mut next = before.clone();
            join(&mut next, value, depth - 1);
            next
        } else {
            value.clone()
        };
        base.put(name, next);
    }
}

/// Resolve the two forms of inheritance. A local alias reads the named
/// class as written. An extension with $also keeps the inherited members.
fn inherit(base: &F, section: &F, marker: &str) -> F {
    let mut result = overlay(base, &F::Null);
    for (name, v) in section.pairs() {
        let from = if marker == "$like" {
            v.string(marker).map(|key| section.at(key))
        } else if v.at(marker) == &F::Bool(true) || name == "*" {
            base.field(name)
        } else {
            None
        };
        let mut local = v.clone();
        local.assign(marker, None);
        result.put(
            name,
            from.map_or_else(|| local.clone(), |parent| overlay(parent, &local)),
        );
    }
    result
}

fn resolve(platforms: &F, platform: &str, depth: usize) -> Option<F> {
    if depth == 0 {
        return None;
    }
    let mut own = platforms.field(platform)?.clone();
    own.put("types", inherit(&F::Null, own.at("types"), "$like"));
    let Some(parent) = own.string("extends") else {
        return Some(own);
    };
    let base = resolve(platforms, parent, depth - 1)?;
    let mut result = overlay(&base, &own);
    result.assign("extends", None);
    result.put(
        "prefixes",
        F::List([own.at("prefixes").items(), base.at("prefixes").items()].concat()),
    );
    for key in ["types", "kinds", "environment"] {
        result.put(key, inherit(base.at(key), own.at(key), "$also"));
    }
    for key in ["calls", "modifiers", "entries", "composes"] {
        result.put(key, overlay(base.at(key), own.at(key)));
    }
    Some(result)
}

/// Concept files arrive in filename order from the tool. The most
/// specific input pattern must be tested before the generic patterns.
pub fn compile(concepts: &[F]) -> Result<Catalog, String> {
    let read = |data: &str| serde_json::from_str::<F>(data).map_err(|e| e.to_string());
    let main = read(include_str!("../../../../rules/input/content.v1.json"))?;
    let bindings = read(include_str!("../../../../rules/controls/bindings.v1.json"))?;
    let bindings = bindings.at("platforms");
    let mut platforms = main.at("platforms").clone();
    let mut inputs = main.at("inputs").clone();
    for concept in concepts {
        join(&mut platforms, concept.at("platforms"), 3);
        for (key, more) in concept.at("inputs").pairs() {
            if let Some(rules) = inputs.field(key) {
                inputs.put(key, F::List([more.items(), rules.items()].concat()));
            }
        }
    }
    let mut tables = BTreeMap::new();
    let mut index = BTreeMap::new();
    for (name, _) in platforms.pairs().iter().chain(bindings.pairs()) {
        if index.contains_key(name) {
            continue;
        }
        let table = if platforms.has(name) {
            let table = resolve(&platforms, name, platforms.pairs().len())
                .ok_or_else(|| format!("Missing or cyclic platform {name}"))?;
            tables.entry(name.clone()).or_insert(table)
        } else {
            &F::Null
        };
        index.insert(name.clone(), Index::new(table, bindings, name));
    }
    Ok(Catalog {
        platforms,
        inputs,
        tables,
        index,
    })
}

/// Decide which reference to keep. Callback results can themselves be
/// null. Text without a result describes code rather than a returned view.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Result,
    Original,
    Missing,
}

pub fn returned(value: &F) -> Source {
    if value.has("result") {
        Source::Result
    } else if value.text().is_some() {
        Source::Missing
    } else {
        Source::Original
    }
}

pub fn argument(options: &F) -> F {
    let exact = options.has("exact");
    let mut out = F::object([("exact", F::Bool(exact))]);
    out.assign("rule", options.field(if exact { "exact" } else { "any" }));
    out
}
