//! What the word rules ask of the JavaScript host. bridge/plain/word_host.rs answers the same
//! questions on plain values.
use super::builtins::{bound as later, data};
use super::date_host::{intl, method};
use super::words::Speech;
use super::*;

/// The words of every language that Flutter ships.
pub(super) fn languages() -> Outcome {
    Ok(data("rules/input/flutter-words.v1.json")?.field("languages"))
}
/// A function that runs an operation of the words later, with these values before its own.
pub(super) fn bound(speech: Speech, held: &[Js]) -> Js {
    later(&format!("words.{}", speech.name()), held)
}
/// How a language chooses the form of a counted word.
pub(super) fn plurals(locale: Js) -> Outcome {
    intl("PluralRules", &[locale])
}
pub(super) fn plural(plurals: Js, number: Js) -> Outcome {
    method(plurals, "select", &[number])
}
