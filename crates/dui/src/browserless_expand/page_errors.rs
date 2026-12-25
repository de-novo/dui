//! Owns what the errors mean that a page raised and went on after: those it handed to
//! `reportError()`, those in a timer or an event, and rejected promises that nobody handled. A
//! browser keeps the page that is drawn and lists the errors, so the page still counts. An error
//! that the page caught and gave to `console.error()` is listed apart: the page dealt with it.

use dui_core::source_model::Diagnostic;
use serde_json::Value;

fn first<'o>(output: &'o Value, list: &str) -> Option<(&'o Value, usize)> {
    let errors = output.get(list)?.as_array()?;
    Some((errors.first()?, errors.len()))
}

/// Whether something of the page failed, caught or not.
pub(super) fn has_failed(output: &Value) -> bool {
    first(output, "errors")
        .or_else(|| first(output, "loggedErrors"))
        .is_some()
}

/// Whether an error stopped a part of the page, also one that a library reported in its place.
pub(super) fn threw(output: &Value) -> bool {
    output["moduleError"].is_object() || first(output, "errors").is_some()
}

/// A live page showing a boundary in place of a failed subtree. Other caught errors
/// remain diagnostics, even when they have the same message or a source location.
pub(super) fn boundary_failure(output: &Value) -> Option<String> {
    output["loggedErrors"]
        .as_array()?
        .iter()
        .find(|error| error["boundary"] == true)
        .map(|error| format_error(error, "\n"))
}

/// The notes that a drawn page raised errors, and that it logged some that it caught.
pub(super) fn page_errors_diagnostics(output: &Value) -> impl Iterator<Item = Diagnostic> {
    let note = |list, code: &str, did: &str| {
        let (error, count) = first(output, list)?;
        Some(Diagnostic {
            code: code.to_owned(),
            message: format!(
                "The page {did} {count} error(s) and went on. The first: {}",
                message(error)
            ),
            location: None,
        })
    };
    let raised = note("errors", "page-errors", "raised");
    let logged = note("loggedErrors", "page-logged-errors", "caught");
    raised.into_iter().chain(logged)
}

/// The note that something covers the page which can be the server's own message to the developer.
/// Nothing proves whose it is, so it is drawn.
pub(super) fn unproven_message_diagnostic(output: &Value) -> Option<Diagnostic> {
    const SHOWN: usize = 200;
    let text = output["served"]["unprovenMessage"].as_str()?;
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let start: String = words.chars().take(SHOWN).collect();
    let rest = if start == words { "" } else { "…" };
    Some(Diagnostic {
        code: "server-message-unproven".to_owned(),
        message: format!(
            "The text over the page can be a message of the development server or a part of the application: “{start}{rest}”"
        ),
        location: None,
    })
}

/// Why a run ended without the asked page. An error on the way is the likely cause, so it is told
/// together with what is missing.
pub(super) fn with_page_error(reason: String, output: &Value) -> String {
    match likely_cause(output) {
        Some(error) => format!("{reason}{RAISED}{error}"),
        None => reason,
    }
}

const RAISED: &str = "; the page raised ";

fn likely_cause(output: &Value) -> Option<String> {
    let (error, _) = first(output, "errors").or_else(|| first(output, "loggedErrors"))?;
    Some(message(error))
}

/// The same `reason` for a card, which shows only the beginning of a long one: the error of the
/// page, with its place, comes before what dui says of it.
pub(super) fn page_error_first(reason: String, output: &Value) -> String {
    let Some(error) = likely_cause(output) else {
        return reason;
    };
    match reason.strip_suffix(&format!("{RAISED}{error}")) {
        Some(own) => format!("{error}; {own}"),
        None => reason,
    }
}

/// The name of an error, its message and its place in the source, when a source map tells it.
pub(super) fn message(error: &Value) -> String {
    format_error(error, " ")
}

