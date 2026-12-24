//! Reads template and object literals whose parts are read by the caller.

use super::syntax_values::object_key;
use crate::syntax::{File, children, field, first};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

/// A template literal as a chain of `+`, or `None` where a part has no `value`.
pub(super) fn template_text<'t>(
    file: &File,
    template: Ast<'t>,
    mut value: impl FnMut(Ast<'t>) -> Option<m::Expr>,
) -> Option<m::Expr> {
    let parts = children(template);
    if parts.len() > 32
        || !parts
            .iter()
            .all(|p| matches!(p.kind(), "string_fragment" | "template_substitution"))
    {
        return None;
    }
    let mut text = m::Expr::Literal { value: "".into() };
    for part in parts {
        let piece = if part.kind() == "string_fragment" {
            m::Expr::Literal {
                value: file.text(part).into(),
            }
        } else if let Some(substitution) = first(part) {
            value(substitution)?
        } else {
            continue;
        };
        text = m::Expr::Binary {
            operator: "+".into(),
            left: Box::new(text),
            right: Box::new(piece),
        };
    }
    Some(text)
}

/// The properties of an object literal made only of pairs and shorthand names.
pub(super) fn closed_properties<'t>(
    file: &File,
    members: &[Ast<'t>],
    mut value: impl FnMut(Ast<'t>) -> Option<m::Expr>,
) -> Option<BTreeMap<String, m::Expr>> {
    let mut properties = BTreeMap::new();
    for member in members {
        let (key, node) = match member.kind() {
            "pair" => (
                object_key(file, field(*member, "key")?)?,
                field(*member, "value")?,
            ),
            "shorthand_property_identifier" => (file.text(*member).to_owned(), *member),
            _ => return None,
        };
        properties.insert(key, value(node)?);
    }
    Some(properties)
}
