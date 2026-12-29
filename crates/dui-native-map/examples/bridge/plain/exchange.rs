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
/// A callback travels by its place. For a widget, an argument that is named and missing keeps
/// its name, and so does a missing result.
fn sent(given: &Value, widget: bool, held: &mut Vec<Value>) -> F {
    match given {
        Value::Operation(_) => {
            held.push(given.clone());
            mark(PLACE, F::numeric((held.len() - 1) as f64))
        }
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
            Value::Record(_) => fields(&item, widget, *name == *"arguments", held),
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
            // Only the readers of SDK values give these, and they do not run here yet.
            let problem = fact.string(PROBLEM).unwrap_or_default();
            return Err(builtins::failure("Error", problem));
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
pub(super) fn exchange(request: Js, widget: bool) -> Outcome {
    let mut held = Vec::new();
    let request = sent(&value(request), widget, &mut held);
    received(&builtins::reply(&request)?, &held)
}
