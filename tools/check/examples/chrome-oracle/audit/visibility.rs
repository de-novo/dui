//! Whether each side shows an element.

use super::style::Screen;
use crate::{
    alignment::chrome_identity,
    js::{self, items, number_or},
};
use serde_json::Value;
use std::collections::HashMap;

/// The area of the border box that Chrome measured.
pub fn box_area(element: &Value) -> f64 {
    let side = |name: &str| number_or(&element["rect"][name], 0.);
    let (width, height) = (side("width"), side("height"));
    if width.is_finite() && height.is_finite() {
        width.max(0.) * height.max(0.)
    } else {
        0.
    }
}

pub fn chrome_hidden(element: &Value, parents: &HashMap<usize, &Value>) -> Option<String> {
    let computed = |element: &Value, name: &str| {
        let value = element["computed"][name].as_str().unwrap_or_default();
        js::trim(value).to_lowercase()
    };
    let visibility = computed(element, "visibility");
    if matches!(visibility.as_str(), "hidden" | "collapse") {
        return Some(format!("visibility: {visibility}"));
    }
    if computed(element, "display") == "none" {
        return Some("display: none".to_owned());
    }
    let parent = |element: &&Value| parents.get(&chrome_identity(element)).copied();
    std::iter::successors(parent(&element), parent)
        .any(|ancestor| computed(ancestor, "display") == "none")
        .then(|| "ancestor display: none".to_owned())
}

#[derive(Debug, PartialEq)]
pub enum Visibility {
    Visible,
    Hidden(String),
    Unresolved(String),
}

fn reason(value: &Value, fallback: &str) -> String {
    value["reason"].as_str().unwrap_or(fallback).to_owned()
}

pub fn of_model(screen: &Screen<'_>, node: usize) -> Visibility {
    // The nearest declarations first. An own value and an ancestor's are told apart.
    let declared = |property: &'static str| {
        screen.chain(node).filter_map(move |ancestor| {
            let value = &screen.styles(ancestor).get(property)?["value"];
            Some((ancestor == node, value))
        })
    };
    let mut unresolved_display = None;
    for (own, value) in declared("display") {
        if value["kind"] == "keyword" && value["value"] == "none" {
            let reason = if own {
                "display: none"
            } else {
                "ancestor display: none"
            };
            return Visibility::Hidden(reason.to_owned());
        }
        if value["kind"] == "unresolved" && unresolved_display.is_none() {
            unresolved_display = Some(reason(value, "unresolved display"));
        }
    }
    let mut proven = false;
    let mut unresolved = None;
    for (own, value) in declared("visibility") {
        match (value["kind"].as_str(), value["value"].as_str()) {
            (Some("keyword"), Some(value @ ("hidden" | "collapse"))) => {
                let inherited = if own { "" } else { "inherited " };
                return Visibility::Hidden(format!("{inherited}visibility: {value}"));
            }
            (Some("keyword"), Some("visible")) => {
                proven = true;
                break;
            }
            (Some("unresolved"), _) => {
                unresolved = Some(reason(value, "unresolved visibility"));
                break;
            }
            _ => {}
        }
    }
    let unmodeled = || {
        items(&screen.nodes[node].value["unresolvedStyle"])
            .iter()
            .filter_map(|entry| entry["reason"].as_str())
            .find(|reason| {
                matches!(
                    *reason,
                    "unmodeled property visibility" | "style evidence missing"
                )
            })
            .map(str::to_owned)
    };
    unresolved_display
        .or(unresolved)
        .or_else(|| if proven { None } else { unmodeled() })
        .map_or(Visibility::Visible, Visibility::Unresolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alignment::{chrome_parents, collect_model};
    use serde_json::json;

    fn keyword(property: &str, value: &str) -> Value {
        json!({"property":property, "value":{"kind":"keyword", "value":value}})
    }

    #[test]
    fn the_nearest_evidence_decides_the_model_side() {
        let unknown = json!({"property":"display", "value":{"kind":"unresolved", "reason":"why"}});
        let missing = json!([{"reason":"style evidence missing"}]);
        let hidden = |reason: &str| Visibility::Hidden(reason.to_owned());
        let unresolved = |reason: &str| Visibility::Unresolved(reason.to_owned());
        for (outer, inner, expected) in [
            (
                keyword("display", "none"),
                keyword("visibility", "visible"),
                hidden("ancestor display: none"),
            ),
            (
                keyword("visibility", "hidden"),
                keyword("visibility", "inherit"),
                hidden("inherited visibility: hidden"),
            ),
            (
                keyword("visibility", "hidden"),
                keyword("visibility", "visible"),
                Visibility::Visible,
            ),
            (
                keyword("visibility", "visible"),
                keyword("visibility", "collapse"),
                hidden("visibility: collapse"),
            ),
            (
                unknown.clone(),
                keyword("visibility", "visible"),
                unresolved("why"),
            ),
            (
                unknown,
                keyword("visibility", "hidden"),
                hidden("visibility: hidden"),
            ),
            (
                keyword("color", "red"),
                keyword("display", "block"),
                unresolved("style evidence missing"),
            ),
        ] {
            let root = json!({"kind":"element", "tag":"div", "style":[outer], "children":[
                {"kind":"element", "tag":"p", "style":[inner], "unresolvedStyle":missing},
            ]});
            let nodes = collect_model(&root);
            let screen = Screen::new(&Value::Null, &Value::Null, &nodes);
            assert_eq!(of_model(&screen, 1), expected);
        }
    }

    #[test]
    fn chrome_hides_through_an_ancestor() {
        let chrome = json!({"elements":[
            {"index":0, "xpath":"/html[1]", "computed":{"display":"None "}},
            {"index":1, "xpath":"/html[1]/body[1]", "computed":{"display":"block"},
             "rect":{"width":2, "height":3}},
        ]});
        let parents = chrome_parents(&chrome);
        let hidden = |at: usize| chrome_hidden(&chrome["elements"][at], &parents);
        assert_eq!(hidden(0).as_deref(), Some("display: none"));
        assert_eq!(hidden(1).as_deref(), Some("ancestor display: none"));
        assert_eq!(box_area(&chrome["elements"][1]), 6.);
        assert_eq!(box_area(&chrome["elements"][0]), 0.);
    }
}
