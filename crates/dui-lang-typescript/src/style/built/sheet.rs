//! Owns the parsed rules of a set of stylesheets and their lookup by class.

use super::{
    super::P,
    rules::{RegisteredVar, Rule},
    selector_subject::Selector,
};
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
    pub(super) cascade: super::super::cascade::CascadeTable,
    pub(super) complete_bundle: bool,
    pub(super) diagnostics: Vec<m::Diagnostic>,
    pub(super) unparseable_stylesheets: Vec<UnparseableStylesheet>,
    pub(super) display_classes: Vec<m::ClassDisplay>,
    pub(super) evaluate_width: bool,
    pub(super) viewport_width: Option<u32>,
    pub(super) document_vars: BTreeMap<&'a str, Option<&'a str>>,
    pub(super) root_key: Option<String>,
    pub(super) root_value: Option<String>,
    pub(super) horizontal_block: bool,
    pub(super) rules: BTreeMap<P, Vec<Rule<'a>>>,
    pub(super) class_rules: BTreeMap<P, BTreeMap<String, Vec<usize>>>,
    pub(super) context_class_rules: BTreeMap<P, BTreeMap<String, Vec<usize>>>,
    pub(super) context_rules: BTreeMap<P, Vec<usize>>,
    pub(super) general_rules: BTreeMap<P, Vec<usize>>,
    pub(super) custom_rules: BTreeMap<&'a str, Vec<Rule<'a>>>,
    pub(super) custom_class_rules: BTreeMap<&'a str, BTreeMap<String, Vec<usize>>>,
    pub(super) custom_general_rules: BTreeMap<&'a str, Vec<usize>>,
    pub(super) registered_vars: BTreeMap<&'a str, RegisteredVar<'a>>,
    pub(super) selectors: BTreeMap<&'a str, Vec<Selector<'a>>>,
    // Only a unique, unconditional document-root definition can be inherited here.
    pub(super) vars: BTreeMap<&'a str, Option<&'a str>>,
    pub(super) theme_classes: ThemeClasses,
    pub(super) dark_vars: BTreeMap<&'a str, Option<&'a str>>,
    pub(super) light_vars: BTreeMap<&'a str, Option<&'a str>>,
    pub(super) dark_document_vars: BTreeMap<&'a str, Option<&'a str>>,
    pub(super) light_document_vars: BTreeMap<&'a str, Option<&'a str>>,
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

    pub(crate) fn diagnostics(&self) -> &[m::Diagnostic] {
        &self.diagnostics
    }

    pub(crate) fn unparseable_stylesheets(&self) -> &[UnparseableStylesheet] {
        &self.unparseable_stylesheets
    }
}
