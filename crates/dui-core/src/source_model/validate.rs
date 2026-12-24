//! Rules the JSON Schema cannot express: references resolve, identifiers are unique and
//! sorted, item reads stay inside their list, style values fit their property, and token
//! aliases do not loop.

mod control;

mod accepts;
mod animation;
mod built_css;
mod check;
mod component;
mod declaration;
mod document;
mod document_style;
mod edge;
mod element;
mod error;
mod execution;
mod expr;
mod features;
mod font_face;
mod length_sum;
mod model;
mod motion;
mod node;
mod page_styles;
mod parameters;
mod program;
mod remote_resource;
mod scope;
mod shadow_root;
mod style;
pub(super) mod text;
mod value_type;

pub(crate) use accepts::accepts;
pub use accepts::style_keywords;
pub use error::ModelError;
pub use features::capabilities::{required_features, validate_reader_capabilities};

use super::component::Component;
use super::model::SourceModel;
use super::tree::Node;
use check::Check;

pub fn validate(model: &SourceModel) -> Result<(), Vec<ModelError>> {
    Check::new(model).validated().map(|_| ())
}

/// Validate the entire model and locate a unique node in its declaring component.
/// The validator also visits JSX values and templates embedded in expressions.
/// An invalid model, including one with duplicate IDs, never yields a selection.
pub fn validate_and_find_node<'a>(
    model: &'a SourceModel,
    id: &'a str,
) -> Result<Option<(&'a Component, &'a Node)>, Vec<ModelError>> {
    let mut check = Check::new(model);
    check.requested = Some(id);
    Ok(check.validated()?.selected)
}
