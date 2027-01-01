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
    let state = boolean(includes(argv, text("--state")));
    let output = pair(host.field("convert"), input, state)?;
    single(host.field("print"), output)?;
    Ok(NONE)
}
fn dispatch(action: &str, a: Js, b: Js, options: Js) -> Outcome {
    if action != "cli" {
        return match action {
            "one" => convert::element(a, b, options),
            _ => convert::elements(a, b, options),
        };
    }
    let tree = if is_array(a) {
        object([("node", single(port("convertElement"), a)?)])
    } else {
        actions::call("screen.screen", &[a, port("convertElement")])?
    };
    Ok(if truth(b) { tree } else { tree.field("node") })
}
#[unsafe(no_mangle)]
pub extern "C" fn offline_styles() -> u32 {
    reply(dispatch(&string_value(Js(1)), Js(2), Js(3), Js(4)))
}
