//! Keeps apart what a page is published with and what it is measured with, where a timer or an
//! animation frame changed elements after time had advanced.
//!
//! The marks of such changes decide no style. They only take back what was decided for the
//! marked elements, so one round of styles serves both pages.

use crate::cascade::{TIME_DEPENDENT_PROP, mark_time_dependent};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// The marks of an expanded page, by the id of the element.
pub(crate) struct LateChanges(BTreeMap<String, sm::Expr>);

impl LateChanges {
    /// Takes the marks out of the page. `None` when it has none.
    pub(crate) fn take(root: &mut sm::Node) -> Option<Self> {
        let mut marks = BTreeMap::new();
        take(root, &mut marks);
        (!marks.is_empty()).then_some(Self(marks))
    }

    /// The page with its marks, and how many styles they take back.
    pub(crate) fn marked(&self, root: &sm::Node) -> (sm::Node, u64) {
        let mut marked = root.clone();
        put(&mut marked, &self.0);
        let taken_back = mark_time_dependent(&mut marked);
        (marked, taken_back)
    }
}

fn take(node: &mut sm::Node, marks: &mut BTreeMap<String, sm::Expr>) {
    if let sm::Node::Element(element) = node
        && let Some(mark) = element.props.remove(TIME_DEPENDENT_PROP)
    {
        marks.insert(element.id.clone(), mark);
    }
    for child in node.children_mut() {
        take(child, marks);
    }
}

fn put(node: &mut sm::Node, marks: &BTreeMap<String, sm::Expr>) {
    if let sm::Node::Element(element) = node
        && let Some(mark) = marks.get(&element.id)
    {
        let props = &mut element.props;
        props.insert(TIME_DEPENDENT_PROP.to_owned(), mark.clone());
    }
    for child in node.children_mut() {
        put(child, marks);
    }
}
