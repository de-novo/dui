//! What the rules ask of their host itself, answered on plain values.
//! bridge/surroundings/builtins.rs asks Node the same questions.
use super::*;
use dui_native_map::foundation::fact::FactValue as F;
use std::{cell::RefCell, collections::HashMap, path::Path};

thread_local! {
    static LASTING: RefCell<HashMap<String, Value>> = RefCell::default();
}
/// A value that is made once in a thread and then stays the same one.
pub(super) fn lasting(name: &str, make: impl FnOnce() -> Outcome) -> Outcome {
    if let Some(known) = LASTING.with_borrow(|all| all.get(name).cloned()) {
        return Ok(hold(known));
    }
    let made = make()?;
    LASTING.with_borrow_mut(|all| all.insert(name.to_owned(), value(made)));
    Ok(made)
}
/// A lasting value that an earlier step made.
pub(super) fn host(name: &str) -> Js {
    LASTING.with_borrow(|all| all.get(name).cloned().map_or(NONE, hold))
}
/// The value of an Android attribute that sets nothing. It is always the same, and like a function
/// it is no object and has no JSON.
pub(super) fn nothing() -> Js {
    lasting("nothing", || Ok(bound("nothing", &[]))).unwrap_or(NONE)
}
pub(super) fn nil() -> Js {
    hold(Value::Null)
}
fn place(path: &str) -> std::path::PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.join(path)
}
fn unread(path: &str, error: impl std::fmt::Display) -> Js {
    failure("Error", &format!("{path}: {error}"))
}
/// The names of the files in a folder of the repository.
pub(super) fn folder(path: &str) -> Outcome {
    let files = std::fs::read_dir(place(path)).map_err(|error| unread(path, error))?;
    let out = array();
    for file in files {
        let file = file.map_err(|error| unread(path, error))?;
        append(out, text(&file.file_name().to_string_lossy()))
    }
    Ok(out)
}
/// A JSON file of the repository. It is read once.
pub(super) fn data(path: &str) -> Outcome {
    lasting(path, || {
        let file = std::fs::read(place(path)).map_err(|error| unread(path, error))?;
        let file = serde_json::from_slice(&file).map_err(|error| unread(path, error))?;
        date_host::live(&file)
    })
}

