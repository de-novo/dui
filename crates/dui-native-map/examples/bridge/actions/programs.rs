//! The command line program of the content proofs. The host supplies its
//! arguments and the installed action table.
use super::*;

/// Run each requested action on an empty record and keep both results.
fn mutations(requests: Js, actions: Js) -> Outcome {
    mapped(requests, |_, request| {
        let found = object([
            ("numbers", fresh()),
            ("slots", fresh()),
            ("style", array()),
            ("states", array()),
            ("children", array()),
        ]);
        let context = object([("rule", at(request, 2)), ("given", at(request, 3))]);
        let action = get(actions, at(request, 0));
        let answer = triple(action, found, at(request, 1), context)?;
        Ok(list(&[answer, found]))
    })
}
pub(super) fn apply(op: &str, [a, b, _, _, _]: [Js; 5]) -> Outcome {
    match op {
        "mutations" => mutations(a, b),
        _ => Ok(NONE),
    }
}
