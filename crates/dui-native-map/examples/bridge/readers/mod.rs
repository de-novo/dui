//! Live SDK readers. Identity stays in the host's weak maps, while Rust
//! selects the requests, precedence, edits and errors around each reply.
use super::*;
pub(super) mod android;
pub(in super::super) mod callbacks;
mod drawing;
pub(super) mod elements;
pub(in super::super) mod names;
mod program;
pub(in super::super) mod wire;
use builtins::{answer, wire as ask};
fn fail(message: &str) -> Outcome {
    Err(builtins::failure("Error", message))
}
fn missing(message: Js) -> Outcome {
    Err(builtins::missing(message))
}
fn own_fact() -> Js {
    object([("own", boolean(true))])
}
pub(super) fn run(op: &str, [a, b, c, d, e]: [Js; 5]) -> Outcome {
    match op {
        "typed" => wire::typed(a, b, c),
        "problem" => wire::problem(a),
        "place" => wire::accept(wire::place(a, b)?),
        "accept" => wire::accept(a),
        "display" => wire::display(a, b),
        "measurement" => wire::measurement(a),
        "readElements" => wire::elements(a, b, c),
        "defining" => names::defining(a),
        "through" => names::through(a, b),
        "only" => Ok(boolean(names::only(a, b)?)),
        "arguments" => names::arguments(a),
        "hasArguments" => names::fits(a, b),
        "theme" => names::theme(a, b),
        "shape" => elements::shape(a, b, c, d, e),
        "inputGroups" => elements::input_groups(),
        "inputGroup" => elements::combine(a, b),
        "styleGroups" => elements::style_groups(),
        "outlineGap" => elements::outline_gap(a, b),
        "androidValue" => android::value(a, b, c),
        "selection" => {
            let select = object([("select", a)]);
            wire::accept(android::value(select, b, NONE)?)
        }
        "convertAndroid" => android::convert(a, b, c, d, e),
        "androidDrawable" => android::drawable(a, b),
        "layerTransform" => android::transform(a),
        "convertView" => android::view(a, b, c, d, e),
        "returned" => Ok(callbacks::returned(a)),
        "callback" => callbacks::callback_result(a),
        "callbackPlace" => callbacks::point(a),
        "placed" => callbacks::placed(a, b, c),
        "notch" => callbacks::notch(a, b),
        "replaced" => callbacks::replaced(a),
        "layers" => drawing::layers(a, b),
        "drawingGroup" => drawing::combine(a, b),
        "partImage" => drawing::update(a, b, c, d),
        "without" => builtins::without(a, list(&[b])),
        "validate" => program::validate(a, b, c),
        "main" => program::main(a, b, c),
        "filterChain" => ask(object([
            ("reader", object([("op", text("filterChain"))])),
            ("value", a),
        ])),
        name => fail(&format!("Unknown value reader {name}")),
    }
}
