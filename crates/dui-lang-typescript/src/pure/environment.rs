//! Owns reads of browser facts such as the preferred language.

use super::{Compiler, lexical::Scope, syntax_facts::static_member_chain};
use crate::syntax::{File, children, field, unwrap_expr};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

fn empty_arguments(node: Ast<'_>) -> bool {
    field(node, "arguments").is_some_and(|arguments| children(arguments).is_empty())
}

fn intl_constructor_name(file: &File, node: Ast<'_>) -> Option<String> {
    let node = unwrap_expr(node);
    let constructor = match node.kind() {
        "call_expression" if empty_arguments(node) => field(node, "function")?,
        "new_expression" if empty_arguments(node) => field(node, "constructor")?,
        _ => return None,
    };
    let chain = static_member_chain(file, constructor)?;
    if chain.len() == 2 && chain[0] == "Intl" {
        Some(chain[1].clone())
    } else {
        None
    }
}

fn intl_default_locale_read(file: &File, node: Ast<'_>) -> bool {
    let node = unwrap_expr(node);
    if node.kind() != "member_expression"
        || field(node, "optional_chain").is_some()
        || file.name(node, "property") != Some("locale")
    {
        return false;
    }
    let resolved_call = unwrap_expr(field(node, "object").unwrap_or(node));
    if resolved_call.kind() != "call_expression" || !empty_arguments(resolved_call) {
        return false;
    }
    let resolved_member = unwrap_expr(field(resolved_call, "function").unwrap_or(resolved_call));
    if resolved_member.kind() != "member_expression"
        || field(resolved_member, "optional_chain").is_some()
        || file.name(resolved_member, "property") != Some("resolvedOptions")
    {
        return false;
    }
    let constructor = unwrap_expr(field(resolved_member, "object").unwrap_or(resolved_member));
    intl_constructor_name(file, constructor).is_some_and(|name| {
        matches!(
            name.as_str(),
            "Collator"
                | "DateTimeFormat"
                | "DisplayNames"
                | "ListFormat"
                | "NumberFormat"
                | "PluralRules"
                | "RelativeTimeFormat"
                | "Segmenter"
        )
    })
}

impl<'a> Compiler<'a> {
    pub(super) fn environment_expression(
        &self,
        scope: Scope<'_>,
        node: Ast<'_>,
    ) -> Option<m::Expr> {
        let file = scope.file;
        let node = unwrap_expr(node);
        if intl_default_locale_read(file, node) && self.is_global(scope, "Intl") {
            return Some(m::Expr::Environment {
                fact: m::EnvironmentFact::Language,
                resource: None,
            });
        }
        let chain = static_member_chain(file, node)?;
        if !self.is_global(scope, chain.first()?) {
            return None;
        }
        let path = match chain.as_slice() {
            [root, rest @ ..] if matches!(root.as_str(), "window" | "globalThis") => rest,
            chain => chain,
        };
        let [object, property] = path else {
            return None;
        };
        let fact = match (object.as_str(), property.as_str()) {
            ("navigator", "language") => m::EnvironmentFact::Language,
            ("navigator", "languages") => m::EnvironmentFact::Languages,
            _ => return None,
        };
        Some(m::Expr::Environment {
            fact,
            resource: None,
        })
    }
}
