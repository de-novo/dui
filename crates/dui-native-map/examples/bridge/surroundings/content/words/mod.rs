//! Platform control labels, translation fallback and screen provenance.
use super::*;
mod dates;
mod language;
fn member(v: Js, key: Js) -> Js {
    if truth(v) && own(v, key) {
        get(v, key)
    } else {
        NONE
    }
}
fn prepare(op: &str, v: Js) -> Outcome {
    pair(port("prepareValue"), text(op), v)
}
fn locale_names(locale: Js) -> Outcome {
    let cache = port("cache");
    if is_string(locale) && own(cache, locale) {
        return Ok(get(cache, locale));
    }
    let value = prepare("localeNames", locale)?;
    if is_string(locale) && length(keys(cache)) < 256 {
        define(cache, locale, value)
    }
    Ok(value)
}
fn names(locale: Js) -> Result<Vec<Js>, Js> {
    Ok(entries(locale_names(locale)?.field("names"))
        .filter(|&name| truth(member(port("languages"), name)))
        .collect())
}
fn lookup(locale: Js, label: Js) -> Js {
    let key = string_value(label);
    let mut parts = key.split('.');
    let library = text(parts.next().unwrap_or_default());
    let word = parts.next().map_or(NONE, text);
    member(get(get(port("languages"), locale), library), word)
}
fn word(locale: Js, label: Js) -> Outcome {
    let usual = lookup(text("en"), label);
    if !truth(usual) {
        return Ok(NONE);
    }
    for name in names(locale)? {
        let found = lookup(name, label);
        if is_string(found) {
            return Ok(found);
        }
    }
    Ok(if is_string(usual) { usual } else { NONE })
}
fn tag(locale: Js) -> Js {
    text(&string_value(locale).replace('_', "-"))
}
fn known(state: Js, key: Js) -> bool {
    state.field("locale") != NONE || member(state.field("words"), key) != NONE
}
fn say(state: Js, label: Js, values: Js) -> Outcome {
    let own = member(state.field("words"), label);
    let locale = state.field("locale");
    let value = if absent(own) {
        word(locale, label)?
    } else {
        own
    };
    let screen = state.field("screen");
    if !equal(value, own) && !screen.field("language").is("source", "default") {
        let (language, source) = if truth(locale) {
            (tag(locale), "state")
        } else {
            (text("en"), "default")
        };
        set(
            screen,
            text("language"),
            object([("language", language), ("source", text(source))]),
        )
    }
    if value == NONE {
        return Ok(text(""));
    }
    if !is_string(value) {
        return single(port("invalidText"), value);
    }
    if !truth(values) || !string_value(value).contains('$') {
        return Ok(value);
    }
    let pieces = array();
    let mut start = 0;
    let mut i = 0;
    while i < length(value) {
        if !equal(at(value, i), text("$")) {
            i += 1;
            continue;
        }
        let dollar = i;
        i += 1;
        while i < length(value) {
            let code = as_number(apply_pair(port("code"), value, numeric(f64::from(i)))) as u16;
            if code > 127 || !(code as u8).is_ascii_alphanumeric() && code != 95 {
                break;
            }
            i += 1
        }
        if i == dollar + 1 {
            continue;
        }
        let key = slice(value, f64::from(dollar + 1), f64::from(i));
        let item = member(values, key);
        if absent(item) {
            continue;
        }
        append(pieces, slice(value, f64::from(start), f64::from(dollar)));
        append(pieces, item);
        start = i;
    }
    append(pieces, slice(value, f64::from(start), f64::INFINITY));
    pair(port("join"), pieces, text(""))
}
fn create(env: Js, screen: Js, rules: Js) -> Outcome {
    let locale = env.field("locale");
    let translated =
        locale != NONE && (env.yes("isGlobal") || !locale_names(locale)?.is("language", "en"));
    Ok(object([
        ("locale", locale),
        ("words", env.field("words")),
        ("targetPlatform", env.field("targetPlatform")),
        ("isTranslated", boolean(translated)),
        ("screen", screen),
        ("rules", rules),
    ]))
}
fn dispatch() -> Outcome {
    let (a, b, c) = (Js(2), Js(3), Js(4));
    match string_value(Js(1)).as_str() {
        "language" => language::apply(a, b, c),
        "words" => language::slots(a, b, c),
        "complete" => language::complete(a, b, c),
        "speaker" => create(a, b, c),
        "say" => say(a, b, c),
        "known" => Ok(boolean(known(a, b))),
        "count" => dates::count(a, b, c),
        "dates" => dates::read(a, b),
        _ => Ok(NONE),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn speaker() -> u32 {
    reply(dispatch())
}
