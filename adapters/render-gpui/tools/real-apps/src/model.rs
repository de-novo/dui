//! What dui says of a screen: its elements under the path they have in the page.

use serde_json::Value;
use std::collections::BTreeMap;

/// The colours of an element by what they colour; `None` for one the model does not know.
pub type Colors = BTreeMap<&'static str, Option<[u8; 4]>>;

/// What each colour of the model shows on.
const PARTS: [(&str, &str); 6] = [
    ("color", "text"),
    ("background", "background"),
    ("borderTopColor", "top"),
    ("borderRightColor", "right"),
    ("borderBottomColor", "bottom"),
    ("borderLeftColor", "left"),
];

fn hex(text: &str) -> Option<[u8; 4]> {
    let digits = text.strip_prefix('#').filter(|text| text.is_ascii())?;
    let part = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    let alpha = if digits.len() == 6 { 255 } else { part(6)? };
    Some([part(0)?, part(2)?, part(4)?, alpha])
}

fn colors(node: &Value) -> Colors {
    let mut found = Colors::new();
    // A declaration with a condition shows on a selection or in another state only.
    let declared = node["style"].as_array().into_iter().flatten();
    for one in declared.filter(|one| one.get("when").is_none()) {
        let Some((_, part)) = PARTS.iter().find(|(name, _)| one["property"] == *name) else {
            continue;
        };
        let value = match one["value"].get("resolved") {
            Some(resolved) => resolved,
            None => &one["value"],
        };
        let color = (value["kind"] == "color").then(|| value["value"].as_str());
        found.insert(part, color.flatten().and_then(hex));
    }
    found
}

#[derive(Default)]
pub struct Paths {
    /// The path of the page for each node of the model; a text has that of its parent.
    pub of: BTreeMap<String, String>,
    /// What the model could not say about an element, by its path.
    pub open: BTreeMap<String, Vec<String>>,
    /// The colours of each element, by its path.
    pub colors: BTreeMap<String, Colors>,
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
        if let Some(path) = node["props"]["data-dui-execution-xpath"]["value"].as_str() {
            self.colors.insert(path.to_owned(), colors(node));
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
