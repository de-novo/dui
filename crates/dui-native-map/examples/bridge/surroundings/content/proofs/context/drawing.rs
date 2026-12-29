//! Keep the recorded JSON representation, including normalization of -0.
use super::*;
fn reasons(value: Js, out: Js) {
    if !is_object(value) && !is_array(value) {
        return;
    }
    if value.is("op", "unsupported") {
        append(out, value.field("reason"));
        return;
    }
    for key in entries(keys(value)) {
        reasons(get(value, key), out)
    }
}
pub(super) fn calls(entry: Js) -> Outcome {
    let rows = entry.field("facts");
    if equal(single(port("length"), rows)?, numeric(0.)) {
        return Ok(array());
    }
    // A missing list fails before conversion. A malformed call inside
    // the list instead supplies an unresolved drawing diagnostic.
    let result = facts(entry, "facts", true)
        .and_then(|items| pair(port("convertDrawing"), items, entry.field("size")));
    let commands = match result {
        Ok(value) => value.field("commands"),
        Err(failure) => {
            return Ok(list(&[object([
                ("commands", array()),
                ("open", list(&[failure.field("error").field("message")])),
            ])]));
        }
    };
    let item = object([("commands", commands)]);
    let open = array();
    reasons(commands, open);
    if length(open) > 0 {
        set(item, text("open"), open)
    }
    single(port("parse"), single(port("serialize"), list(&[item]))?)
}
