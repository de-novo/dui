//! Owns the path that a stored graph gives a screen.
//!
//! Until #2775 a map wrote the component's name where the path belongs when a screen had only a
//! route template. Stored runs keep that name and are never rewritten, so whoever reads one
//! looks the template up here.

use serde_json::Value;
use std::collections::BTreeMap;

/// The path of a screen in a graph: its label, or its route template where the label is only the
/// component's name.
pub fn screen_path(node: &Value) -> Option<&str> {
    let label = node["label"].as_str()?;
    Some(named_template(node).unwrap_or(label))
}

fn named_template(node: &Value) -> Option<&str> {
    let label = node["label"].as_str()?;
    let named = node["name"] == label && !label.starts_with('/');
    node["routeTemplate"].as_str().filter(|_| named)
}

/// The names that one stored run used as paths, each with the route template it stands for.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OldScreenNames(BTreeMap<String, String>);

impl OldScreenNames {
    /// Reads them from the run's graph. A name that several screens share stands for none of
    /// them.
    pub fn read(graph: &Value) -> Self {
        let mut found: BTreeMap<&str, Option<&str>> = BTreeMap::new();
        let nodes = graph["nodes"].as_array().into_iter().flatten();
        for node in nodes.filter(|node| node["kind"] == "screen") {
            if let Some(label) = node["label"].as_str() {
                let template = named_template(node);
                found
                    .entry(label)
                    .and_modify(|known| *known = None)
                    .or_insert(template);
            }
        }
        let exact =
            |(name, template): (&str, Option<&str>)| Some((name.to_owned(), template?.to_owned()));
        Self(found.into_iter().filter_map(exact).collect())
    }

    /// The route template that a stored path stands for.
    pub fn template(&self, stored: &str) -> Option<&str> {
        self.0.get(stored).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn screen(label: &str, name: &str, template: Option<&str>) -> Value {
        json!({"kind": "screen", "label": label, "name": name, "routeTemplate": template})
    }

    #[test]
    fn a_component_name_stands_for_the_template_of_its_screen() {
        let old = screen("OrderPage", "OrderPage", Some("/orders/:id"));
        assert_eq!(screen_path(&old), Some("/orders/:id"));
        let names = OldScreenNames::read(&json!({"nodes": [old, screen("/", "Home", None)]}));
        assert_eq!(names.template("OrderPage"), Some("/orders/:id"));
        assert_eq!(names.template("/"), None);
        assert_eq!(names.template("Other"), None);
    }

    #[test]
    fn a_name_of_several_screens_stands_for_none() {
        for other in [Some("/b/:id"), None] {
            let names = OldScreenNames::read(&json!({"nodes": [
                screen("Page", "Page", Some("/a/:id")),
                screen("Page", "Page", other),
            ]}));
            assert_eq!(names.template("Page"), None);
        }
    }

    #[test]
    fn a_path_and_a_screen_without_a_template_stay_as_they_are() {
        for (node, path) in [
            (
                screen("/orders/:id", "OrderPage", Some("/orders/:id")),
                "/orders/:id",
            ),
            (
                screen("/orders/42", "OrderPage", Some("/orders/:id")),
                "/orders/42",
            ),
            (screen("OrderPage", "OrderPage", None), "OrderPage"),
        ] {
            assert_eq!(screen_path(&node), Some(path));
            assert_eq!(
                OldScreenNames::read(&json!({"nodes": [node]})),
                OldScreenNames::default()
            );
        }
        assert_eq!(screen_path(&json!({})), None);
    }
}
