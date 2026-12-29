//! A control palette can inherit another lookup table. Complete registration
//! from the base back to the requested look, then cache live sets by variant.
use super::*;
fn load(look: Js) -> Outcome {
    let loaded = port("loaded");
    let mut current = look;
    let mut pending = vec![];
    loop {
        if truth(pair(port("has"), loaded, current)?) {
            break;
        }
        let path = text(&format!(
            "../../rules/controls/{}.v1.json",
            string_value(current)
        ));
        let value = single(port("parse"), single(port("read"), path)?)?;
        let query = object([("op", text("register")), ("look", current)]);
        let parent = single(port("call"), object([("palette", query), ("value", value)]))?;
        pending.push(current);
        if !truth(parent) {
            break;
        }
        if pending.iter().any(|v| equal(*v, parent)) {
            return single(port("overflow"), text("Maximum call stack size exceeded"));
        }
        current = parent;
    }
    for item in pending.into_iter().rev() {
        pair(port("add"), loaded, item)?;
    }
    Ok(NONE)
}
fn run() -> Outcome {
    let (op, look, input, extra) = (Js(1), Js(2), Js(3), Js(4));
    let tokens = equal(op, text("tokens"));
    let key = if tokens {
        let key = field_name(field_name(look, "/", input), "/", extra);
        let cached = pair(port("get"), port("sets"), key)?;
        if truth(cached) {
            return Ok(cached);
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
        let live = single(port("set"), result)?;
        triple(port("store"), port("sets"), key, live)?;
        Ok(live)
    } else {
        Ok(fallback(result, || NONE))
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn look_palette_query() -> u32 {
    reply(run())
}
