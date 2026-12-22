//! Owns the parsed rules of a set of stylesheets and their lookup by class.

use super::{
    super::P,
    custom_properties::CustomVars,
    rule_index::RuleIndex,
    rules::{RegisteredVar, Rule},
    selector_subject::Selector,
};
use crate::style::cascade::CascadeTable;
use crate::syntax::File;
use dui_core::source_model as m;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default)]
pub(crate) struct ThemeClasses {
    pub dark: bool,
    pub light: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct UnparseableStylesheet {
    pub path: String,
    pub reason: String,
    pub location: m::Location,
}

pub(crate) struct Sheet<'a> {
    pub(super) cascade_rules: BTreeMap<String, Option<usize>>,
    pub(super) cascade: CascadeTable,
    pub(super) complete_bundle: bool,
    pub(super) diagnostics: Vec<m::Diagnostic>,
    pub(super) unparseable_stylesheets: Vec<UnparseableStylesheet>,
    pub(super) display_classes: Vec<m::ClassDisplay>,
    pub(super) viewport_width: Option<u32>,
    pub(super) root_attribute: Option<(String, String)>,
    pub(super) horizontal_block: bool,
    pub(super) rules: BTreeMap<P, Vec<Rule<'a>>>,
    pub(super) rule_index: BTreeMap<P, RuleIndex>,
    pub(super) custom_rules: BTreeMap<&'a str, Vec<Rule<'a>>>,
    pub(super) registered_vars: BTreeMap<&'a str, RegisteredVar<'a>>,
    pub(super) selectors: BTreeMap<&'a str, Vec<Selector<'a>>>,
    pub(super) theme_classes: ThemeClasses,
    pub(super) document_vars: CustomVars<'a>,
    pub(super) dark_document_vars: CustomVars<'a>,
    pub(super) light_document_vars: CustomVars<'a>,
}

impl<'a> Sheet<'a> {
    #[cfg(test)]
    pub(crate) fn new(
        f: &'a File,
        width: Option<u32>,
        root_attribute: Option<(&str, &str)>,
        theme_classes: ThemeClasses,
    ) -> Result<Self, String> {
        Self::independent(&[f], &[(false, 0)], width, root_attribute, theme_classes)
    }

    /// Parse independently loaded built stylesheets in document order. Each file has its own
    /// parse tree, so malformed input cannot consume a rule from the next file.
    pub(crate) fn independent(
        files: &[&'a File],
        order: &[(bool, u32)],
        width: Option<u32>,
        root_attribute: Option<(&str, &str)>,
        theme_classes: ThemeClasses,
    ) -> Result<Self, String> {
        Self::parse(files, order, width, root_attribute, true, theme_classes)
    }

    /// Parse a source-owned stylesheet. Unlike a built bundle, its `@import` statements are
    /// already represented in the module graph, so the import node itself is not an error.
    pub(crate) fn source(f: &'a File) -> Result<Self, String> {
        Self::parse(
            &[f],
            &[(false, 0)],
            None,
            None,
            false,
            ThemeClasses::default(),
        )
    }

    /// The name and value of the attribute the document root is known to carry.
    pub(super) fn root_attribute(&self) -> Option<(&str, &str)> {
        self.root_attribute
            .as_ref()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }

    pub(crate) fn diagnostics(&self) -> &[m::Diagnostic] {
        &self.diagnostics
    }

    pub(crate) fn unparseable_stylesheets(&self) -> &[UnparseableStylesheet] {
        &self.unparseable_stylesheets
    }
}
