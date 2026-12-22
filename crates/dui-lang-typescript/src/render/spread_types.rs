//! Finds the declared fields of a spread value.

use super::Context;
use crate::{
    symbols::{Files, symbol},
    syntax::{File, children, field, unwrap_expr},
};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

impl Context<'_> {
    fn type_object<'a>(
        files: &'a Files,
        file: &'a File,
        node: Ast<'a>,
        depth: usize,
    ) -> Option<(&'a File, Ast<'a>)> {
        if depth >= 12 {
            return None;
        }
        let node = unwrap_expr(node);
        if node.kind() == "object_type" {
            return Some((file, node));
        }
        if matches!(node.kind(), "intersection_type" | "parenthesized_type") {
            return children(node)
                .into_iter()
                .find_map(|part| Self::type_object(files, file, part, depth + 1));
        }
        if node.kind() == "type_identifier" {
            let (target, name) = symbol(files, file, file.text(node))?;
            for declaration in target.declarations() {
                if target.name(declaration, "name") != Some(name) {
                    continue;
                }
                if declaration.kind() == "interface_declaration"
                    && let Some(body) = field(declaration, "body")
                {
                    return Some((target, body));
                }
                if declaration.kind() == "type_alias_declaration"
                    && let Some(value) = field(declaration, "value")
                    && unwrap_expr(value).kind() == "object_type"
                {
                    return Some((target, unwrap_expr(value)));
                }
            }
        }
        None
    }

    fn schema_object<'a>(files: &'a Files, schema: &str) -> Option<(&'a File, Ast<'a>)> {
        let (path, name) = schema.split_once('#')?;
        let file = files.get(path)?;
        for declaration in file.declarations() {
            if file.name(declaration, "name") != Some(name) {
                continue;
            }
            if declaration.kind() == "interface_declaration"
                && let Some(body) = field(declaration, "body")
            {
                return Some((file, body));
            }
            if declaration.kind() == "type_alias_declaration"
                && let Some(value) = field(declaration, "value")
                && unwrap_expr(value).kind() == "object_type"
            {
                return Some((file, unwrap_expr(value)));
            }
        }
        None
    }

    /// Statically declared keys of an object-typed member chain. This is syntax evidence only:
    /// it never evaluates the object and it is used solely to flatten a spread into the keys
    /// the declared type proves may be present.
    pub(super) fn typed_spread_fields(&self, usage: Ast<'_>) -> Option<Vec<(String, m::Expr)>> {
        let base = self.expr(usage);
        let (schema, mut path) = match &base {
            m::Expr::Item { list, path } => {
                let schema = match self.item_types.get(list)? {
                    m::TypeRef::Object { schema } => schema.clone(),
                    _ => return None,
                };
                (schema, path.clone())
            }
            m::Expr::Slot { slot, path } => {
                let schema = match self
                    .slots
                    .iter()
                    .find(|candidate| &candidate.id == slot)?
                    .ty
                {
                    m::TypeRef::Object { ref schema } => schema.clone(),
                    _ => return None,
                };
                (schema, path.clone())
            }
            _ => return None,
        };
        if path.is_empty() {
            return None;
        }
        let (mut type_file, mut object) = Self::schema_object(self.files, &schema)?;
        let final_type = loop {
            let segment = path.remove(0);
            let property = children(object).into_iter().find(|child| {
                child.kind() == "property_signature"
                    && type_file.name(*child, "name") == Some(segment.as_str())
            })?;
            let ty = field(property, "type").map(unwrap_expr)?;
            if path.is_empty() {
                break ty;
            }
            let resolved = Self::type_object(self.files, type_file, ty, 0)?;
            type_file = resolved.0;
            object = resolved.1;
        };
        let (_, record) = Self::type_object(self.files, type_file, final_type, 0)?;
        let keys = children(record)
            .into_iter()
            .filter(|child| child.kind() == "property_signature")
            .filter_map(|child| type_file.name(child, "name").map(str::to_owned))
            .collect::<Vec<_>>();
        if keys.is_empty() {
            return None;
        }
        Some(
            keys.into_iter()
                .map(|key| (key.clone(), Self::append_static_key(base.clone(), key)))
                .collect(),
        )
    }
}
