//! Input names, their families and the argument fields they accept. The
//! table answers a name directly, without a JSON request for each lookup.
use super::*;
use dui_native_map::{drawing::layers, inputs::INPUTS, inputs::shapes};
use serde_json::{Map, Value as V};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
const LIMIT: usize = 16384;
#[derive(serde::Deserialize)]
struct Fields {
    fit: Option<Vec<String>>,
    allowed: Vec<String>,
}
struct Names {
    candidates: Vec<String>,
    defining: String,
    layer: bool,
    fields: Option<Fields>,
}
thread_local! {
    static NAMES: RefCell<HashMap<String, Rc<Names>>> = RefCell::new(HashMap::new());
}
fn invalid() -> Js {
    match fail("Invalid native-map tool request") {
        Ok(error) | Err(error) => error,
    }
}
/// UTF-8 cannot carry a lone surrogate, and the JSON reader refuses one.
fn name(value: Js) -> Result<String, Js> {
    if !is_string(value) {
        return Ok(String::new());
    }
    let key = string_value(value);
    if key.contains('\u{fffd}') && !equal(text(&key), value) {
        return Err(invalid());
    }
    Ok(key)
}
fn find(key: String) -> Result<Rc<Names>, Js> {
    if let Some(known) = NAMES.with_borrow(|names| names.get(&key).cloned()) {
        return Ok(known);
    }
    let Ok(table) = INPUTS.as_ref() else {
        return Err(invalid());
    };
    let (candidates, _, defining) = table.lookup(&key);
    let fields = table
        .arguments(&defining)
        .and_then(|v| serde_json::to_value(v).ok())
        .and_then(|v| serde_json::from_value(v).ok());
    let found = Rc::new(Names {
        candidates,
        defining,
        layer: layers::is_layer_input(&key),
        fields,
    });
    NAMES.with_borrow_mut(|names| {
        if names.len() >= LIMIT {
            names.clear()
        }
        names.insert(key, found.clone());
    });
    Ok(found)
}
pub(super) fn remember(rows: Js) -> Result<(), Js> {
    for row in entries(rows) {
        for fact in entries(row) {
            let key = field_name(fact.field("platform"), "/", fact.field("path"));
            find(name(key)?)?;
        }
    }
    Ok(())
}
/// An unknown name leaves the drawing pass enabled. A modifier can have
/// synthesized an input after the name lookup.
pub(super) fn may_have_layer(input: Js) -> bool {
    let key = string_value(input);
    NAMES.with_borrow(|names| names.get(&key).is_none_or(|found| found.layer))
}
pub(in super::super) fn defining(input: Js) -> Outcome {
    if input == NONE {
        return Ok(NONE);
    }
    Ok(text(&find(name(input)?)?.defining))
}
fn strings(values: &[String]) -> Js {
    list(&values.iter().map(|s| text(s)).collect::<Vec<_>>())
}
pub(super) fn through(input: Js, known: Js) -> Outcome {
    let candidates = strings(&find(name(input)?)?.candidates);
    for (i, candidate) in entries(candidates).enumerate() {
        if truth(triple(known, candidate, numeric(i as f64), candidates)?) {
            return Ok(candidate);
        }
    }
    Ok(input)
}
fn has_only(record: Js, allowed: &[&str]) -> Result<bool, Js> {
    if !is_object(record) || is_array(record) {
        return Ok(false);
    }
    let mut fields = Map::new();
    for key in record.fields() {
        fields.insert(name(key)?, V::Null);
    }
    Ok(shapes::only(&V::Object(fields), allowed).is_some())
}
pub(in super::super::super) fn only(record: Js, keys: Js) -> Result<bool, Js> {
    let keys = entries(keys).map(name).collect::<Result<Vec<_>, _>>()?;
    has_only(record, &keys.iter().map(String::as_str).collect::<Vec<_>>())
}
pub(in super::super) fn arguments(input: Js) -> Outcome {
    let found = find(name(input)?)?;
    match found.fields.as_ref().and_then(|v| v.fit.as_ref()) {
        Some(fit) => builtins::construct(builtins::global("Set"), &[strings(fit)]),
        None => Ok(NONE),
    }
}
/// `null` says that the input declares no arguments.
pub(in super::super) fn fits(input: Js, record: Js) -> Outcome {
    let found = find(name(input)?)?;
    let Some(fields) = &found.fields else {
        return Ok(builtins::nil());
    };
    let allowed = fields.allowed.iter().map(String::as_str);
    Ok(boolean(has_only(record, &allowed.collect::<Vec<_>>())?))
}
pub(super) fn theme(platform: Js, name: Js) -> Outcome {
    let themes = actions::names()?.field("themes");
    let key = field_name(platform, "/", name);
    if own(themes, key) {
        Ok(get(themes, key))
    } else {
        Err(builtins::raised("Error", add(text("Unknown theme "), key)))
    }
}
