//! A request to the shipped crate with values that it cannot read. They travel by their place
//! in a list and come back as the same ones. adapters/native-map/inputs.mts does so in Node.
use super::*;
use dui_native_map::FactValue as F;

const PLACE: &str = "\0ref";
const MISSING: &str = "\0undefined";
const PROBLEM: &str = "\0error";

fn mark(name: &str, mark: F) -> F {
    F::Record(vec![(name.to_owned(), mark)])
}
/// A callback and a value that the SDK readers noted travel by their place. For a widget, an argument that is named and missing keeps
/// its name, and so does a missing result.
fn sent(given: &Value, widget: bool, held: &mut Vec<Value>) -> F {
    if matches!(given, Value::Operation(_)) || has_note(given) {
        held.push(given.clone());
        return mark(PLACE, F::numeric((held.len() - 1) as f64));
    }
    match given {
        Value::List(_) => {
            let items = given.items();
            F::List(items.iter().map(|item| sent(item, widget, held)).collect())
        }
        Value::Record(_) => fields(given, widget, false, held),
        Value::Missing
        | Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::Text(_)
        | Value::Operation(_)
        | Value::Instant(_) => date_host::fact_of(given),
    }
}
fn fields(given: &Value, widget: bool, arguments: bool, held: &mut Vec<Value>) -> F {
    let mut out = Vec::new();
    for (name, item) in given.fields() {
        let item = match item {
            Value::Missing if widget && (arguments || *name == *"result") => {
                mark(MISSING, F::Bool(true))
            }
            Value::Missing => continue,
            Value::Record(_) if !has_note(&item) => {
                fields(&item, widget, *name == *"arguments", held)
            }
            item => sent(&item, widget, held),
        };
        out.push((name.to_string(), item))
    }
    F::Record(out)
}
fn received(fact: &F, held: &[Value]) -> Outcome {
    Ok(match fact {
        F::List(items) => {
            let out = array();
            for item in items {
                append(out, received(item, held)?)
            }
            out
        }
        F::Record(_) if fact.has(MISSING) => NONE,
        F::Record(_) if fact.has(PLACE) => {
            let place = fact.at(PLACE).number().unwrap_or(-1.) as usize;
            hold(held.get(place).cloned().unwrap_or_default())
        }
        F::Record(_) if fact.has(PROBLEM) => {
            let problem = fact.string(PROBLEM).unwrap_or_default();
            builtins::explained(text(problem))?
        }
        F::Record(entries) => {
            let out = fresh();
            for (name, item) in entries {
                set(out, text(name), received(item, held)?)
            }
            out
        }
        F::Null | F::Bool(_) | F::Number(_) | F::Text(_) => date_host::live(fact)?,
    })
}
pub(in super::super) fn exchange(request: Js, widget: bool) -> Outcome {
    let mut held = Vec::new();
    let request = sent(&value(request), widget, &mut held);
    received(&builtins::reply(&request)?, &held)
}
/// The request with the SDK type of each record in it.
fn with_types(given: &Value) -> F {
    match given {
        Value::List(_) => F::List(given.items().iter().map(with_types).collect()),
        Value::Record(_) => {
            let known = given.fields().into_iter();
            let known =
                known.filter(|(_, item)| !matches!(item, Value::Missing | Value::Operation(_)));
            let mut fields: Vec<_> = known
                .map(|(name, item)| (name.to_string(), with_types(&item)))
                .collect();
            if let kind @ Value::Text(_) = value(type_of(hold(given.clone()))) {
                fields.push(("\0sdk".to_owned(), date_host::fact_of(&kind)))
            }
            F::Record(fields)
        }
        Value::Missing
        | Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::Text(_)
        | Value::Operation(_)
        | Value::Instant(_) => date_host::fact_of(given),
    }
}
/// Send a request that tells the SDK type of each record in it.
pub(in super::super) fn wire_with_types(request: Js) -> Outcome {
    date_host::live(&builtins::reply(&with_types(&value(request)))?)
}
