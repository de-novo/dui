//! Owns what an error means that the page itself handed to `reportError()`. The page dealt with it
//! and went on, as a framework does that draws a part again, so the page it ends as still counts.

use dui_core::source_model::Diagnostic;
use serde_json::Value;

fn first(output: &Value) -> Option<(&Value, usize)> {
    let errors = output.get("reportedErrors")?.as_array()?;
    Some((errors.first()?, errors.len()))
}

/// The note that a drawn page reported errors.
pub(super) fn reported_errors_diagnostic(output: &Value) -> Option<Diagnostic> {
    let (error, count) = first(output)?;
    Some(Diagnostic {
        code: "page-reported-errors".to_owned(),
        message: format!(
            "The page reported {count} error(s) itself and went on. The first: {}",
            message(error)
        ),
        location: None,
    })
}

/// Why a run ended without the asked page. An error that the page reported on the way is the likely
/// cause, so it is told together with what is missing.
pub(super) fn with_reported_error(reason: String, output: &Value) -> String {
    match first(output) {
        Some((error, _)) => format!("{reason}; the page reported {}", message(error)),
        None => reason,
    }
}

fn message(error: &Value) -> String {
    let message = error["message"].as_str().unwrap_or("an unknown error");
    match error["name"].as_str() {
        Some(name) if !name.is_empty() && !message.starts_with(name) => {
            format!("{name}: {message}")
        }
        _ => message.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{reported_errors_diagnostic, with_reported_error};
    use serde_json::json;

    #[test]
    fn only_a_page_that_reported_an_error_says_so() {
        let silent = json!({"reportedErrors": []});
        assert!(reported_errors_diagnostic(&silent).is_none());
        assert_eq!(with_reported_error("no root".into(), &silent), "no root");

        let told = json!({"reportedErrors": [
            {"name": "TypeError", "message": "no label"}, {"message": "again"}]});
        let note = reported_errors_diagnostic(&told).expect("a note");
        assert!(note.message.contains("2 error(s)"), "{}", note.message);
        assert!(note.message.ends_with("TypeError: no label"));
        assert_eq!(
            with_reported_error("no root".into(), &told),
            "no root; the page reported TypeError: no label"
        );
    }
}
