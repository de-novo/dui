//! Ask about the painted picture by its own number, even if a later one has arrived.
//! Classes, source locations, unused rules and other metadata can all contain the saved value.

use crate::{live::Live, window::Result};
use dui_core::source_model::unshare_styles;
use serde_json::Value;

#[derive(Debug)]
pub enum Expected<'a> {
    Text(&'a str),
    Color(&'a str, &'a str),
    Size(&'a str, &'a str),
}

impl Expected<'_> {
    pub fn in_picture(&self, live: &Live, number: u64) -> Result<bool> {
        let text = live
            .sent(number)?
            .ok_or_else(|| format!("picture {number} was replaced before comparison"))?;
        let model = unshare_styles(serde_json::from_str(&text)?)?;
        Ok(self.matches(&model))
    }

    pub fn matches(&self, model: &Value) -> bool {
        model["components"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|component| self.node(&component["root"]))
    }

    fn node(&self, node: &Value) -> bool {
        let found = match *self {
            Self::Text(text) => {
                node["kind"] == "text"
                    && node["parts"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|part| part["kind"] == "literal" && part["value"] == text)
            }
            Self::Color(tag, color) => style(node, tag, "color").is_some_and(|value| {
                value["kind"] == "color"
                    && value["value"]
                        .as_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case(color))
            }),
            Self::Size(tag, size) => style(node, tag, "fontSize").is_some_and(|value| {
                value["kind"] == "length"
                    && value["unit"] == "px"
                    && value["value"]
                        .as_f64()
                        .is_some_and(|v| size.parse::<f64>() == Ok(v))
            }),
        };
        found
            || node["children"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|child| self.node(child))
    }
}

fn style<'a>(node: &'a Value, tag: &str, property: &str) -> Option<&'a Value> {
    if node["kind"] != "element" || node["tag"] != tag {
        return None;
    }
    node["style"]
        .as_array()?
        .iter()
        .rev()
        .find(|s| s["property"] == property && s["when"].is_null())
        .map(|s| &s["value"])
}

#[cfg(test)]
mod tests {
    use super::Expected;
    use serde_json::json;

    #[test]
    fn metadata_and_an_overridden_colour_do_not_count() {
        let mut model = json!({"components":[{"root":{"kind":"element","tag":"h1","props":{"class":"text-[#aa1100]"},"source":"saved",
            "style":[{"property":"color","value":{"kind":"color","value":"#aa1100"}},
                     {"property":"color","value":{"kind":"color","value":"#abcdef"}}],
            "children":[{"kind":"text","parts":[{"kind":"literal","value":"saved earlier"}]}]}}]});
        assert!(!Expected::Text("saved").matches(&model));
        assert!(!Expected::Color("h1", "#aa1100").matches(&model));
        assert!(Expected::Color("h1", "#abcdef").matches(&model));
        assert!(!Expected::Color("h2", "#abcdef").matches(&model));
        model["components"][0]["root"]["children"][0]["parts"][0]["value"] = json!("saved");
        assert!(Expected::Text("saved").matches(&model));
    }
}
