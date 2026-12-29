//! Live SDK readers. Identity stays in the host's weak maps, while Rust
//! selects the requests, precedence, edits and errors around each reply.
use super::*;
mod android;
pub(super) mod callbacks;
mod drawing;
mod elements;
mod names;
mod program;
mod wire;
/// The host owns the JSON codec and its cache of wire replies.
fn ask(request: Js) -> Outcome {
    single(port("call"), request)
}
fn answer(request: Js) -> Outcome {
    Ok(fallback(ask(request)?, || NONE))
}
/// An exception must keep its JS class, so the host creates and throws it.
fn fail(message: &str) -> Outcome {
    single(port("fail"), text(message))
}
fn missing(message: Js) -> Outcome {
    Err(builtins::missing(message))
}
fn own_fact() -> Js {
    object([("own", boolean(true))])
}
fn without(value: Js, key: Js) -> Outcome {
    let out = copy(value);
    pair(port("remove"), out, key)?;
    Ok(out)
}
fn run() -> Outcome {
    let args = Js(2);
    let arg = |i| at(args, i);
    let (a, b, c, d) = (arg(0), arg(1), arg(2), arg(3));
    match string_value(Js(1)).as_str() {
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
        "theme" => names::theme(a, b, c),
        "shape" => elements::shape(a, b, c, d, arg(4)),
        "inputGroups" => elements::input_groups(),
        "inputGroup" => elements::combine(a, b),
        "styleGroups" => elements::style_groups(a, b),
        "outlineGap" => elements::outline_gap(a, b),
        "androidValue" => android::value(a, b, c),
        "selection" => {
            let select = object([("select", a)]);
            wire::accept(android::value(select, b, NONE)?)
        }
        "convertAndroid" => android::convert(a, b, c, d, arg(4)),
        "androidDrawable" => android::drawable(a, b),
        "layerTransform" => android::transform(a),
        "convertView" => android::view(a, b, c, d, arg(4)),
        "returned" => Ok(callbacks::returned(a)),
        "callback" => callbacks::callback_result(a),
        "callbackPlace" => callbacks::point(a),
        "placed" => callbacks::placed(a, b, c),
        "notch" => callbacks::notch(a, b),
        "replaced" => callbacks::replaced(a),
        "fades" => drawing::fades(a, b),
        "layers" => drawing::layers(a, b),
        "drawingGroup" => drawing::combine(a, b),
        "partImage" => drawing::update(a, b, c, d),
        "without" => without(a, b),
        "validate" => program::validate(a, b, c),
        "main" => program::main(a, b, c),
        name => fail(&format!("Unknown value reader {name}")),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn value_readers() -> u32 {
    reply(run())
}
