//! The command line program of the inventory report. The host supplies files,
//! the console and its arguments.
use super::*;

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
        "report" => report(a, b, c),
        _ => Err(unknown(op)),
    }
}
