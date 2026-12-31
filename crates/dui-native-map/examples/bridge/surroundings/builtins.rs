//! The functions of the JavaScript host itself, and the values that must last
//! between two calls. A converter asks for them here, so no module on the Node
//! side has to hand them over.
use super::*;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn globals() -> Js;
    safe fn kept() -> Js;
    safe fn later(operation: Js, held: Js) -> Js;
    safe fn type_name(value: Js) -> Js;
}
fn absent(v: Js) -> bool {
    v == NONE || null(v)
}
pub(super) fn global(name: &str) -> Js {
    globals().field(name)
}
/// A function that must stay on the Node side: the JSON codec with its cache,
/// and the weak maps that name live SDK objects.
pub(super) fn host(name: &str) -> Js {
    kept().field(name)
}
/// Send a request without opaque objects to the serializing reader.
pub(super) fn wire(request: Js) -> Outcome {
    single(host("call"), request)
}
/// The same, for a reader that answers `null` when it has no value.
pub(in super::super) fn answer(request: Js) -> Outcome {
    let reply = wire(request)?;
    Ok(if null(reply) { NONE } else { reply })
}
/// The value of an Android attribute that sets nothing. It is always the same.
pub(super) fn nothing() -> Js {
    host("nothing")
}
/// What `typeof` answers.
pub(super) fn kind(value: Js) -> Js {
    type_name(value)
}
/// Call a function of the host that needs a receiver.
pub(super) fn apply(function: Js, receiver: Js, args: Js) -> Outcome {
    triple(global("Reflect").field("apply"), function, receiver, args)
}
/// Call a method that the host is known to have.
pub(super) fn method(target: Js, name: &str, args: &[Js]) -> Outcome {
    apply(target.field(name), target, list(args))
}
/// Read a member of a value that the application must have given.
pub(super) fn required(target: Js, name: &str) -> Outcome {
    if !absent(target) {
        return Ok(target.field(name));
    }
    let what = if null(target) { "null" } else { "undefined" };
    let message = format!("Cannot read properties of {what} (reading '{name}')");
    Err(failure("TypeError", &message))
}
/// Call a method of a value of the application, which can lack it. `source` is
/// what the failure calls the value.
pub(super) fn checked_method(target: Js, name: &str, args: &[Js], source: &str) -> Outcome {
    if !equal(kind(required(target, name)?), text("function")) {
        let message = format!("{source}.{name} is not a function");
        return Err(failure("TypeError", &message));
    }
    method(target, name, args)
}
pub(super) fn construct(class: Js, args: &[Js]) -> Outcome {
    pair(global("Reflect").field("construct"), class, list(args))
}
/// An exception of the host. The outermost caller throws it, after all frames
/// of Rust have ended.
pub(super) fn raised(class: &str, message: Js) -> Js {
    match construct(global(class), &[message]) {
        Ok(error) => object([("failed", boolean(true)), ("error", error)]),
        Err(failed) => failed,
    }
}
pub(super) fn failure(class: &str, message: &str) -> Js {
    raised(class, text(message))
}
/// What the host throws for a value that holds itself.
pub(super) fn cycle() -> Js {
    failure("RangeError", "Maximum call stack size exceeded")
}
/// What `String` makes of any value.
pub(super) fn written(value: Js) -> Outcome {
    single(global("String"), value)
}
/// A map with the values themselves as keys, from a list of pairs.
pub(super) fn map(pairs: Js) -> Outcome {
    construct(global("Map"), &[pairs])
}
/// What such a map holds for a value.
pub(super) fn found_in(map: Js, key: Js) -> Outcome {
    method(map, "get", &[key])
}
/// Add a value to a set.
pub(super) fn add_once(set: Js, value: Js) -> Outcome {
    method(set, "add", &[value])
}
/// Whether a set has a value.
pub(super) fn holds(set: Js, value: Js) -> Result<bool, Js> {
    Ok(truth(method(set, "has", &[value])?))
}
/// Keep a value in a map under a key.
pub(super) fn note_in(map: Js, key: Js, value: Js) -> Outcome {
    method(map, "set", &[key, value])
}
/// The items of anything that the host can walk through.
pub(super) fn listed(source: Js) -> Outcome {
    method(global("Array"), "from", &[source])
}
/// Call a function of the application with a receiver.
pub(super) fn called_on(function: Js, receiver: Js, args: &[Js]) -> Outcome {
    apply(function, receiver, list(args))
}
/// Send a request in which an absent part is `null` on the wire, not a missing key.
pub(super) fn wire_with_nulls(request: Js) -> Outcome {
    pair(host("call"), request, bound("styles.shadowField", &[]))
}
pub(super) fn new_map() -> Outcome {
    construct(global("Map"), &[])
}
pub(super) fn new_set() -> Outcome {
    construct(global("Set"), &[])
}
pub(super) fn parse(json: Js) -> Outcome {
    single(global("JSON").field("parse"), json)
}
pub(super) fn serialize(value: Js) -> Outcome {
    single(global("JSON").field("stringify"), value)
}
/// A value that is made once and then stays the same object.
pub(in super::super) fn lasting(name: &str, make: impl FnOnce() -> Outcome) -> Outcome {
    let all = kept();
    let key = text(name);
    if !own(all, key) {
        set(all, key, make()?)
    }
    Ok(get(all, key))
}
/// Put another object in the place of a lasting one.
pub(super) fn replace(name: &str, value: Js) {
    set(kept(), text(name), value)
}
pub(in super::super) fn nil() -> Js {
    lasting("null", || parse(text("null"))).unwrap_or(NONE)
}
/// A text file of the repository, by its path from the root.
pub(super) fn file(path: &str) -> Outcome {
    let files = method(global("process"), "getBuiltinModule", &[text("node:fs")])?;
    let place = construct(global("URL"), &[text(path), host("root")])?;
    pair(files.field("readFileSync"), place, text("utf8"))
}
/// A JSON file of the repository. It is read once.
pub(super) fn data(path: &str) -> Outcome {
    lasting(path, || parse(file(path)?))
}

