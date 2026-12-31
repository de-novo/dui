//! The recorded cases on plain values. bridge/surroundings/content/proofs has the same names for
//! the live ones.
use super::*;
#[path = "../surroundings/content/proofs/case.rs"]
mod case;
#[path = "../surroundings/content/proofs/shown.rs"]
mod shown;
/// What the converters make of a case, in the short form of the recorded ones.
pub(super) fn case(entry: Js) -> Outcome {
    case::convert(entry)
}
pub(super) fn widget(platform: Js, input: Js) -> Outcome {
    shown::widget(platform, input)
}

/// The converter that gives a widget no style.
pub(super) fn unstyled() -> Js {
    builtins::bound("steps.unstyled", &[])
}
fn converted(facts: Js, around: Js) -> Outcome {
    convert::element(facts, NONE, object([("around", around)]))
}
fn drawn(calls: Js, size: Js) -> Outcome {
    let request = object([
        ("facts", calls),
        ("width", size.field("width")),
        ("height", size.field("height")),
        ("source", size.field("source")),
    ]);
    let made = builtins::wire(object([("calls", request)]))?;
    if is_string(made) {
        return Err(failure("Error", made));
    }
    Ok(made)
}
