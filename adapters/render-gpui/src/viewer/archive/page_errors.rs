//! What the execution of a page noted beside its picture: the errors that it raised or caught and
//! went on after, and a text that may not be the application's.

use super::card::Card;
use serde_json::Value;

/// The codes of the notes that list them: those that nobody caught, and those that the page
/// caught and gave to the console.
const RAISED: &str = "page-errors";
const LOGGED: &str = "page-logged-errors";
/// The code of the note that a text over the page can be the development server's own message.
const UNPROVEN: &str = "server-message-unproven";

/// The code of the note that the server has no page at the address and sent this one in its place.
const NOT_FOUND: &str = "page-not-found";

/// The address was taken from a link on an already loaded page.
const LINKED: &str = "linked-route-address";

/// These notes among the diagnostics of a model.
pub(super) fn notes(metadata: &Value) -> impl Iterator<Item = &Value> {
    let diagnostics = metadata["diagnostics"].as_array().into_iter().flatten();
    diagnostics.filter(|note| {
        [RAISED, LOGGED, UNPROVEN, NOT_FOUND, LINKED]
            .iter()
            .any(|code| note["code"] == *code)
    })
}

impl Card {
    /// The errors of the page behind the picture, with their place in the source when it is known.
    pub fn page_errors(&self) -> Vec<&str> {
        self.messages(|code| code == RAISED || code == LOGGED)
    }

    /// Why the picture may show something else than the application.
    pub fn unverified(&self) -> Vec<&str> {
        self.messages(|code| code == UNPROVEN)
    }

    /// That the server has no page at the address of the card.
    pub fn not_found(&self) -> Vec<&str> {
        self.messages(|code| code == NOT_FOUND)
    }

    /// The address chosen from a page that the server already sent.
    pub fn linked_address(&self) -> Vec<&str> {
        self.messages(|code| code == LINKED)
    }

    fn messages(&self, wanted: impl Fn(&str) -> bool) -> Vec<&str> {
        notes(self.drawn_metadata())
            .filter(|note| note["code"].as_str().is_some_and(&wanted))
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
            {"code": "linked-route-address", "message": "/tag/z from a link on /"},
            {"code": "page-errors", "message": raised},
            {"code": "page-logged-errors", "message": "caught"},
            {"code": "server-message-unproven", "message": "whose?"},
        ]);
        let sent = dui_core::source_model::share_styles(model).to_string();
        let mut archive = Archive::read(&sent).expect("model");
        let card = &mut archive.cards[0];
        assert_eq!(card.page_errors(), [raised, "caught"]);
        card.put_model_away();
        assert!(card.component["root"].is_null());
        assert_eq!(card.page_errors(), [raised, "caught"]);
        assert!(card.raised_an_error());
        assert_eq!(card.linked_address(), ["/tag/z from a link on /"]);
        assert_eq!(card.unverified(), ["whose?"]);
    }
}
