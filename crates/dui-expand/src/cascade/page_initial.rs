//! Properties nothing on the page gives a value of its own.
//!
//! `inherit` and `unset` name the value of another element. Where no rule, style attribute or
//! ancestor of the page sets a property, every element has its initial value, so both keywords
//! say that value too (CSS Cascade 5 §7.1). A property that inherits by itself needs no value
//! for them: see `dui_css::simple::keeps_the_parents_value`.

use super::composed::longhand_value;
use dui_core::source_model as sm;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct PageInitials(BTreeSet<&'static str>);

impl PageInitials {
    /// Needs the whole input of the page: an unread style sheet could set anything.
    pub(super) fn of(
        root: &sm::Node,
        table: &sm::BuiltCssCascade,
        document: Option<&sm::DocumentStyle>,
    ) -> Self {
        let mut names: BTreeSet<&'static str> = dui_css::simple::SPLIT_CSS
            .iter()
            .map(|(name, _)| *name)
            .collect();
        let frames = table.keyframes.iter().flat_map(|rule| &rule.properties);
        let ruled = table.rules.iter().flat_map(|rule| &rule.declarations);
        for one in ruled {
            let name = one.css_property.as_str();
            if names.contains(name) && sets(name, &one.from.text) {
                names.remove(name);
            }
        }
        for name in frames {
            names.remove(name.as_str());
        }
        if table.keyframes.iter().any(|rule| rule.properties_unknown) {
            names.clear();
        }
        for facts in document.iter().flat_map(|one| &one.mount_ancestors) {
            let style = facts
                .attributes
                .get("style")
                .map(|v| v.to_ascii_lowercase());
            names.retain(|name| {
                !facts.attributes.contains_key(*name)
                    && !style.as_ref().is_some_and(|style| style.contains(name))
            });
        }
        drop_set_by_elements(root, &mut names);
        Self(names)
    }

    /// The value a CSS-wide keyword gives the property here.
    pub(super) fn value<'v>(&self, css_property: &str, value: &'v str) -> &'v str {
        let other = ["inherit", "unset"]
            .iter()
            .any(|keyword| value.eq_ignore_ascii_case(keyword));
        if other && self.0.contains(css_property) {
            "initial"
        } else {
            value
        }
    }
}

/// Whether a declaration can give the property another value than its initial one.
fn sets(css_property: &str, text: &str) -> bool {
    longhand_value(css_property, text).is_none_or(|value| {
        !["none", "initial", "inherit", "unset"]
            .iter()
            .any(|none| value.eq_ignore_ascii_case(none))
    })
}

fn drop_set_by_elements(node: &sm::Node, names: &mut BTreeSet<&'static str>) {
    if let sm::Node::Element(element) = node {
        for entry in &element.unmodeled_style {
            if names.contains(entry.css_property.as_str()) && sets(&entry.css_property, &entry.text)
            {
                names.remove(entry.css_property.as_str());
            }
        }
    }
    for child in node.children() {
        drop_set_by_elements(child, names);
    }
}
