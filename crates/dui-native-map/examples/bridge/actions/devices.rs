//! The device and route rules by their names, with the tables and the dates that they need.
use super::*;

pub(super) fn apply(op: &str, a: Js, b: Js, c: Js) -> Outcome {
    match op {
        "parts" => {
            let locale = b.field("environment").field("locale");
            let clocks = list(&[a.field("clocks"), b, locale]);
            Ok(device::parts(a, live_dates::run("withClockText", clocks)?))
        }
        "route" => device::route(a, b, c),
        "bar" => device::bar(a, b, c),
        "composed" => {
            let (platform, kind) = (a.field("platform"), a.field("type"));
            let rule = catalog::composed(platform, kind)?;
            Ok(device::composed(a, fallback(b, array), rule))
        }
        _ => Err(unknown(op)),
    }
}
