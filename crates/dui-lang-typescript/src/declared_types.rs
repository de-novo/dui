//! Owns reading declared TypeScript types into model type references.

use super::{
    symbols::{Files, literal, symbol},
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

pub(crate) fn unknown() -> m::TypeRef {
    m::TypeRef::Unknown { text: None }
}
pub(crate) fn type_ref(files: &Files, file: &File, node: Option<Ast<'_>>) -> m::TypeRef {
    let Some(n) = node.map(unwrap_expr) else {
        return unknown();
    };
    let text = file.text(n);
    match (n.kind(), text) {
        ("predefined_type", "boolean") => m::TypeRef::Boolean,
        ("predefined_type", "string") => m::TypeRef::String,
        ("predefined_type", "number") => m::TypeRef::Number,
        ("function_type", _) => m::TypeRef::Function,
        ("array_type", _) => m::TypeRef::Array {
            item: Box::new(type_ref(files, file, first(n))),
        },
        ("union_type", _) => {
            let vals: Option<Vec<_>> = children(n).into_iter().map(|c| literal(file, c)).collect();
            if let Some(values) = vals {
                return m::TypeRef::Enum { values };
            }
            m::TypeRef::Unknown {
                text: Some(text.into()),
            }
        }
        (_, "ReactNode" | "React.ReactNode" | "JSX.Element") => m::TypeRef::Node,
        ("type_identifier", _) => {
            if let Some((f, name)) = symbol(files, file, text)
                && f.declarations().iter().any(|d| {
                    (d.kind() == "interface_declaration"
                        || (d.kind() == "type_alias_declaration"
                            && field(*d, "value")
                                .is_some_and(|value| unwrap_expr(value).kind() == "object_type")))
                        && f.name(*d, "name") == Some(name)
                })
            {
                return m::TypeRef::Object {
                    schema: format!("{}#{name}", f.path),
                };
            }
            m::TypeRef::Unknown {
                text: Some(text.into()),
            }
        }
        _ => m::TypeRef::Unknown {
            text: Some(text.into()),
        },
    }
}
pub(crate) fn fields(files: &Files, file: &File, body: Ast<'_>) -> Vec<m::Field> {
    children(body)
        .into_iter()
        .filter(|c| matches!(c.kind(), "property_signature" | "method_signature"))
        .filter_map(|c| {
            Some(m::Field {
                name: file.name(c, "name")?.into(),
                ty: if c.kind() == "method_signature" {
                    m::TypeRef::Function
                } else {
                    type_ref(files, file, field(c, "type"))
                },
                optional: c.children(&mut c.walk()).any(|n| n.kind() == "?"),
            })
        })
        .collect()
}
pub(crate) fn object_type_fields(files: &Files, file: &File, node: Ast<'_>) -> Vec<m::Field> {
    let n = unwrap_expr(node);
    if matches!(n.kind(), "object_type" | "interface_body") {
        return fields(files, file, n);
    }
    if matches!(
        n.kind(),
        "intersection_type" | "union_type" | "parenthesized_type"
    ) {
        return children(n)
            .into_iter()
            .flat_map(|part| object_type_fields(files, file, part))
            .collect();
    }
    // A Readonly wrapper around an inline prop record preserves its declared keys.
    // Do not apply the built-in meaning to an imported or locally redeclared name.
    if n.kind() == "generic_type"
        && file.name(n, "name") == Some("Readonly")
        && !file.bindings.contains_key("Readonly")
        && !file
            .declarations()
            .into_iter()
            .any(|declaration| file.name(declaration, "name") == Some("Readonly"))
        && let Some(args) = field(n, "type_arguments")
        && let [record] = children(args).as_slice()
        && record.kind() == "object_type"
    {
        return fields(files, file, *record);
    }
    if n.kind() == "type_identifier"
        && let Some((target, name)) = symbol(files, file, file.text(n))
    {
        for declaration in target.declarations() {
            if declaration.kind() == "interface_declaration"
                && target.name(declaration, "name") == Some(name)
                && let Some(body) = field(declaration, "body")
            {
                return fields(files, target, body);
            }
            if declaration.kind() == "type_alias_declaration"
                && target.name(declaration, "name") == Some(name)
                && let Some(value) = field(declaration, "value")
            {
                return object_type_fields(files, target, value);
            }
        }
    }
    Vec::new()
}
