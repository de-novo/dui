//! What the rules ask of their host itself, answered on plain values.
//! bridge/surroundings/builtins.rs asks Node the same questions.
use super::*;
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
        let request = serde_json::to_vec(request)?;
        let reply = crate::REGISTER.with(|register| match register {
            Ok(register) => crate::convert(register, &request),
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
    let out = fresh();
    for name in source.fields().filter(|&name| !includes(names, name)) {
        set(out, name, get(source, name))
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
