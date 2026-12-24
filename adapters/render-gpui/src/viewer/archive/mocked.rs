//! Which data of the drawn screen is mocked, and where each value is from.

use super::card::Card;
use serde_json::Value;

/// How the model starts the origin of a value that no server and no user gave.
const MOCK: &str = "mock:";

/// How the origin of a value starts that the application's own sign-in form stored.
const OWN_FORM: &str = "signed in by the app's own form";

/// What a caption says about a screen with values that no server gave.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DataMark {
    Mocked,
    /// The application wrote the values itself when its form was submitted.
    OwnSignIn,
}

impl DataMark {
    /// The words of the mark, from the fullest to the shortest.
    pub fn words(self) -> &'static [&'static str] {
        match self {
            Self::Mocked => &["mock data"],
            Self::OwnSignIn => &[OWN_FORM, "own sign-in"],
        }
    }
}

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
        if let Some(shown) = self.shown_state() {
            found.push(MockedData {
                what: format!("state {}", shown.name),
                from: format!("shown instead of the default state: {}", shown.reason),
            });
        }
        found.dedup();
        found
    }

    /// The mark of the data behind the card. The application's own sign-in counts only when nothing else is mocked.
    pub fn data_mark(&self) -> Option<DataMark> {
        let data = self.mocked_data();
        if data.is_empty() {
            None
        } else if data.iter().all(|data| data.from.starts_with(OWN_FORM)) {
            Some(DataMark::OwnSignIn)
        } else {
            Some(DataMark::Mocked)
        }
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

/// What a card that gives its model up still needs to name its mocked data.
pub(super) fn only_origins(metadata: &Value) -> Value {
    let values = metadata["mockValues"].as_array().into_iter().flatten();
    let origins: Vec<Value> = values
        .map(|value| {
            let kept = ["slot", "expression", "provenance"];
            let fields = kept.map(|name| (name.to_owned(), value[name].clone()));
            Value::Object(fields.into_iter().collect())
        })
        .collect();
    if origins.is_empty() {
        Value::Null
    } else {
        serde_json::json!({ "mockValues": origins })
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
    fn a_screen_behind_the_own_form_says_so_unless_other_data_is_mocked() {
        let stored = json!({
            "expression": "execution.storage.account",
            "value": "{}",
            "provenance": "mock: signed in by the app's own form at /login"
        });
        let answer = json!({
            "expression": "execution.resources./api/orders",
            "value": {"body": []},
            "provenance": "mock: written in the selected state"
        });
        let mark = |values: Value| card(values).data_mark();
        assert_eq!(mark(json!([stored])), Some(DataMark::OwnSignIn));
        assert_eq!(mark(json!([stored, answer])), Some(DataMark::Mocked));
        assert_eq!(mark(json!([])), None);
    }

    #[test]
    fn a_state_shown_instead_of_the_default_says_why() {
        let mut model: Value = serde_json::from_str(&interactive_fixture_json()).expect("fixture");
        let reason = "it draws nothing while it waits for GET /me";
        model["screens"][0]["shownState"] = json!({"name": "default@error", "reason": reason});
        let mut archive = Archive::read(&model.to_string()).expect("model");
        let card = archive.cards.swap_remove(0);
        let expected = MockedData {
            what: "state default@error".into(),
            from: format!("shown instead of the default state: {reason}"),
        };
        assert_eq!(card.mocked_data(), [expected]);
        assert_eq!(card.data_mark(), Some(DataMark::Mocked));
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
    fn a_drawn_card_that_gave_its_model_up_still_names_its_mocked_data() {
        let mut model: Value = serde_json::from_str(&interactive_fixture_json()).expect("fixture");
        model["mockValues"] = json!([
            {"slot": "slot:orders", "value": 1, "provenance": "mock: type number"},
            {"expression": "execution.storage.account", "value": "{}", "provenance": "mock: a"},
        ]);
        let sent = dui_core::source_model::share_styles(model).to_string();
        let mut archive = Archive::read(&sent).expect("model");
        let card = &mut archive.cards[0];
        let (data, mark) = (card.mocked_data(), card.data_mark());
        assert_eq!(data.len(), 2);
        card.put_model_away();
        assert!(card.component["root"].is_null());
        assert_eq!((card.mocked_data(), card.data_mark()), (data, mark));
    }

    #[test]
    fn a_screen_without_mocked_values_has_no_mark() {
        assert!(card(json!([])).mocked_data().is_empty());
    }
}
