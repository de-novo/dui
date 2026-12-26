//! The theme a control puts around an icon slot. Its size belongs to the
//! descendants that read IconTheme, independently of the slot constraints.
use super::{V, bare, fields, json};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct SlotTheme {
    defaults: BTreeMap<String, V>,
    widget: Vec<String>,
    theme: String,
}

#[derive(Deserialize)]
pub struct IconScope {
    rule: SlotTheme,
    data: String,
    location: V,
    #[serde(default)]
    facts: Vec<V>,
}

impl IconScope {
    // A widget chooses a whole theme before it merges with the defaults.
    // A color-only widget theme thus does not keep the app theme's size.
    fn chosen(&self) -> Option<&V> {
        let find = |names: &[String]| {
            self.facts.iter().rev().find(|fact| {
                fact["path"]
                    .as_str()
                    .is_some_and(|s| names.iter().any(|name| name == s))
                    && !fact["value"].is_null()
                    && fact["state"].is_null()
            })
        };
        find(&self.rule.widget).or_else(|| find(std::slice::from_ref(&self.rule.theme)))
    }

    pub fn inherited(&self) -> Vec<V> {
        let mut values = self.rule.defaults.clone();
        let chosen = self.chosen();
        let supplied = chosen
            .map(|fact| fields(&fact["value"]))
            .unwrap_or_default();
        if let Some(entries) = supplied.as_object() {
            for (name, value) in entries {
                if !value.is_null() {
                    values.insert(name.clone(), value.clone());
                }
            }
        }
        values
            .into_iter()
            .map(|(name, item)| {
                let source = chosen.filter(|_| !supplied[&name].is_null());
                let from = source
                    .and_then(|fact| fact.get("from"))
                    .cloned()
                    .unwrap_or_else(
                        || json!({"syntax":"theme", "text":self.data, "location":self.location}),
                    );
                let mut fact = json!({
                    "platform":"Flutter", "path":format!("{}.{name}", self.data),
                    "value":bare(&item), "from":from,
                });
                if let Some(unit) = item.get("unit") {
                    fact["unit"] = unit.clone();
                    fact["value"] = item["value"].clone();
                }
                fact
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_theme_merges_with_defaults_before_the_icon_reads_it() {
        let scope: IconScope = serde_json::from_value(json!({
            "rule": {
                "defaults":{"size":{"value":18,"unit":"dp"}},
                "widget":["Example.icons"], "theme":"Theme.icons"
            },
            "data":"widgets.IconThemeData",
            "location":{"file":"main.dart"},
            "facts":[
                {"path":"Example.icons","value":{"size":null,"color":{"value":[1,2,3,255]}},
                 "from":{"syntax":"inline","text":"Example.icons"}},
                {"path":"Theme.icons","value":{"size":{"value":12,"unit":"dp"}}}
            ]
        }))
        .expect("slot theme");
        let facts = scope.inherited();
        assert_eq!(facts.len(), 2);
        assert_eq!(facts[0]["value"], json!([1, 2, 3, 255]));
        assert_eq!(facts[0]["from"]["text"], "Example.icons");
        assert_eq!(facts[1]["path"], "widgets.IconThemeData.size");
        assert_eq!(facts[1]["value"], 18);
        assert_eq!(facts[1]["unit"], "dp");
        assert_eq!(facts[1]["from"]["syntax"], "theme");
    }
}
