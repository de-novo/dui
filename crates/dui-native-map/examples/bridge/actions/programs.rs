//! The two command line programs of the proof tools. The host supplies files,
//! the console, its arguments and the installed action table.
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
/// Write the inventory report when `url` is the program that Node started.
fn report(url: Js, motion: Js, arguments: Js) -> Outcome {
    let program = at(arguments, 1);
    if !truth(program) || !equal(single(port("href"), program)?, url) {
        return Ok(NONE);
    }
    let source = single(port("readText"), at(arguments, 2))?;
    let result = pair(port("report"), source, motion)?;
    pair(port("writeText"), at(arguments, 3), result.field("output"))?;
    let counts = result.field("counts");
    if truth(motion) {
        single(port("table"), counts)?;
    } else {
        single(port("log"), single(port("serialize"), counts)?)?;
    }
    if result.yes("failed") {
        single(port("exit"), numeric(1.))?;
    }
    Ok(NONE)
}
pub(super) fn apply(op: &str, [a, b, c, _, _]: [Js; 5]) -> Outcome {
    match op {
        "mutations" => mutations(a, b),
        "report" => report(a, b, c),
        _ => Ok(NONE),
    }
}