pub(super) fn failure(class: &str, message: &str) -> Js {
    super::failure(class, text(message))
}
/// Read a member of a value that the application must have given.
pub(super) fn required(target: Js, name: &str) -> Outcome {
    member(target, name)
}
/// Call a method of a value of the application, which can lack it. `source` is
/// what the failure calls the value.
pub(super) fn checked_method(target: Js, name: &str, args: &[Js], source: &str) -> Outcome {
    let method = required(target, name)?;
    if !matches!(value(method), Value::Operation(_)) {
        let message = format!("{source}.{name} is not a function");
        return Err(failure("TypeError", &message));
    }
    callback(method, args)
}
/// What the shipped crate answers, in the form in which the Node tools ask it.
pub(super) fn reply(request: &dui_native_map::FactValue) -> Result<dui_native_map::FactValue, Js> {
    let sent = || {
        let request = compact(request);
        let reply = crate::REGISTER.with(|register| match register {
            Ok(register) => crate::convert(register, request.as_bytes()),
            Err(error) => panic!("the register of the converters: {error:?}"),
        })?;
        serde_json::from_slice(&reply)
    };
    sent().map_err(|error: serde_json::Error| failure("Error", &error.to_string()))
}
pub(super) fn wire(request: Js) -> Outcome {
    date_host::live(&reply(&date_host::fact_of(&value(request)))?)
}
/// A map with the values themselves as keys: here the list of its pairs.
pub(super) fn map(pairs: Js) -> Outcome {
    Ok(pairs)
}
/// Add a value to a set: here a list that holds each value once.
pub(super) fn add_once(set: Js, value: Js) -> Outcome {
    if !is_array(set) {
        return Err(failure("TypeError", "there is no set to add a value to"));
    }
    if !includes(set, value) {
        append(set, value)
    }
    Ok(NONE)
}
/// Add the items of a list or the signs of a text to a list.
pub(super) fn push(target: Js, more: Js) -> Outcome {
    if is_string(more) {
        let signs = string_value(more);
        signs
            .chars()
            .for_each(|sign| append(target, text(&sign.to_string())))
    } else if is_array(more) {
        extend_array(target, more)
    } else {
        return Err(failure("TypeError", "only a list has items to add"));
    }
    Ok(NONE)
}
/// A copy without some members.
pub(super) fn without(source: Js, names: Js) -> Outcome {
    let out = spread(source, NONE);
    for name in entries(names) {
        leave_out(out, name)
    }
    Ok(out)
}
/// What the rules throw for a value that holds itself.
pub(super) fn cycle() -> Js {
    failure("RangeError", "Maximum call stack size exceeded")
}
/// A fact that a rule needs and that nobody gave. Its message is the reason in the result.
pub(super) fn missing(message: Js) -> Js {
    failure("Error", &string_value(message))
}
/// The same, for a reader that answers null when it has no value.
pub(super) fn answer(request: Js) -> Outcome {
    let reply = wire(request)?;
    Ok(if null(reply) { NONE } else { reply })
}
/// The message of a fact that nobody gave. Any other failure stays one.
pub(super) fn reason_of(failed: Js) -> Outcome {
    match string_value(failed).strip_prefix("Error: ") {
        Some(reason) => Ok(text(reason)),
        None => Err(failed),
    }
}
/// Whether a set has a value: here a list.
pub(super) fn holds(set: Js, value: Js) -> Result<bool, Js> {
    Ok(includes(set, value))
}
/// Keep a value in a map under a key: here a list of pairs.
pub(super) fn note_in(map: Js, key: Js, value: Js) -> Outcome {
    let pair = list(&[key, value]);
    match entries(map).position(|known| equal(at(known, 0), key)) {
        Some(place) => define(map, numeric(place as f64), pair),
        None => append(map, pair),
    }
    Ok(map)
}
pub(super) fn listed(source: Js) -> Outcome {
    Ok(source)
}
/// No plain operation has a receiver.
pub(super) fn called_on(operation: Js, _receiver: Js, args: &[Js]) -> Outcome {
    callback(operation, args)
}
/// Send a request in which an absent part is `null` on the wire, not a missing key.
pub(super) fn wire_with_nulls(request: Js) -> Outcome {
    fn filled(v: &Value) -> Value {
        match v {
            Value::Missing | Value::Operation(_) => Value::Null,
            Value::List(_) => value(list_of(&v.items())),
            Value::Record(_) => {
                let out = fresh();
                for (name, item) in v.fields() {
                    set(out, text(&name), hold(filled(&item)))
                }
                value(out)
            }
            v => v.clone(),
        }
    }
    fn list_of(items: &[Value]) -> Js {
        list(&items.iter().map(|v| hold(filled(v))).collect::<Vec<_>>())
    }
    wire(hold(filled(&value(request))))
}
pub(super) fn new_map() -> Outcome {
    Ok(array())
}
pub(super) fn new_set() -> Outcome {
    Ok(array())
}
pub(super) fn remove(target: Js, name: Js) -> Outcome {
    leave_out(target, name);
    Ok(NONE)
}
/// What a map holds for a value.
pub(super) fn found_in(map: Js, key: Js) -> Outcome {
    let pair = entries(map).find(|&pair| equal(at(pair, 0), key));
    Ok(pair.map_or(NONE, |pair| at(pair, 1)))
}
/// What `typeof` answers.
pub(super) fn kind(v: Js) -> Js {
    text(match value(v) {
        Value::Missing => "undefined",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::Text(_) => "string",
        Value::Operation(_) => "function",
        Value::Null | Value::Instant(_) | Value::List(_) | Value::Record(_) => "object",
    })
}
/// The JSON of a value. Nothing has none.
pub(super) fn serialize(v: Js) -> Outcome {
    if matches!(value(v), Value::Missing | Value::Operation(_)) {
        return Ok(NONE);
    }
    Ok(text(&compact(&facts::fact_of(&value(v)))))
}
/// The items of a list or the signs of a text, at most `most` of them. `refusal` is what the
/// failure says about any other value.
pub(super) fn items(source: Js, refusal: &str, most: Option<u32>) -> Outcome {
    let all = if is_string(source) {
        let out = array();
        push(out, source)?;
        out
    } else if is_array(source) {
        source
    } else {
        return Err(failure("TypeError", refusal));
    };
    let most = most.map_or(f64::INFINITY, f64::from);
    Ok(slice(all, 0., most))
}
/// The SDK type of a value.
pub(super) fn type_of(v: Js) -> Outcome {
    Ok(super::values::type_of(v))
}
/// Why a value could not be read.
pub(super) fn problem_of(v: Js) -> Outcome {
    Ok(super::values::problem_of(v))
}
pub(super) fn set_type(v: Js, kind: Js) -> Outcome {
    super::values::set_type(v, kind);
    Ok(v)
}
/// An empty value that keeps the reason why there is no other one.
pub(super) fn explained(reason: Js) -> Outcome {
    let v = fresh();
    set_problem(v, reason);
    Ok(v)
}
pub(super) use super::actions::exchange::{exchange, wire_with_types};
pub(super) fn raised(class: &str, message: Js) -> Js {
    super::failure(class, message)
}
pub(super) fn number(v: Js) -> Outcome {
    Ok(numeric(as_number(v)))
}
pub(super) fn written(v: Js) -> Outcome {
    Ok(js_string(v))
}
/// A copy that shares nothing with the value.
pub(super) fn cloned(v: Js) -> Outcome {
    if is_array(v) {
        return mapped(v, |_, item| cloned(item));
    }
    if !is_object(v) || matches!(value(v), Value::Instant(_)) {
        return Ok(v);
    }
    let out = fresh();
    for name in v.fields() {
        set(out, name, cloned(get(v, name))?)
    }
    Ok(out)
}
/// A record that no name reaches but its own. Here every record is one.
pub(super) fn bare() -> Outcome {
    Ok(fresh())
}
/// Every text here is UTF-8.
pub(super) fn well_formed(_text: Js) -> Result<bool, Js> {
    Ok(true)
}
/// Whether a text ends with another one. `source` is what a failure calls the value.
pub(super) fn ends_with(v: Js, end: &str, source: &str) -> Outcome {
    if is_string(v) {
        return Ok(boolean(string_value(v).ends_with(end)));
    }
    required(v, "endsWith")?;
    let message = format!("{source}.endsWith is not a function");
    Err(failure("TypeError", &message))
}
/// A set of these values: here the list.
pub(super) fn set_of(values: Js) -> Outcome {
    Ok(values)
}
/// A function that runs an operation of [`operation`] later, with these values before its own.
pub(super) fn bound(name: &str, held: &[Js]) -> Js {
    let (name, held) = (name.to_owned(), held.iter().map(|&v| value(v)).collect());
    hold(Value::Operation(std::rc::Rc::new(Operation::Bound {
        name,
        held,
    })))
}
/// The JSON of a fact as the Node tools write it: a whole number has no fraction, because a reader
/// can tell `1` from `1.0`.
fn compact(fact: &F) -> String {
    let quoted = |text: &str| serde_json::Value::from(text).to_string();
    match fact {
        F::Null => "null".to_owned(),
        F::Bool(value) => value.to_string(),
        F::Number(number) => dui_native_map::foundation::number::js_text(number.value),
        F::Text(value) => quoted(value),
        F::List(items) => {
            let items: Vec<_> = items.iter().map(compact).collect();
            format!("[{}]", items.join(","))
        }
        F::Record(fields) => {
            let member =
                |(name, value): &(String, F)| format!("{}:{}", quoted(name), compact(value));
            let members: Vec<_> = fields.iter().map(member).collect();
            format!("{{{}}}", members.join(","))
        }
    }
}
