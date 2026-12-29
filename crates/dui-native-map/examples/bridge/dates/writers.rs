//! Choose how a language writes the hour and the first letter of a word.
use super::*;

pub(super) fn utc_writer(locale: Js, format: Js) -> Outcome {
    zoned(locale, write(format, "timeZone", text("UTC")))
}

fn is_padded(locale: Js) -> Result<bool, Js> {
    let writer = utc_writer(locale, object([("timeStyle", text("short"))]))?;
    let early = written_parts(writer, numeric(0.))?;
    let hour = entries(early).find(|part| part.is("type", "hour"));
    Ok(
        hour.is_some_and(|part| string_value(part.field("value")).chars().count() > 1)
            && !entries(early).any(|part| part.is("type", "dayPeriod")),
    )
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
    let first = upper(slice(word, 0., 1.), locale)?;
    Ok(add(first, slice(word, 1., f64::INFINITY)))
}
