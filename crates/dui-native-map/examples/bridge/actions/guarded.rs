//! Entries that share the handle layout of an existing projection. They turn a
//! gap that it reports into the exception of the calling converter.
use super::*;

/// Name, found, value, context and tint reader, in that order.
#[unsafe(no_mangle)]
pub extern "C" fn item_action() -> u32 {
    let answer = Js(content_item());
    let gap = answer.field("missing");
    if !truth(gap) {
        return wrap(answer).0;
    }
    missing(gap).0
}
