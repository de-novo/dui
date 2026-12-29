//! The declarations that apply to an element, and the font sizes they lead to.

use crate::{
    alignment::Node,
    js::{self, items, number_or, truthy},
};
use serde_json::Value;
use std::{cell::RefCell, collections::BTreeMap};

pub type Declarations<'a> = BTreeMap<&'a str, &'a Value>;

/// Elements whose font size the browser's own stylesheet sets, directly or through the
/// smaller default of the generic monospace family. The model leaves these to the browser,
/// so without a declaration of their own the audit cannot derive their font size.
const BROWSER_SIZED: [&str; 19] = [
    "big", "button", "code", "h1", "h2", "h3", "h4", "h5", "h6", "input", "kbd", "pre", "samp",
    "select", "small", "sub", "sup", "textarea", "tt",
];

#[derive(Clone, Copy)]
pub struct FontSize {
    pub specified: f64,
    pub computed: f64,
}

impl FontSize {
    fn both(px: f64) -> Self {
        Self {
            specified: px,
            computed: px,
        }
    }

    pub fn recorded(declaration: &Value) -> Option<Self> {
        let evidence = &declaration["fontSizeEvidence"];
        Some(Self {
            specified: evidence["specifiedPx"].as_f64()?,
            computed: evidence["computedPx"].as_f64()?,
        })
    }
}

/// The conditions of the screen that both sides show.
pub struct Screen<'a> {
    pub nodes: &'a [Node<'a>],
    scheme: Option<&'a str>,
    width: Option<f64>,
    pub root_font: f64,
    sizes: RefCell<Vec<Option<Option<FontSize>>>>,
}

fn length_px(value: &Value, root: f64, font: Option<f64>, percent_of_font: bool) -> Option<f64> {
    let size = number_or(&value["value"], f64::NAN);
    match value["unit"].as_str()? {
        "px" | "pt" | "dp" => Some(size),
        "rem" => Some(size * root),
        "em" => font.map(|font| size * font),
        "percent" if percent_of_font => font.map(|font| size * font / 100.),
        _ => None,
    }
}

impl<'a> Screen<'a> {
    pub fn new(model: &'a Value, chrome: &Value, nodes: &'a [Node<'a>]) -> Self {
        let document = &model["documentStyle"];
        let mut screen = Self {
            nodes,
            scheme: document["colorScheme"].as_str(),
            width: chrome["viewport"]["width"].as_f64(),
            root_font: 16.,
            sizes: RefCell::new(vec![None; nodes.len()]),
        };
        let recorded = &document["rootFontSize"];
        if recorded["unit"] == "px" {
            screen.root_font = number_or(&recorded["value"], f64::NAN);
        } else if let Some(root) = nodes.first()
            && js::lower(&root.value["tag"]) == "html"
            && let Some(declaration) = screen.styles(0).get("fontSize")
        {
            screen.root_font = length(&declaration["value"], 16., Some(16.), true).unwrap_or(16.);
        }
        screen
    }

    /// Whether the width limits and color scheme of a condition hold.
    fn holds(&self, when: &Value) -> bool {
        if truthy(&when["colorScheme"]) && when["colorScheme"].as_str() != self.scheme {
            return false;
        }
        [("minWidth", 1.), ("maxWidth", -1.)]
            .into_iter()
            .all(|(name, direction)| {
                let limit = &when[name];
                if !truthy(limit) {
                    return true;
                }
                let size = number_or(&limit["value"], f64::NAN);
                let limit = match limit["unit"].as_str() {
                    Some("px") => size,
                    Some("rem" | "em") => size * self.root_font,
                    Some(_) | None => return false,
                };
                self.width
                    .is_none_or(|width| width * direction >= limit * direction)
            })
    }

    pub fn styles(&self, node: usize) -> Declarations<'a> {
        items(&self.nodes[node].value["style"])
            .iter()
            .filter(|declaration| {
                let when = &declaration["when"];
                let dynamic = ["interaction", "expr", "equals"];
                !truthy(when)
                    || (!dynamic.iter().any(|name| truthy(&when[name])) && self.holds(when))
            })
            .filter_map(|declaration| Some((declaration["property"].as_str()?, declaration)))
            .collect()
    }

