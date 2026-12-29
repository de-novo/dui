//! Reproduce the installed look and content proofs. Keep unsupported inputs
//! distinct from changes that reach the model but have no visible place.
use super::*;
mod catalog;
mod context;
mod effect;
mod labels;
mod model;
mod places;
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
        "places" => Ok(places::observed(a, truth(b))),
        "silent" => Ok(boolean(labels::silent(&string_value(a)))),
        "labels" => Ok(labels::labels(a)),
        "short" => model::short(a),
        "reasons" => {
            let out = array();
            model::reasons(a, out);
            Ok(out)
        }
        "diff" => model::differences(a, b, c, array()),
        "widget" => model::widget(a, b),
        "has" => Ok(boolean(effect::has(at(a, 0), at(a, 1), at(a, 2))?)),
        "proof" => effect::proof(a, b),
        "labelled" => labels::prove(a, b),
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
