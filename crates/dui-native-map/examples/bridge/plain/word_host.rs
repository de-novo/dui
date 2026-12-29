//! What the word rules ask of their host, answered from the files of the repository.
//! bridge/surroundings/content/word_host.rs asks Node the same questions.
use super::language;
use super::words::Speech;
use super::*;

thread_local! {
    static LANGUAGES: Value = {
        let file = include_str!("../../../../../rules/input/flutter-words.v1.json");
        let file: dui_native_map::FactValue = serde_json::from_str(file).expect("the words");
        scope(&[], |_| date_host::live(file.at("languages")).map(value)).unwrap_or_default()
    };
}
/// The words of every language that Flutter ships.
pub(super) fn languages() -> Outcome {
    Ok(hold(LANGUAGES.with(Value::clone)))
}
/// An operation of the words for later, with these values before its own.
pub(super) fn bound(speech: Speech, held: &[Js]) -> Js {
    let held = held.iter().map(|&held| value(held)).collect();
    hold(Value::Operation(Operation::words(speech, held)))
}
/// How a language chooses the form of a counted word: here its tag, once it is known.
pub(super) fn plurals(locale: Js) -> Outcome {
    let known = language::plural(&string_value(locale), 0.);
    known.map(|_| locale).map_err(|failed| text(&failed))
}
pub(super) fn plural(plurals: Js, number: Js) -> Outcome {
    let form = language::plural(&string_value(plurals), as_number(number));
    form.map(text).map_err(|failed| text(&failed))
}
