//! A control palette can inherit another lookup table. Complete registration
//! from the base back to the requested look, then cache live sets by variant.
use super::*;
fn load(look: Js) -> Outcome {
    let loaded = builtins::lasting("palettes", || Ok(fresh()))?;
    let mut current = look;
    let mut pending = vec![];
    loop {
        if own(loaded, current) {
            break;
        }
        let path = format!(
            "rules/controls/{}.v1.json",
            string_value(js_string(current))
        );
        let value = builtins::parse(builtins::file(&path)?)?;
        let query = object([("op", text("register")), ("look", current)]);
        let parent = single(port("call"), object([("palette", query), ("value", value)]))?;
        pending.push(current);
        if !truth(parent) {
            break;
        }
        if pending.iter().any(|v| equal(*v, parent)) {
            return Err(builtins::cycle());
        }
        current = parent;
    }
    for item in pending.into_iter().rev() {
        define(loaded, item, boolean(true));
    }
    Ok(NONE)
}
/// The color of one token, the tokens that a look has, or the schemes of names.
pub(super) fn run(op: Js, look: Js, input: Js, extra: Js) -> Outcome {
    let sets = builtins::lasting("palette tokens", || Ok(fresh()))?;
    let tokens = equal(op, text("tokens"));
    let key = if tokens {
        let key = field_name(field_name(look, "/", input), "/", extra);
        if own(sets, key) {
            return Ok(get(sets, key));
        }
        key
    } else {
        NONE
    };
    load(look)?;
    let query = if tokens {
        object([
            ("op", op),
            ("look", look),
            ("kind", js_string(input)),
            ("filtered", boolean(!equal(extra, NONE))),
            ("variant", extra),
        ])
    } else if equal(op, text("color")) {
        object([
            ("op", op),
            ("look", look),
            ("name", js_string(input)),
            ("dark", boolean(equal(extra, text("dark")))),
        ])
    } else {
        let names = array();
        for entry in entries(input) {
            if is_string(entry) {
                append(names, entry)
            }
        }
        object([
            ("op", op),
            ("look", look),
            ("names", names),
            ("constants", extra),
        ])
    };
    let result = single(port("call"), object([("palette", query)]))?;
    if tokens {
        let live = builtins::construct(builtins::global("Set"), &[result])?;
        define(sets, key, live);
        Ok(live)
    } else {
        Ok(fallback(result, || NONE))
    }
}