/// A fact that a rule needs and that nobody gave. Its message is the reason in
/// the result. The host keeps the list of these errors, not of their owners.
pub(super) fn missing(message: Js) -> Js {
    noted("missing", message)
}
pub(super) fn is_missing(error: Js) -> bool {
    is_noted("missing", error)
}
/// The message of such an error. Any other failure stays one.
pub(super) fn reason_of(failed: Js) -> Outcome {
    let error = failed.field("error");
    if is_missing(error) {
        Ok(error.field("message"))
    } else {
        Err(failed)
    }
}
/// The message of any failure.
pub(super) fn message_of(failed: Js) -> Js {
    failed.field("error").field("message")
}
/// An error that a later reader must know again.
pub(super) fn noted(list: &str, message: Js) -> Js {
    let made = raised("Error", message);
    let added = lasting(list, || construct(global("WeakSet"), &[]))
        .and_then(|all| method(all, "add", &[made.field("error")]));
    match added {
        Ok(_) => made,
        Err(failed) => failed,
    }
}
pub(super) fn is_noted(list: &str, error: Js) -> bool {
    lasting(list, || construct(global("WeakSet"), &[]))
        .and_then(|all| method(all, "has", &[error]))
        .is_ok_and(truth)
}

/// The names of the files in a folder of the repository.
pub(super) fn folder(path: &str) -> Outcome {
    let files = method(global("process"), "getBuiltinModule", &[text("node:fs")])?;
    let place = construct(global("URL"), &[text(path), host("root")])?;
    single(files.field("readdirSync"), place)
}

/// A function of the host that runs an operation of `live_actions` later, with
/// these arguments before its own.
pub(in super::super) fn bound(operation: &str, held: &[Js]) -> Js {
    later(text(operation), list(held))
}

/// The items that an iterator of the application gives, at most `most` of them.
/// The iterator is closed where the host would close it.
/// `refusal` is what the failure says about a value without an iterator.
pub(super) fn items(source: Js, refusal: &str, most: Option<u32>) -> Outcome {
    let symbol = global("Symbol").field("iterator");
    let start = if absent(source) {
        NONE
    } else {
        get(source, symbol)
    };
    if !equal(kind(start), text("function")) {
        return Err(failure("TypeError", refusal));
    }
    let Some(most) = most else {
        return method(global("Array"), "from", &[source]);
    };
    let steps = apply(start, source, array())?;
    let next = steps.field("next");
    let out = array();
    while length(out) < most {
        let step = apply(next, steps, array())?;
        if step.yes("done") {
            return Ok(out);
        }
        append(out, step.field("value"))
    }
    if !absent(steps.field("return")) {
        method(steps, "return", &[])?;
    }
    Ok(out)
}
/// The first `most` items of a value that a list pattern takes apart.
pub(super) fn parted(source: Js, most: u32) -> Outcome {
    let what = string_value(kind(source));
    let what = match what.as_str() {
        "undefined" => what,
        "object" if null(source) => "object null".to_owned(),
        "object" => what,
        _ => format!("{what} {}", string_value(js_string(source))),
    };
    let refusal = format!("{what} is not iterable (cannot read property Symbol(Symbol.iterator))");
    items(source, &refusal, Some(most))
}
/// Add the items of a list or of a text, as `push(...items)` does.
pub(super) fn push(target: Js, more: Js) -> Outcome {
    let refusal = "Spread syntax requires ...iterable[Symbol.iterator] to be a function";
    extend_array(target, items(more, refusal, None)?);
    Ok(NONE)
}
/// A copy without some members.
pub(super) fn without(source: Js, names: Js) -> Outcome {
    let out = copy(source);
    for name in entries(names) {
        remove(out, name)?;
    }
    Ok(out)
}
pub(super) fn remove(target: Js, name: Js) -> Outcome {
    pair(global("Reflect").field("deleteProperty"), target, name)
}

