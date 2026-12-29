//! What the rules ask of their host itself, answered on plain values.
//! bridge/surroundings/builtins.rs asks Node the same questions.
use super::*;

pub(super) fn failure(class: &str, message: &str) -> Js {
    super::failure(class, text(message))
}
/// Read a member of a value that the application must have given.
pub(super) fn required(target: Js, name: &str) -> Outcome {
    member(target, name)
}
/// Send a request to the shipped crate, in the form that the Node tools send it.
fn wire(request: Js) -> Outcome {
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
