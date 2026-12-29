//! The table, tree, element and environment one cascade question is about.

use super::element_tree::ElementTree;
use crate::options::Viewport;
use dui_core::source_model as sm;

#[derive(Clone, Copy)]
pub(super) struct ElementCascadeCtx<'a> {
    pub(super) table: &'a sm::BuiltCssCascade,
    pub(super) tree: &'a ElementTree,
    pub(super) element: usize,
    pub(super) viewport: Option<Viewport>,
    pub(super) color_scheme: Option<sm::ColorScheme>,
}

impl ElementCascadeCtx<'_> {
    pub(super) fn lengths(self, property: sm::StyleProperty) -> super::calc::LengthContext {
        let element = self.tree.element(self.element);
        let root_px = if property == sm::StyleProperty::FontSize
            && element.parent.is_none()
            && element.tag == "html"
        {
            Some(self.viewport.map_or(16.0, |v| v.initial_font_size))
        } else {
            self.tree.root_font_size
        };
        super::calc::LengthContext {
            viewport: self.tree.length_viewport(self.viewport),
            root_px,
        }
    }

    pub(super) fn at(self, element: usize) -> Self {
        Self { element, ..self }
    }
}

/// One pass over a screen: every element is decided against the same table, tree and
/// environment.
#[derive(Clone, Copy)]
pub(super) struct CascadePass<'a> {
    pub(super) table: &'a sm::BuiltCssCascade,
    pub(super) tree: &'a ElementTree,
    pub(super) viewport: Option<Viewport>,
    pub(super) color_scheme: Option<sm::ColorScheme>,
    /// The tree was captured after its animations had settled.
    pub(super) settled_execution: bool,
}

impl<'a> CascadePass<'a> {
    pub(super) fn at(self, element: usize) -> ElementCascadeCtx<'a> {
        ElementCascadeCtx {
            table: self.table,
            tree: self.tree,
            element,
            viewport: self.viewport,
            color_scheme: self.color_scheme,
        }
    }

    /// The cascade context of a node the tree holds.
    pub(super) fn of(self, element: &sm::Element) -> Option<ElementCascadeCtx<'a>> {
        self.tree
            .by_id
            .get(&element.id)
            .map(|index| self.at(*index))
    }
}
