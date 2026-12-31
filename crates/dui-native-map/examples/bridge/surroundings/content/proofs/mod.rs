//! Reproduce the installed look and content proofs. Keep unsupported inputs
//! distinct from changes that reach the model but have no visible place.
use super::*;
mod case;
mod catalog;
mod context;
mod effect;
mod labels;
mod model;
mod places;
mod shown;
/// The converter that gives a widget no style.
fn unstyled() -> Js {
    port("empty")
}
fn converted(facts: Js, around: Js) -> Outcome {
    let options = object([("around", around)]);
    triple(port("convertElement"), facts, NONE, options)
}
fn drawn(calls: Js, size: Js) -> Outcome {
    pair(port("convertDrawing"), calls, size)
}
fn found(s: &str) -> Js {
    object([("where", text(s))])
}
fn reason(s: &str) -> Js {
    object([("reason", text(s))])
}
fn dispatch() -> Outcome {
    let (a, b, c) = (Js(2), Js(3), Js(4));
    match string_value(Js(1)).as_str() {
        "tables" => catalog::tables(),
        "control" => Ok(effect::lookup(a, b, c)),
        "itemPlaces" => Ok(places::observed(a, true)),
        "widget" => shown::widget(a, b),
        "proof" => effect::proof(a, b),
        "files" => catalog::proof_files(),
        "cases" => catalog::cases(a),
        "proven" => catalog::proven(),
        "run" => catalog::run(truth(a)),
        op => context::dispatch(op, a, b),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn content_proofs() -> u32 {
    reply(dispatch())
}
