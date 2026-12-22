//! Selectors of built rules.

use serde::{Deserialize, Serialize};

/// A small data representation of one complex selector. Compounds are in source order;
/// `combinators[i]` connects `compounds[i]` to `compounds[i + 1]`. When the selector
/// was parsed as a relative selector, `relative_combinator` is the optional leading
/// combinator; its absence carries the descendant default in that context.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CssSelectorAst {
    pub compounds: Vec<CssSelectorCompound>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub combinators: Vec<CssCombinator>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative_combinator: Option<CssCombinator>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub parse_error: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CssCombinator {
    Descendant,
    Child,
    AdjacentSibling,
    GeneralSibling,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CssSelectorCompound {
    /// Element namespace URI this compound requires. Set when the stylesheet declares a
    /// default namespace (CSS Namespaces 3 §2): type selectors, universal selectors and
    /// compounds without a type selector then match only elements in that namespace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub universal: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<CssAttributeSelector>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pseudo_classes: Vec<CssPseudoClass>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CssAttributeSelector {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operator: Option<CssAttributeOperator>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub case_insensitive: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CssAttributeOperator {
    Equals,
    Includes,
    DashMatch,
    Prefix,
    Suffix,
    Substring,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CssPseudoClass {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub argument: Option<String>,
    /// Pseudo-elements do not style their originating element, but remain explicit data.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub element: bool,
    /// Selector arguments for `is`, `where`, `not`, `has` and similar functional forms.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub selectors: Vec<CssSelectorAst>,
}
