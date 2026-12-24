//! Which data of the drawn screen is mocked, and where each value is from.

use super::card::Card;
use serde_json::Value;

/// How the model starts the origin of a value that no server and no user gave.
const MOCK: &str = "mock:";

/// One mocked value of a screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MockedData {
    /// What the page asked for: the address of a request, a storage key or a slot.
    pub what: String,
    /// Where the value is from.
    pub from: String,
}

impl Card {
    /// The mocked data behind what the card draws now.
    pub fn mocked_data(&self) -> Vec<MockedData> {
        let model = self
            .executed_state()
            .map_or(&self.metadata, |state| &state.metadata);
        let values = model["mockValues"].as_array().into_iter().flatten();
        let mut found: Vec<MockedData> = values.filter_map(|value| self.mocked(value)).collect();
        if let Some(state) = self.states.get(self.active_state)
            && state.is_mock
        {
            found.extend(state.provenance.iter().map(|from| MockedData {
                what: format!("state {}", state.label),
                from: origin(from),
            }));
        }
        found.dedup();
        found
    }

    /// The screens of a model share its values, so a slot of another screen is left out.
    fn mocked(&self, value: &Value) -> Option<MockedData> {
        let from = origin(value["provenance"].as_str()?);
        let slot = value["slot"].as_str();
        if let Some(slot) = slot {
            self.slot_ids.contains(slot).then(|| MockedData {
                what: self
                    .slot_names
                    .get(slot)
                    .map_or(slot, String::as_str)
                    .into(),
                from,
            })
        } else {
            let expression = value["expression"].as_str()?;
            let what = ["execution.resources.", "execution."]
                .into_iter()
                .find_map(|start| expression.strip_prefix(start))
                .unwrap_or(expression);
            Some(MockedData {
                what: what.into(),
                from,
            })
        }
    }
}

fn origin(provenance: &str) -> String {
    provenance
        .strip_prefix(MOCK)
        .unwrap_or(provenance)
        .trim()
        .into()
}

#[cfg(test)]
mod tests {
    use super::{super::Archive, *};
    use crate::viewer::archive::test_support::interactive_fixture_json;
    use serde_json::json;

    fn card(mock_values: Value) -> Card {
        let mut model: Value = serde_json::from_str(&interactive_fixture_json()).expect("fixture");
        model["mockValues"] = mock_values;
        let mut archive = Archive::read(&model.to_string()).expect("model");
        archive.cards.swap_remove(0)
    }

    #[test]
    fn a_mocked_answer_names_its_address_and_where_it_is_from() {
        let card = card(json!([{
            "expression": "execution.resources./api/orders",
            "value": {"body": []},
            "provenance": "mock: written in the selected state"
        }]));
        let expected = MockedData {
            what: "/api/orders".into(),
            from: "written in the selected state".into(),
        };
        assert_eq!(card.mocked_data(), [expected]);
    }

    #[test]
    fn a_sample_session_names_its_key() {
        let card = card(json!([{
            "expression": "execution.storage.account",
            "value": "sample-1",
            "provenance": "mock: sample session, made by dui, for the key read at src/auth.ts:7"
        }]));
        let expected = MockedData {
            what: "storage.account".into(),
            from: "sample session, made by dui, for the key read at src/auth.ts:7".into(),
        };
        assert_eq!(card.mocked_data(), [expected]);
    }

    #[test]
    fn a_slot_of_another_screen_does_not_mark_this_one() {
        let of = |slot: &str| json!({"slot": slot, "value": 1, "provenance": "mock: type number"});
        let card = card(json!([of("slot:orders"), of("slot:elsewhere")]));
        let what: Vec<String> = card
            .mocked_data()
            .into_iter()
            .map(|data| data.what)
            .collect();
        assert_eq!(what, ["orders"]);
    }

    #[test]
    fn a_screen_without_mocked_values_has_no_mark() {
        assert!(card(json!([])).mocked_data().is_empty());
    }
}