/// The SDK type of a live object.
pub(in super::super) fn type_of(value: Js) -> Outcome {
    single(host("typeOf"), value)
}
/// Why a live value could not be read.
pub(super) fn problem_of(value: Js) -> Outcome {
    single(host("problemOf"), value)
}
pub(super) fn set_type(value: Js, kind: Js) -> Outcome {
    pair(host("tag"), value, kind)
}
/// An empty value that keeps the reason why there is no other one.
pub(super) fn explained(reason: Js) -> Outcome {
    let value = single(global("Object").field("freeze"), fresh())?;
    pair(host("explain"), value, reason)
}
/// Send requests that hold live objects. They come back as the same ones.
pub(super) fn exchange(request: Js, widget: bool) -> Outcome {
    pair(host("exchange"), request, boolean(widget))
}
/// Send a request that tells the SDK type of each object in it.
pub(super) fn wire_with_types(request: Js) -> Outcome {
    pair(host("call"), request, host("withTypes"))
}
/// What `Number` makes of any value.
pub(super) fn number(value: Js) -> Outcome {
    single(global("Number"), value)
}
/// A copy that shares nothing with the value.
pub(super) fn cloned(value: Js) -> Outcome {
    single(global("structuredClone"), value)
}
/// A record that no name reaches but its own.
pub(super) fn bare() -> Outcome {
    single(global("Object").field("create"), nil())
}
/// Whether UTF-8 can carry a text.
pub(super) fn well_formed(text: Js) -> Result<bool, Js> {
    Ok(truth(method(text, "isWellFormed", &[])?))
}
/// Whether a text ends with another one. `source` is what a failure calls the value.
pub(super) fn ends_with(value: Js, end: &str, source: &str) -> Outcome {
    checked_method(value, "endsWith", &[text(end)], source)
}
/// A set of these values.
pub(super) fn set_of(values: Js) -> Outcome {
    construct(global("Set"), &[values])
}
/// How many signs a text shows. The host has the tables of Unicode for it.
pub(super) fn graphemes(value: Js) -> Outcome {
    let segmenter = lasting("graphemes", || {
        let options = object([("granularity", text("grapheme"))]);
        construct(global("Intl").field("Segmenter"), &[text("en"), options])
    })?;
    let segments = method(segmenter, "segment", &[value])?;
    let segments = items(segments, "segments is not iterable", None)?;
    Ok(numeric(f64::from(length(segments))))
}
/// What `parseFloat` reads from any value.
pub(super) fn parse_float(value: Js) -> Outcome {
    single(global("Number").field("parseFloat"), value)
}
/// A number with this many decimals, as a text.
pub(super) fn fixed(number: Js, digits: Js) -> Outcome {
    method(number, "toFixed", &[digits])
}
/// The host of a link, and an empty text for what is no link.
pub(super) fn url_host(link: Js) -> Outcome {
    let class = global("URL");
    if !truth(method(class, "canParse", &[link])?) {
        return Ok(text(""));
    }
    Ok(construct(class, &[link])?.field("host"))
}
/// The sign of a code point.
pub(super) fn sign(code: u32) -> Js {
    let made = method(
        global("String"),
        "fromCodePoint",
        &[numeric(f64::from(code))],
    );
    made.unwrap_or(NONE)
}
/// The UTF-16 units of a text.
pub(super) fn units(text: Js) -> Result<Vec<u16>, Js> {
    let unit = |place| method(text, "charCodeAt", &[numeric(f64::from(place))]);
    let units = (0..length(text)).map(|place| Ok(as_number(unit(place)?) as u16));
    units.collect()
}
/// The texts of a list as one.
pub(super) fn joined(parts: Js) -> Outcome {
    method(parts, "join", &[text("")])
}
/// A part of a list or a text. A place below zero counts from the end.
pub(super) fn cut(source: Js, start: Js, end: Js) -> Outcome {
    method(source, "slice", &[start, end])
}
/// Put these items before those of a list.
pub(super) fn put_first(target: Js, more: Js) -> Outcome {
    apply(target.field("unshift"), target, more)
}
/// The length of a list with this number of items.
pub(super) fn list_length(count: Js) -> Result<u32, Js> {
    Ok(crate::views::live::collection::array_length(count))
}
/// Send a request about a layout. An anchor that two parts share is sent once.
pub(super) fn wire_with_anchors(request: Js) -> Outcome {
    pair(host("call"), request, host("anchor"))
}
