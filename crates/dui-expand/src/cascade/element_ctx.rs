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
    pub(super) fn at(self, element: usize) -> Self {
        Self { element, ..self }
    }
}
