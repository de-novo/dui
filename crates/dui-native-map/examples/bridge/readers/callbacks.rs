//! Results of the app's own callbacks.
use super::*;
#[path = "returned.rs"]
mod result;
pub(in super::super::super::super) use result::returned;
pub(super) fn replaced(rows: Js) -> Outcome {
    let map = builtins::construct(builtins::global("Map"), &[wire::accept(rows)?])?;
    Ok(object([("instead", map)]))
}
