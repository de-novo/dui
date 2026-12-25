//! Owns what the errors mean that a page raised and went on after: those it handed to
//! `reportError()`, those in a timer or an event, and rejected promises that nobody handled. A
//! browser keeps the page that is drawn and lists the errors, so the page still counts.

use dui_core::source_model::Diagnostic;
use serde_json::Value;

fn first(output: &Value) -> Option<(&Value, usize)> {
    let errors = output.get("errors")?.as_array()?;
    Some((errors.first()?, errors.len()))
}

/// The note that a drawn page raised errors.
pub(super) fn page_errors_diagnostic(output: &Value) -> Option<Diagnostic> {
    let (error, count) = first(output)?;
    Some(Diagnostic {
        code: "page-errors".to_owned(),
        message: format!(
            "The page raised {count} error(s) and went on. The first: {}",
            message(error)
        ),
        location: None,
    })
}

/// Why a run ended without the asked page. An error on the way is the likely cause, so it is told
/// together with what is missing.
pub(super) fn with_page_error(reason: String, output: &Value) -> String {
    match first(output) {
        Some((error, _)) => format!("{reason}; the page raised {}", message(error)),
        None => reason,
    }
}

/// The name of an error, its message and its place in the source, when a source map tells it.
pub(super) fn message(error: &Value) -> String {
    let message = error["message"].as_str().unwrap_or("an unknown error");
    let named = match error["name"].as_str() {
        Some(name) if !name.is_empty() && !message.starts_with(name) => {
            format!("{name}: {message}")
        }
        _ => message.to_owned(),
    };
    let place = &error["place"];
    match (place["file"].as_str(), place["line"].as_u64()) {
        (Some(file), Some(line)) => format!("{named} ({file}:{line})"),
        _ => named,
    }
}

#[cfg(test)]
mod tests {
    use super::{page_errors_diagnostic, with_page_error};
    use serde_json::json;

    #[test]
    fn only_a_page_that_raised_an_error_says_so() {
        let silent = json!({"errors": []});
        assert!(page_errors_diagnostic(&silent).is_none());
        assert_eq!(with_page_error("no root".into(), &silent), "no root");

        let told = json!({"errors": [
            {"name": "TypeError", "message": "no label",
                "place": {"file": "src/label.tsx", "line": 7, "column": 3}},
            {"message": "again"}]});
        let note = page_errors_diagnostic(&told).expect("a note");
        assert!(note.message.contains("2 error(s)"), "{}", note.message);
        assert!(
            note.message
                .ends_with("TypeError: no label (src/label.tsx:7)")
        );
        assert_eq!(
            with_page_error("no root".into(), &told),
            "no root; the page raised TypeError: no label (src/label.tsx:7)"
        );
    }
}
