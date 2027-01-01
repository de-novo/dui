//! Results of the app's own callbacks.
use super::*;
#[path = "returned.rs"]
mod result;
pub(crate) use result::returned;
pub(super) fn replaced(rows: Js) -> Outcome {
    let map = builtins::map(wire::accept(rows)?)?;
    Ok(object([("instead", map)]))
}
