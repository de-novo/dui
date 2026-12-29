//! An indexed factory supplies the default error title and its retry button.
use super::{Fixture, Result, Value, json, section, sections, slot, tree};

pub(in super::super) struct Factory;
impl Fixture for Factory {
    const NAME: &'static str = "factory-defaults";
    const TEXT: &'static str = "Could not load the list";
    const EXPRESSION: &'static str = tree::CARD;

    fn archived(&self, model: &Value) -> Result {
        let base = slot(model, "Status", "base");
        assert_eq!(base["kind"], "local", "{base}");
        assert_eq!(base["initial"]["kind"], "index", "{base}");
        Ok(())
    }
    fn native(&self, view: &Value) -> Result {
        self.shows(view, view, Self::TEXT);
        Ok(())
    }
    fn view(&self, root: &Value) -> Value {
        let nodes = tree::nodes(root, None);
        assert!(
            nodes.iter().all(|node| node["kind"] != "placeholder"),
            "{root}"
        );
        tree::card(root)
    }
    fn shows(&self, view: &Value, _native: &Value, text: &str) {
        assert_eq!(sections(view).len(), 3, "{view}");
        for (case, title, detail, buttons) in [
            (
                "fallback",
                text,
                "The request did not finish.",
                json!([{"type":"button","text":"Retry"}]),
            ),
            (
                "explicit",
                "Custom title",
                "Custom detail",
                json!([{"type":"button","text":"Open"}]),
            ),
            // No action, so neither a button nor a placeholder.
            (
                "empty",
                "Nothing is waiting",
                "There are no rows in this view.",
                json!([]),
            ),
        ] {
            assert_eq!(
                *section(view, case),
                json!({"caseId":case,"title":title,"detail":detail,"buttons":buttons,"unresolved":[]})
            );
        }
    }
    fn edit(&self, source: &str, text: &str, _index: u32) -> String {
        source.replacen(
            &format!(r#"title: "{}""#, Self::TEXT),
            &format!(r#"title: "{text}""#),
            1,
        )
    }
}
