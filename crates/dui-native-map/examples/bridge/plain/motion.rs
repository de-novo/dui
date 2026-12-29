//! The motion converter of the shipped crate, for the rules that ask it about plain values.
//! bridge/surroundings/motion.rs has the same names for the live ones.
use super::*;

/// What it does not decide is an error with the reason.
pub(super) fn plain(action: Js, value: Js) -> Outcome {
    let reply = builtins::wire(object([("motion", action), ("value", value)]))?;
    let refused = reply.field("Err");
    if refused == NONE {
        Ok(reply.field("Ok"))
    } else {
        Err(builtins::missing(refused))
    }
}
/// The same here: an error has only its text.
pub(super) use plain as needed;
