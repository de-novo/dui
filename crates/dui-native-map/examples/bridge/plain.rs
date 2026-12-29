//! Converters on plain values, called from Rust. A rule that the Wasm bridge still needs too is
//! one source file: here it finds the same names with [`values`] behind them.
#[path = "values.rs"]
mod values;
use values::*;
#[path = "around/easing.rs"]
mod easing;
#[path = "plain/language.rs"]
mod language;
#[path = "plain/projection.rs"]
mod projection;
#[path = "plain/sampler.rs"]
pub(crate) mod sampler;

/// A converted value, or the record of a failure.
type Outcome = Result<Js, Js>;

fn absent(v: Js) -> bool {
    v == NONE || null(v)
}
fn entries(v: Js) -> impl DoubleEndedIterator<Item = Js> {
    (0..length(v)).map(move |i| at(v, i))
}
fn joined(parts: &[Js]) -> Js {
    text(
        &parts
            .iter()
            .map(|&part| string_value(part))
            .collect::<String>(),
    )
}
fn failure(kind: &str, message: Js) -> Js {
    joined(&[text(kind), text(": "), message])
}
fn type_error(message: &str) -> Js {
    failure("TypeError", text(message))
}
/// Read a member. A missing owner is an error that names the member.
fn member(owner: Js, name: &str) -> Outcome {
    if absent(owner) {
        let owner = string_value(owner);
        return Err(type_error(&format!(
            "Cannot read properties of {owner} (reading '{name}')"
        )));
    }
    Ok(owner.field(name))
}
/// Read a member of an item that a list must have.
fn destructured(owner: Js, name: &str) -> Outcome {
    member(owner, name)
}

/// Run a converter on JSON.
fn run(
    args: &[&serde_json::Value],
    convert: impl FnOnce(&[Js]) -> Outcome,
) -> Result<Value, String> {
    let args: Vec<_> = args.iter().map(|arg| Value::of(arg)).collect();
    scope(&args, |args| match convert(args) {
        Ok(made) => Ok(value(made)),
        Err(failed) => Err(string_value(failed)),
    })
}
