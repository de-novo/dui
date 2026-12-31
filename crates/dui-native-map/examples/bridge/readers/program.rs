//! Schema checks and the command of the offline converter. Node supplies
//! the validator, standard input and output, and the file URL.
use super::*;
pub(super) fn validate(schema: Js, key: Js, value: Js) -> Outcome {
    if truth(pair(schema.field("check"), key, value)?) {
        return Ok(NONE);
    }
    Err(builtins::raised(
        "Error",
        single(schema.field("problems"), key)?,
    ))
}
/// Run only when Node started the module itself, not after an import.
pub(super) fn main(url: Js, argv: Js, host: Js) -> Outcome {
    let script = at(argv, 1);
    if !truth(script) || !equal(single(host.field("fileUrl"), script)?, url) {
        return Ok(NONE);
    }
    let input = callback(host.field("input"), &[])?;
    let output = if includes(argv, text("--motion")) {
        single(host.field("motion"), input)?
    } else {
        let state = boolean(includes(argv, text("--state")));
        pair(host.field("convert"), input, state)?
    };
    single(host.field("print"), output)?;
    Ok(NONE)
}
