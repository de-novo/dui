//! Entries that share the handle layout of an existing projection. They turn a
//! gap that it reports into the exception of the calling converter.
use super::*;

/// Name, found, value, context and tint reader, then the ports in slot 6.
#[unsafe(no_mangle)]
pub extern "C" fn item_action() -> u32 {
    let answer = Js(content_item());
    let gap = answer.field("missing");
    if !truth(gap) {
        return wrap(answer).0;
    }
    match single(Js(6).field("missing"), gap) {
        Ok(error) => failed(error),
        Err(error) => error,
    }
    .0
}
/// The layout of `window_content`. Only a scroll view can have a motion gap.
#[unsafe(no_mangle)]
pub extern "C" fn window_action() -> u32 {
    let result = Js(windows::window_content());
    let scrolls = equal(Js(1), text("indicators")) || equal(Js(1), text("scrollers"));
    if !scrolls || !result.yes("failed") {
        return result.0;
    }
    let error = result.field("error");
    match single(port("gap"), error) {
        Ok(gap) if truth(gap) => missing(error.field("message")),
        Ok(_) => result,
        Err(failure) => failure,
    }
    .0
}
