//! What a page shows and a picture of its model does not.

use super::model::SourceModel;
use super::property::StyleProperty;
use super::tree::{Element, Node};
use super::value::StyleValue;
use std::collections::BTreeMap;

/// The diagnostic of a font that the shown text needs and that could not be read.
pub const FONT_MISSING: &str = "page-font-missing";

impl SourceModel {
    /// One line for each kind of element whose shadow tree is not drawn. Nothing stands where its
    /// content belongs, neither what is in the tree nor the children of the element. And one line for
    /// each font of the page that its text is drawn without.
    pub fn undrawn_content(&self) -> Vec<String> {
        let mut hosts = BTreeMap::new();
        self.count_undrawn(&mut hosts);
        let line = |(tag, count): (&str, usize)| match count {
            1 => format!("<{tag}>: its content is missing"),
            count => format!("{count} <{tag}>: their content is missing"),
        };
        let fonts = self.diagnostics.iter();
        let fonts = fonts.filter(|said| said.code == FONT_MISSING);
        let fonts = fonts.map(|said| said.message.clone());
        hosts.into_iter().map(line).chain(fonts).collect()
    }

    fn count_undrawn<'a>(&'a self, hosts: &mut BTreeMap<&'a str, usize>) {
        for component in &self.components {
            count_undrawn(&component.root, hosts);
        }
    }
}

fn count_undrawn<'a>(node: &'a Node, hosts: &mut BTreeMap<&'a str, usize>) {
    if let Node::Element(element) = node {
        // The page does not show it either.
        if is_not_displayed(element) {
            return;
        }
        if element.shadow_tree_is_unresolved() {
            *hosts.entry(&element.tag).or_default() += 1;
        }
        if !element.light_children_are_rendered() {
            return;
        }
        if let Some(page) = &element.embedded_document {
            page.count_undrawn(hosts);
        }
    }
    for child in node.children() {
        count_undrawn(child, hosts);
    }
}

fn is_not_displayed(element: &Element) -> bool {
    let mut styles = element.style.iter().rev();
    let display =
        styles.find(|style| style.property == StyleProperty::Display && style.when.is_none());
    display.is_some_and(
        |style| matches!(&style.value, StyleValue::Keyword { value } if value == "none"),
    )
}
