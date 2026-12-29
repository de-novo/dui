//! The result of a callback of the app. Only an observed result unwraps. A
//! string describes source that did not run, so it holds no value.
use super::*;

pub(crate) fn returned(value: Js) -> Js {
    if is_object(value) && own(value, text("result")) {
        value.field("result")
    } else if is_string(value) {
        NONE
    } else {
        value
    }
}
