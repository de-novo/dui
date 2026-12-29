//! Owns the page before the first step of a replay. That is the page that was asked for, so it has
//! to show the requested component. A step may take it off the page.

use super::evidence_values::record_evidence;
use dui_core::source_model::Diagnostic;
use serde_json::{Map, Value, json};

/// What the worker reports about that page, under the names that the final page has in the output.
const FACTS: [&str; 5] = ["tree", "mount", "settledUrl", "location", "routing"];
/// Where its address stays in the output.
const OPENED: &str = "replayOpened";
const END: &str = "replayEnd";

pub(super) struct OpenedPage(Map<String, Value>);

impl OpenedPage {
    /// Takes the page out of a worker output and leaves its address there.
    pub(super) fn take(output: &mut Value) -> Option<Self> {
        let page = Self::of(output.as_object_mut()?.remove(OPENED)?)?;
        let address = json!({"settledUrl": page.0["settledUrl"], "location": page.0["location"]});
        output[OPENED] = address;
        Some(page)
    }

    /// The page that the worker reports as `page`, when it is a whole one.
    pub(super) fn of(page: Value) -> Option<Self> {
        let Value::Object(page) = page else {
            return None;
        };
        FACTS
            .iter()
            .all(|name| page.contains_key(*name))
            .then_some(Self(page))
    }

    /// Puts this page in the place of the one in `output`, or back again.
    pub(super) fn exchange(&mut self, output: &mut Value) {
        for name in FACTS {
            std::mem::swap(&mut self.0[name], &mut output[name]);
        }
    }
}

/// The address facts of the page that an execution opened, before any step of a replay.
pub(super) fn opened_address(output: &Value) -> &Value {
    output
        .get(OPENED)
        .filter(|page| page.is_object())
        .unwrap_or(output)
}

/// Notes that the page no longer proves the component. It is still the same screen of the map.
pub(super) fn record_lost_component(output: &mut Value) {
    record_evidence(output, END, json!({"requestedComponent": "unproven"}));
}

/// Says that the drawn page is no evidence for the requested component.
pub(super) fn lost_component_diagnostic(output: &Value, component: &str) -> Option<Diagnostic> {
    (output[END]["requestedComponent"] == "unproven").then(|| Diagnostic {
        code: "replay-left-component".to_owned(),
        message: format!(
            "The replay started on {component} and stayed on its screen, but the page at the end is not proven to show {component}. It is drawn as a state of the screen."
        ),
        location: None,
    })
}

#[cfg(test)]
mod tests {
    use super::{OpenedPage, lost_component_diagnostic, opened_address, record_lost_component};
    use serde_json::{Value, json};

    fn page(route: &str) -> Value {
        let url = format!("https://dui.local{route}");
        json!({"tree": {"tag": route}, "mount": {}, "settledUrl": url,
            "location": {"href": url}, "routing": {}})
    }

    #[test]
    fn the_opened_page_changes_places_and_leaves_only_its_address() {
        let mut output = page("/orders");
        output["replayOpened"] = page("/");
        let mut opened = OpenedPage::take(&mut output).expect("a page");
        assert!(output["replayOpened"]["tree"].is_null());
        let after = output.clone();
        opened.exchange(&mut output);
        assert_eq!(output["tree"]["tag"], "/");
        opened.exchange(&mut output);
        assert_eq!(output, after);
        assert_eq!(
            opened_address(&page("/a"))["settledUrl"],
            "https://dui.local/a"
        );
    }

    #[test]
    fn an_incomplete_page_is_no_page() {
        for name in ["tree", "mount", "settledUrl", "location", "routing"] {
            let mut output = page("/orders");
            output["replayOpened"] = page("/");
            output["replayOpened"]
                .as_object_mut()
                .expect("a page")
                .remove(name);
            assert!(OpenedPage::take(&mut output).is_none(), "{name}");
        }
        assert!(OpenedPage::take(&mut page("/")).is_none());
    }

    #[test]
    fn only_a_page_without_the_component_is_reported() {
        let mut output = page("/orders");
        assert!(lost_component_diagnostic(&output, "Home").is_none());
        record_lost_component(&mut output);
        let said = lost_component_diagnostic(&output, "Home").expect("a diagnostic");
        assert!(said.message.contains("not proven to show Home"));
    }
}