// A card shortens each line to fit. Give the mapped location a line of its own there.
fn format_error(error: &Value, separator: &str) -> String {
    let message = error["message"].as_str().unwrap_or("an unknown error");
    let named = match error["name"].as_str() {
        Some(name) if !name.is_empty() && !message.starts_with(name) => {
            format!("{name}: {message}")
        }
        _ => message.to_owned(),
    };
    let place = &error["place"];
    match (place["file"].as_str(), place["line"].as_u64()) {
        (Some(file), Some(line)) => format!("{named}{separator}({file}:{line})"),
        _ => named,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        boundary_failure, has_failed, page_error_first, page_errors_diagnostics, threw,
        unproven_message_diagnostic, with_page_error,
    };
    use serde_json::json;

    #[test]
    fn only_a_mounted_boundary_fails_the_card_and_no_place_is_invented() {
        let log = json!({"message":"warning","place":{"file":"src/log.ts","line":7}});
        let output = json!({"loggedErrors":[log]});
        assert_eq!(boundary_failure(&output), None);
        let failure = json!({"name":"Error","message":"broken","boundary":true});
        let mut output = json!({"loggedErrors":[log, failure]});
        assert_eq!(boundary_failure(&output).as_deref(), Some("Error: broken"));
        output["loggedErrors"][1]["place"] = json!({"file":"src/page.tsx","line":4});
        assert_eq!(
            boundary_failure(&output).as_deref(),
            Some("Error: broken\n(src/page.tsx:4)")
        );
    }

    #[test]
    fn an_error_of_the_page_is_told_from_a_page_that_is_missing_something() {
        assert!(threw(&json!({"moduleError": {"message": "a"}})));
        assert!(threw(&json!({"errors": [{"message": "a"}]})));
        let silent = json!({"moduleError": null, "errors": [], "loggedErrors": [{"message": "a"}]});
        assert!(!threw(&silent));
    }

    #[test]
    fn a_text_that_can_be_the_servers_is_quoted_in_short() {
        assert!(unproven_message_diagnostic(&json!({"served": {"message": "a"}})).is_none());
        let note = |text: &str| {
            let output = json!({"served": {"unprovenMessage": text}});
            unproven_message_diagnostic(&output)
                .expect("a note")
                .message
        };
        assert!(note("Confirm\n order").ends_with("“Confirm order”"));
        assert!(note(&"é".repeat(201)).ends_with("é…”"));
    }

    #[test]
    fn only_a_page_that_raised_an_error_says_so() {
        let silent = json!({"errors": []});
        assert_eq!(page_errors_diagnostics(&silent).count(), 0);
        assert!(!has_failed(&silent));
        assert_eq!(with_page_error("no root".into(), &silent), "no root");

        let told = json!({"errors": [
            {"name": "TypeError", "message": "no label",
                "place": {"file": "src/label.tsx", "line": 7, "column": 3}},
            {"message": "again"}]});
        let note = page_errors_diagnostics(&told).next().expect("a note");
        assert!(note.message.contains("2 error(s)"), "{}", note.message);
        assert!(
            note.message
                .ends_with("TypeError: no label (src/label.tsx:7)")
        );
        let reason = with_page_error("no root".into(), &told);
        assert_eq!(
            reason,
            "no root; the page raised TypeError: no label (src/label.tsx:7)"
        );
        assert_eq!(
            page_error_first(reason, &told),
            "TypeError: no label (src/label.tsx:7); no root"
        );
        assert_eq!(page_error_first("no server".into(), &told), "no server");
    }

    #[test]
    fn an_error_that_the_page_caught_is_a_note_of_its_own() {
        let caught = json!({"errors": [], "loggedErrors": [{"name": "Error", "message": "a"}]});
        assert!(has_failed(&caught));
        let notes: Vec<_> = page_errors_diagnostics(&caught).collect();
        let [note] = &notes[..] else {
            panic!("one note: {notes:?}");
        };
        assert_eq!(note.code, "page-logged-errors");
        assert!(
            note.message
                .ends_with("caught 1 error(s) and went on. The first: Error: a")
        );
        assert_eq!(
            with_page_error("no root".into(), &caught),
            "no root; the page raised Error: a"
        );
    }
}
