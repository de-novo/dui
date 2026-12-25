//! The errors that the page of a screen raised or caught and went on after, as its execution
//! listed them.

use super::card::Card;
use serde_json::Value;

/// The codes of the notes that list them: those that nobody caught, and those that the page
/// caught and gave to the console.
const RAISED: &str = "page-errors";
const LOGGED: &str = "page-logged-errors";

/// The notes among the diagnostics of a model that list errors of the page.
pub(super) fn notes(metadata: &Value) -> impl Iterator<Item = &Value> {
    let diagnostics = metadata["diagnostics"].as_array().into_iter().flatten();
    diagnostics.filter(|note| note["code"] == RAISED || note["code"] == LOGGED)
}

impl Card {
    /// The errors of the page behind the picture, with their place in the source when it is known.
    pub fn page_errors(&self) -> Vec<&str> {
        notes(self.drawn_metadata())
            .filter_map(|note| note["message"].as_str())
            .collect()
    }

    /// Whether the page raised an error that nobody caught.
    pub fn raised_an_error(&self) -> bool {
        notes(self.drawn_metadata()).any(|note| note["code"] == RAISED)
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
            {"code": "page-logged-errors", "message": "caught"},
        ]);
        let sent = dui_core::source_model::share_styles(model).to_string();
        let mut archive = Archive::read(&sent).expect("model");
        let card = &mut archive.cards[0];
        assert_eq!(card.page_errors(), [raised, "caught"]);
        card.put_model_away();
        assert!(card.component["root"].is_null());
        assert_eq!(card.page_errors(), [raised, "caught"]);
        assert!(card.raised_an_error());
    }
}
