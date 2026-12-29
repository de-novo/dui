//! Choose and reuse the Intl formatters. ICU data stays in the host, so a
//! formatter is held there under the serialized form of its request.
use super::*;
const MOST: usize = 256;
thread_local! {
    static LANGUAGES: RefCell<HashMap<String, String>> = RefCell::default();
    static PADDED: RefCell<HashMap<String, bool>> = RefCell::default();
}
fn remember<T>(cache: &RefCell<HashMap<String, T>>, key: String, value: T) {
    let mut cache = cache.borrow_mut();
    if cache.len() >= MOST {
        cache.clear()
    }
    cache.insert(key, value);
}

/// A formatter with an explicit zone is shared across calls. The local zone
/// and lists of locales are left to Intl, as are options that are not plain
/// data: those could lose their value when they are serialized.
pub(super) fn zoned(locale: Js, options: Js) -> Outcome {
    let build = || intl("DateTimeFormat", &[locale, options]);
    let plain = |key| {
        let value = get(options, key);
        value == NONE || is_string(value) || is_boolean(value)
    };
    if !is_string(locale) || !is_string(options.field("timeZone")) || !options.fields().all(plain) {
        return build();
    }
    let caches = port("caches");
    let key = wire(list(&[locale, options]))?;
    let mut writers = caches.field("writers");
    if own(writers, key) {
        return Ok(get(writers, key));
    }
    let writer = build()?;
    if length(keys(writers)) as usize >= MOST {
        writers = fresh();
        set(caches, text("writers"), writers)
    }
    define(writers, key, writer);
    Ok(writer)
}
pub(super) fn utc_writer(locale: Js, format: Js) -> Outcome {
    zoned(locale, write(format, "timeZone", text("UTC")))
}

pub(super) fn language_of(locale: Js) -> Outcome {
    let key = is_string(locale).then(|| string_value(locale));
    if let Some(known) = key
        .as_ref()
        .and_then(|key| LANGUAGES.with(|cache| cache.borrow().get(key).cloned()))
    {
        return Ok(text(&known));
    }
    let language = intl("Locale", &[locale])?.field("language");
    if let Some(key) = key {
        LANGUAGES.with(|cache| remember(cache, key, string_value(language)))
    }
    Ok(language)
}

fn is_padded(locale: Js) -> Result<bool, Js> {
    let key = is_string(locale).then(|| string_value(locale));
    if let Some(known) = key
        .as_ref()
        .and_then(|key| PADDED.with(|cache| cache.borrow().get(key).copied()))
    {
        return Ok(known);
    }
    let writer = utc_writer(locale, object([("timeStyle", text("short"))]))?;
    let early = method(writer, "formatToParts", &[numeric(0.)])?;
    let hour = entries(early).find(|part| part.is("type", "hour"));
    let padded = hour.is_some_and(|part| length(part.field("value")) > 1)
        && !entries(early).any(|part| part.is("type", "dayPeriod"));
    if let Some(key) = key {
        PADDED.with(|cache| remember(cache, key, padded))
    }
    Ok(padded)
}
/// A clock of 24 hours writes the hour as the short time of the language does.
pub(super) fn with_hour(format: Js, locale: Js) -> Outcome {
    if !truth(need(format, "hour")?) || !is_padded(locale)? {
        return Ok(format);
    }
    Ok(write(format, "hour", text("2-digit")))
}

/// A word that stands alone starts with a capital of its language.
pub(super) fn capital(word: Js, locale: Js) -> Outcome {
    need(word, "charAt")?;
    let first = method(slice(word, 0., 1.), "toLocaleUpperCase", &[locale])?;
    Ok(add(first, slice(word, 1., f64::INFINITY)))
}
