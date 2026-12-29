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
/// Send a request to the shipped crate, in the form that the Node tools send it.
pub(super) fn wire(request: Js) -> Outcome {
    let sent = |request: &dui_native_map::FactValue| {
        let request = serde_json::to_vec(request)?;
        let reply = crate::REGISTER.with(|register| match register {
            Ok(register) => crate::convert(register, &request),
            Err(error) => panic!("the register of the converters: {error:?}"),
        })?;
        serde_json::from_slice(&reply)
    };
    match sent(&date_host::fact_of(&value(request))) {
        Ok(reply) => date_host::live(&reply),
        Err(error) => Err(failure("Error", &error.to_string())),
    }
}
/// The same, for a reader that answers null when it has no value.
pub(super) fn answer(request: Js) -> Outcome {
    let reply = wire(request)?;
    Ok(if null(reply) { NONE } else { reply })
}
