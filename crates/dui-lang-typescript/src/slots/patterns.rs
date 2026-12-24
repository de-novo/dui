//! Owns reading which property each part of an object pattern binds.

use crate::render::object_key;
use crate::syntax::{File, children, field};
use tree_sitter::Node as Ast;

/// One property an object pattern binds to a local name.
pub(crate) struct DestructuredProp<'a> {
    pub(crate) key: String,
    pub(crate) local: String,
    /// The identifier that introduces the local name.
    pub(crate) name_node: Ast<'a>,
    pub(crate) default: Option<Ast<'a>>,
    pub(crate) bind: Ast<'a>,
}

pub(crate) fn destructured_props<'a>(
    file: &'a File,
    pattern: Ast<'a>,
) -> Vec<DestructuredProp<'a>> {
    children(pattern)
        .into_iter()
        .filter_map(|bind| destructured_prop(file, bind))
        .collect()
}

pub(super) fn destructured_prop<'a>(file: &'a File, bind: Ast<'a>) -> Option<DestructuredProp<'a>> {
    let (key, name_node, default) = match bind.kind() {
        "shorthand_property_identifier_pattern" => (None, bind, None),
        "object_assignment_pattern" => (None, field(bind, "left")?, field(bind, "right")),
        "pair_pattern" => {
            let key = object_key(file, field(bind, "key")?)?;
            let value = field(bind, "value")?;
            if value.kind() == "assignment_pattern" {
                (Some(key), field(value, "left")?, field(value, "right"))
            } else {
                (Some(key), value, None)
            }
        }
        _ => return None,
    };
    if !is_name(name_node) {
        return None;
    }
    let local = file.text(name_node).to_owned();
    Some(DestructuredProp {
        key: key.unwrap_or_else(|| local.clone()),
        local,
        name_node,
        default,
        bind,
    })
}

pub(super) fn is_name(node: Ast<'_>) -> bool {
    matches!(
        node.kind(),
        "identifier" | "shorthand_property_identifier_pattern"
    )
}
