//! What dui says of a screen: its elements under the path they have in the page.

use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Paths {
    /// The path of the page for each node of the model; a text has that of its parent.
    pub of: BTreeMap<String, String>,
    /// What the model could not say about an element, by its path.
    pub open: BTreeMap<String, Vec<String>>,
}

impl Paths {
    pub fn read(model: &Value) -> Self {
        let mut paths = Self::default();
        for component in model["components"].as_array().into_iter().flatten() {
            paths.walk(&component["root"], "");
        }
        paths
    }

    fn walk(&mut self, node: &Value, parent: &str) {
        let own = node["props"]["data-dui-execution-xpath"]["value"]
            .as_str()
            .unwrap_or(parent);
        if let Some(id) = node["id"].as_str() {
            self.of.insert(id.to_owned(), own.to_owned());
        }
        for (list, kind) in [
            ("unresolvedStyle", "unresolved"),
            ("unmodeledStyle", "unmodeled"),
        ] {
            for one in node[list].as_array().into_iter().flatten() {
                let shows = kind == "unresolved"
                    || one["affectsLayout"] == true
                    || one["affectsPaint"] == true;
                if let (true, Some(name)) = (shows, one["cssProperty"].as_str()) {
                    self.open
                        .entry(own.to_owned())
                        .or_default()
                        .push(format!("{kind} {name}"));
                }
            }
        }
        for child in node["children"].as_array().into_iter().flatten() {
            self.walk(child, own);
        }
    }
}
