//! Platform control labels, translation fallback and screen provenance.
use super::date_host::{failure, unknown};
use super::live_dates::{joined, prepared, read, week_start};
use super::word_host::*;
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
        return Err(failure("TypeError", "text.replaceAll is not a function"));
    }
    if !truth(values) || !string_value(value).contains('$') {
        return Ok(value);
    }
    Ok(text(&filled(&string_value(value), values)))
}
/// The text with the values that its `$names` stand for. A name without a value stays.
fn filled(words: &str, values: Js) -> String {
    let mut pieces = words.split('$');
    let mut out = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let end = piece.find(|c| !is_name(c)).unwrap_or(piece.len());
        let (name, rest) = piece.split_at(end);
        let item = if name.is_empty() {
            NONE
        } else {
            member(values, text(name))
        };
        if absent(item) {
            out.push('$');
            out.push_str(name)
        } else {
            out.push_str(&string_value(js_string(item)))
        }
        out.push_str(rest)
    }
    out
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
    let act = |speech| bound(speech, &[state]);
    Ok(object([
        ("say", act(Speech::Say)),
        ("isKnown", act(Speech::Known)),
        ("targetPlatform", target),
        ("dates", act(Speech::Dates)),
        ("complete", act(Speech::Complete)),
    ]))
}
fn or_empty(v: Js) -> Js {
    if v == NONE { fresh() } else { v }
}
/// What a speaker, a label or a count does later, when a screen asks for the word.
#[derive(Clone, Copy)]
pub(crate) enum Speech {
    Say,
    Known,
    Dates,
    Complete,
    Count,
    Error,
}
impl Speech {
    const ALL: [Self; 6] = [
        Self::Say,
        Self::Known,
        Self::Dates,
        Self::Complete,
        Self::Count,
        Self::Error,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Say => "say",
            Self::Known => "known",
            Self::Dates => "dates",
            Self::Complete => "complete",
            Self::Count => "count",
            Self::Error => "error",
        }
    }
    /// Run it on the values that it holds, followed by those of the call.
    pub(super) fn run(self, args: Js) -> Outcome {
        let (a, b, c) = (at(args, 0), at(args, 1), at(args, 2));
        match self {
            Self::Say => say(a, b, or_empty(c)),
            Self::Known => Ok(boolean(known(a, b))),
            Self::Dates => dates::read(a, b),
            Self::Complete => language::complete(a, b, c),
            Self::Count => dates::count(a, b, c, at(args, 3)),
            Self::Error => say(a, b, fresh()),
        }
    }
}
pub(super) fn run(op: &str, args: Js) -> Outcome {
    let (a, b, c) = (at(args, 0), at(args, 1), at(args, 2));
    match op {
        "withLanguage" => language::apply(a, or_empty(b), or_empty(c)),
        "withWords" => language::slots(a, b, c, or_empty(at(args, 3))),
        "speakerAt" => create(or_empty(a), or_empty(b), or_empty(c)),
        _ => {
            let speech = Speech::ALL.into_iter().find(|speech| speech.name() == op);
            speech.ok_or_else(|| unknown(op))?.run(args)
        }
    }
}
