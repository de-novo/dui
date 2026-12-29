//! Platform control labels, translation fallback and screen provenance.
use super::builtins::{bound, construct, data, failure, global, items};
use super::date_host::{intl, method};
use super::live_dates::{prepared, read, week_start};
use super::*;
use dui_native_map::{FactValue, preparation::Action as Text};
use std::{cell::RefCell, collections::HashMap};
mod dates;
mod language;
fn member(v: Js, key: Js) -> Js {
    if truth(v) && own(v, key) {
        get(v, key)
    } else {
        NONE
    }
}
/// The names under which a locale can have words, the closest one first.
#[derive(Clone, Default)]
struct Names {
    all: Vec<String>,
    regional: String,
    language: String,
}
thread_local! {
    static NAMES: RefCell<HashMap<String, Names>> = RefCell::default();
}
fn locale_names(locale: Js) -> Result<Names, Js> {
    let key = is_string(locale).then(|| string_value(locale));
    if let Some(known) = key
        .as_ref()
        .and_then(|key| NAMES.with(|cache| cache.borrow().get(key).cloned()))
    {
        return Ok(known);
    }
    let found = read(locale, |fact| Text::LocaleNames.read(fact))?;
    let names = found.map_or_else(Names::default, |v| Names {
        all: v
            .at("names")
            .items()
            .iter()
            .filter_map(FactValue::text)
            .map(str::to_owned)
            .collect(),
        regional: v.string("regional").unwrap_or_default().to_owned(),
        language: v.string("language").unwrap_or_default().to_owned(),
    });
    if let Some(key) = key {
        NAMES.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.len() < 256 {
                cache.insert(key, names.clone());
            }
        })
    }
    Ok(names)
}
fn names(locale: Js) -> Result<Vec<Js>, Js> {
    let all = locale_names(locale)?.all;
    let languages = languages()?;
    Ok(all
        .iter()
        .map(|name| text(name))
        .filter(|&name| truth(member(languages, name)))
        .collect())
}
/// The words of every language that Flutter ships.
fn languages() -> Outcome {
    Ok(data("rules/input/flutter-words.v1.json")?.field("languages"))
}
fn lookup(languages: Js, locale: Js, label: Js) -> Js {
    let key = string_value(label);
    let mut parts = key.split('.');
    let library = text(parts.next().unwrap_or_default());
    let word = parts.next().map_or(NONE, text);
    member(get(get(languages, locale), library), word)
}
fn word(locale: Js, label: Js) -> Outcome {
    let languages = languages()?;
    let usual = lookup(languages, text("en"), label);
    if !truth(usual) {
        return Ok(NONE);
    }
    for name in names(locale)? {
        let found = lookup(languages, name, label);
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
        return without_placeholders(value);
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
            let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
            if !string_value(at(value, i)).chars().all(is_name) {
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
    method(pieces, "join", &[text("")])
}
// Only an object with a method of that name can stand in for a text here.
fn without_placeholders(value: Js) -> Outcome {
    if absent(value.field("replaceAll")) {
        return Err(failure("TypeError", "text.replaceAll is not a function"));
    }
    let names = construct(global("RegExp"), &[text(r"\$(\w+)"), text("g")])?;
    method(value, "replaceAll", &[names, text("")])
}
fn create(env: Js, screen: Js, rules: Js) -> Outcome {
    let locale = env.field("locale");
    let translated =
        locale != NONE && (env.yes("isGlobal") || locale_names(locale)?.language != "en");
    let target = env.field("targetPlatform");
    let state = object([
        ("locale", locale),
        ("words", env.field("words")),
        ("isTranslated", boolean(translated)),
        ("screen", screen),
        ("rules", rules),
    ]);
    // The speaker crosses other host modules, so its members are functions.
    let act = |op: &str| bound(&format!("words.{op}"), &[state]);
    Ok(object([
        ("say", act("say")),
        ("isKnown", act("known")),
        ("targetPlatform", target),
        ("dates", act("dates")),
        ("complete", act("complete")),
    ]))
}
fn or_empty(v: Js) -> Js {
    if v == NONE { fresh() } else { v }
}
pub(super) fn run(op: &str, args: Js) -> Outcome {
    let (a, b, c) = (at(args, 0), at(args, 1), at(args, 2));
    match op {
        "withLanguage" => language::apply(a, or_empty(b), or_empty(c)),
        "withWords" => language::slots(a, b, c, or_empty(at(args, 3))),
        "speakerAt" => create(or_empty(a), or_empty(b), or_empty(c)),
        "complete" => language::complete(a, b, c),
        "say" => say(a, b, or_empty(c)),
        "error" => say(a, b, fresh()),
        "known" => Ok(boolean(known(a, b))),
        "count" => dates::count(a, b, c, at(args, 3)),
        "dates" => dates::read(a, b),
        _ => Err(super::actions::unknown(op)),
    }
}