    /// Whether a rule of the built CSS applies to the screen.
    pub fn rule_holds(&self, rule: &Value) -> bool {
        items(&rule["when"])
            .iter()
            .all(|when| items(&when["unsupported"]).is_empty() && self.holds(when))
    }

    /// The element and the elements around it, from the inside out.
    pub fn chain(&self, node: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(node), |node| self.nodes[*node].parent)
    }

    pub fn font_size(&self, node: Option<usize>) -> Option<FontSize> {
        let Some(node) = node else {
            return Some(FontSize::both(self.root_font));
        };
        if let Some(known) = self.sizes.borrow()[node] {
            return known;
        }
        let size = self.resolve_font_size(node);
        self.sizes.borrow_mut()[node] = Some(size);
        size
    }

    fn resolve_font_size(&self, node: usize) -> Option<FontSize> {
        let Node { value, parent, .. } = &self.nodes[node];
        let tag = js::lower(&value["tag"]);
        // The relative font size of the root element resolves against the initial `medium` size.
        let outer = if parent.is_none() && tag == "html" {
            Some(FontSize::both(16.))
        } else {
            self.font_size(*parent)
        };
        let styles = self.styles(node);
        let Some(declaration) = styles.get("fontSize") else {
            return outer.filter(|_| !BROWSER_SIZED.contains(&tag.as_str()));
        };
        if let Some(recorded) = FontSize::recorded(declaration) {
            return Some(recorded);
        }
        let value = &declaration["value"];
        match (value["kind"].as_str(), value["value"].as_str()) {
            (Some("unresolved"), _) => None,
            (Some("keyword"), Some("inherit" | "unset")) => outer,
            (Some("keyword"), Some("initial")) => Some(FontSize::both(16.)),
            _ => length(value, self.root_font, Some(outer?.specified), true).map(FontSize::both),
        }
    }
}

/// The pixels of a length value, when nothing else has to be known.
pub fn length(value: &Value, root: f64, font: Option<f64>, percent_of_font: bool) -> Option<f64> {
    if value["kind"] == "length" {
        length_px(value, root, font, percent_of_font)
    } else {
        None
    }
}

/// The pixels of a bare `{value, unit}` pair.
pub fn bare_length(value: &Value, root: f64) -> Option<f64> {
    length_px(value, root, None, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alignment::collect_model;
    use serde_json::json;

    #[test]
    fn conditions_select_the_last_declaration_that_holds() {
        let px = |value: i64| json!({"kind":"length", "value":value, "unit":"px"});
        let style = |when: Value, value: i64| json!({"property":"fontSize", "value":px(value), "when":when});
        let root = json!({"kind":"element", "tag":"h1", "style":[
            style(Value::Null, 1),
            style(json!({"minWidth":{"value":20, "unit":"rem"}, "colorScheme":"dark"}), 2),
            style(json!({"maxWidth":{"value":319, "unit":"px"}}), 3),
            style(json!({"minWidth":{"value":1, "unit":"vw"}}), 4),
            style(json!({"interaction":"hover"}), 5),
        ]});
        let nodes = collect_model(&root);
        for (scheme, width, expected) in [("dark", 320, 2.), ("light", 320, 1.), ("dark", 319, 3.)]
        {
            let model = json!({"documentStyle":{"colorScheme":scheme}});
            let chrome = json!({"viewport":{"width":width}});
            let screen = Screen::new(&model, &chrome, &nodes);
            let size = screen.font_size(Some(0)).expect("a declared size");
            assert_eq!(size.computed, expected, "{scheme} {width}");
        }
    }

    #[test]
    fn the_root_element_sets_the_root_font_size() {
        let root = json!({"kind":"element", "tag":"html", "style":[
            {"property":"fontSize", "value":{"kind":"length", "value":62.5, "unit":"percent"}},
        ], "children":[{"kind":"element", "tag":"code"}, {"kind":"element", "tag":"p"}]});
        let nodes = collect_model(&root);
        let screen = Screen::new(&Value::Null, &Value::Null, &nodes);
        assert_eq!(screen.root_font, 10.);
        assert!(screen.font_size(Some(1)).is_none());
        assert_eq!(
            screen.font_size(Some(2)).map(|size| size.computed),
            Some(10.)
        );
    }
}
