//! The errors that the page of a screen raised and went on after, as its execution listed them.

use super::card::Card;
use serde_json::Value;

/// The code of the note that lists them.
const PAGE_ERRORS: &str = "page-errors";

/// The notes among the diagnostics of a model that list errors of the page.
pub(super) fn notes(metadata: &Value) -> impl Iterator<Item = &Value> {
    let diagnostics = metadata["diagnostics"].as_array().into_iter().flatten();
    diagnostics.filter(|note| note["code"] == PAGE_ERRORS)
}

impl Card {
    /// What the page behind the picture raised, with the place in the source when it is known.
    pub fn raised_errors(&self) -> Vec<&str> {
        notes(self.drawn_metadata())
            .filter_map(|note| note["message"].as_str())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::viewer::archive::{Archive, test_support::interactive_fixture_json};
    use serde_json::{Value, json};

    #[test]
    fn a_card_lists_the_errors_of_its_page_also_after_it_gave_its_model_up() {
        let mut model: Value = serde_json::from_str(&interactive_fixture_json()).expect("fixture");
        let raised = "The page raised 1 error(s) and went on. The first: Error: late (src/a.tsx:7)";
        model["diagnostics"] = json!([
            {"code": "unsupported", "message": "something else"},
            {"code": "page-errors", "message": raised},
        ]);
        let sent = dui_core::source_model::share_styles(model).to_string();
        let mut archive = Archive::read(&sent).expect("model");
        let card = &mut archive.cards[0];
        assert_eq!(card.raised_errors(), [raised]);
        card.put_model_away();
        assert!(card.component["root"].is_null());
        assert_eq!(card.raised_errors(), [raised]);
    }
}
