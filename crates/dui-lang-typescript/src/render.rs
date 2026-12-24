//! Lowers syntax into the model's node tree without running expressions or handlers.
//!
//! `Context` is what one component sees while it renders. `nodes` dispatches on syntax and recurses
//! through `elements`, `component_elements`, `create_elements`, `lists`, `render_prop` and
//! `component_state`. Values come from `expressions`, which asks `scope` what a name means and hands
//! project code to `pure_values`; `class_values` and `spreads` do the same for classes and spread
//! attributes. `syntax_values`, `static_eval`, `project_functions`, `class_helpers`, `reads` and
//! `reidentify` depend on none of them.

mod attributes;
mod callbacks;
mod class_helpers;
mod class_values;
mod component_elements;
mod component_state;
mod contexts;
mod create_elements;
mod elements;
mod expressions;
mod external_exports;
mod external_tags;
mod lists;
mod literals;
mod navigation;
mod nodes;
mod project_functions;
mod pure_values;
mod reads;
mod reidentify;
mod render_prop;
mod scope;
mod spread_types;
mod spreads;
mod static_eval;
mod stylesheets;
mod substitution;
mod syntax_values;
mod table_templates;

use crate::{registry_package::RegistryPackages, style, symbols::Files, syntax::File};
use dui_core::source_model as m;
pub(crate) use reads::push_direct_reads;
pub(crate) use static_eval::static_literal;
use std::collections::BTreeMap;
pub(crate) use syntax_values::enclosing_const;
pub(crate) use syntax_values::object_key;
use tree_sitter::Node as Ast;

pub struct Context<'a> {
    pub file: &'a File,
    pub component: Option<Ast<'a>>,
    pub catalog_preview: Option<&'a crate::catalog_preview::Preview>,
    pub message_catalog: Option<&'a crate::message_namespace::Catalog>,
    pub files: &'a Files,
    pub slots: &'a [m::Slot],
    pub props_object: Option<&'a str>,
    pub class_render: bool,
    pub signatures: &'a BTreeMap<String, Vec<m::Slot>>,
    pub modules: style::modules::Bindings<'a>,
    pub stylesheet_needs_build: bool,
    pub built: Option<&'a style::built::Sheet<'a>>,
    pub sources: &'a [style::built::Sheet<'a>],
    pub items: Vec<(String, String, Vec<String>)>,
    pub item_types: BTreeMap<String, m::TypeRef>,
    pub table_template: bool,
    pub bindings: Vec<std::collections::BTreeSet<String>>,
    pub constants: BTreeMap<String, serde_json::Value>,
    /// JSX const initializers currently being lowered, so a missed cycle cannot recurse.
    pub jsx_const_uses: Vec<usize>,
    pub model: &'a mut m::SourceModel,
    pub pending_diagnostics: std::cell::RefCell<Vec<m::Diagnostic>>,
    pub registry: Option<&'a RegistryPackages>,
    pub use_render_rule: Option<String>,
}
