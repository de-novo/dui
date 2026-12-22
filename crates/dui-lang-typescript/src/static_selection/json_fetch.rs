//! Recognizes a fetch whose response is read as JSON.

use super::{
    super::{
        symbols::{Files, symbol},
        syntax::{File, children, unwrap_expr},
    },
    syntax_queries::{
        callee_name, function_decl, locally_shadowed, scope_binds, sole_argument, sole_parameter,
        unwrap_await,
    },
};
use crate::syntax::{field, first};
use tree_sitter::Node as Ast;

fn fetch_url_argument<'a>(file: &File, call: Ast<'a>) -> Option<Ast<'a>> {
    let args = children(field(call, "arguments")?);
    let [url, options @ ..] = args.as_slice() else {
        return None;
    };
    if options.is_empty() {
        return Some(unwrap_expr(*url));
    }
    let [options] = options else {
        return None;
    };
    let options = unwrap_expr(*options);
    if options.kind() != "object" {
        return None;
    }
    for child in children(options) {
        if child.kind() != "pair" {
            return None;
        }
        let key = field(child, "key").and_then(|key| crate::render::object_key(file, key))?;
        if !matches!(key.as_str(), "cache" | "signal") {
            return None;
        }
    }
    Some(unwrap_expr(*url))
}

pub(super) fn direct_fetch_argument<'a>(file: &File, node: Ast<'a>) -> Option<Ast<'a>> {
    let node = unwrap_expr(node);
    if node.kind() != "call_expression"
        || callee_name(file, node)? != "fetch"
        || file.bindings.contains_key("fetch")
        || scope_binds(file, file.tree.root_node(), "fetch")
        || locally_shadowed(file, node, "fetch")
    {
        return None;
    }
    fetch_url_argument(file, node)
}

pub(super) fn direct_json_url<'a>(
    files: &Files,
    file: &'a File,
    node: Ast<'a>,
    run_binding: &str,
) -> Option<Ast<'a>> {
    fn json_url<'a>(files: &Files, file: &'a File, node: Ast<'a>) -> Option<Ast<'a>> {
        let node = unwrap_await(node);
        if node.kind() != "call_expression" {
            return None;
        }
        if let Some(name) = callee_name(file, node)
            && json_wrapper(files, file, name)
        {
            return sole_argument(node);
        }
        let receiver = json_receiver(file, node)?;
        fetched_argument(file, receiver)
    }

    let node = unwrap_await(node);
    if node.kind() == "call_expression" {
        return json_url(files, file, node);
    }
    if node.kind() != "ternary_expression" {
        return None;
    }
    let condition = field(node, "condition").map(unwrap_expr)?;
    if condition.kind() != "identifier" || file.text(condition) != run_binding {
        return None;
    }
    let consequence = field(node, "consequence").map(unwrap_expr)?;
    let alternate = field(node, "alternative").map(unwrap_expr)?;
    (alternate.kind() == "undefined").then(|| json_url(files, file, consequence))?
}

pub(super) fn json_wrapper(files: &Files, file: &File, name: &str) -> bool {
    let Some((target, export)) = symbol(files, file, name) else {
        return false;
    };
    let Some(decl) = function_decl(target, export) else {
        return false;
    };
    if decl.kind() != "function_declaration"
        || decl.child(0).is_none_or(|node| node.kind() != "async")
    {
        return false;
    }
    let Some(parameter) = sole_parameter(target, decl) else {
        return false;
    };
    let Some(body) = field(decl, "body") else {
        return false;
    };
    let statements = children(body);
    let Some((ret, setup)) = statements.split_last() else {
        return false;
    };
    if ret.kind() != "return_statement" {
        return false;
    }
    let Some(receiver) = first(*ret).and_then(|expr| json_receiver(target, unwrap_await(expr)))
    else {
        return false;
    };
    let fetch = match setup {
        [] => Some(receiver),
        [init] | [init, _] if receiver.kind() == "identifier" => {
            let name = target.text(receiver);
            if setup
                .get(1)
                .is_some_and(|guard| !throws_on_failed_response(target, *guard, name))
            {
                return false;
            }
            let vars = children(*init);
            let [var] = vars.as_slice() else {
                return false;
            };
            if init.kind() != "lexical_declaration"
                || init.child(0).is_none_or(|kind| kind.kind() != "const")
                || var.kind() != "variable_declarator"
                || target.name(*var, "name") != Some(name)
            {
                return false;
            }
            field(*var, "value")
        }
        _ => None,
    };
    fetch
        .and_then(|expr| fetched_argument(target, expr))
        .is_some_and(|arg| arg.kind() == "identifier" && target.text(arg) == parameter)
}

fn throws_on_failed_response(file: &File, guard: Ast<'_>, name: &str) -> bool {
    if guard.kind() != "if_statement" || field(guard, "alternative").is_some() {
        return false;
    }
    let Some(condition) = field(guard, "condition").map(unwrap_expr) else {
        return false;
    };
    let Some(member) = field(condition, "argument").map(unwrap_expr) else {
        return false;
    };
    if condition.kind() != "unary_expression"
        || file.name(condition, "operator") != Some("!")
        || member.kind() != "member_expression"
        || file.name(member, "object") != Some(name)
        || file.name(member, "property") != Some("ok")
    {
        return false;
    }
    let Some(arm) = field(guard, "consequence") else {
        return false;
    };
    match arm.kind() {
        "throw_statement" => true,
        "statement_block" => {
            matches!(children(arm).as_slice(), [only] if only.kind() == "throw_statement")
        }
        _ => false,
    }
}

pub(super) fn awaited_value(node: Ast<'_>) -> Option<Ast<'_>> {
    let node = unwrap_expr(node);
    (node.kind() == "await_expression").then(|| unwrap_await(node))
}

pub(super) fn json_receiver<'a>(file: &File, call: Ast<'a>) -> Option<Ast<'a>> {
    if call.kind() != "call_expression" || !children(field(call, "arguments")?).is_empty() {
        return None;
    }
    let method = field(call, "function")?;
    (method.kind() == "member_expression" && file.name(method, "property") == Some("json"))
        .then(|| field(method, "object").map(unwrap_expr))?
}

pub(super) fn fetched_argument<'a>(file: &File, receiver: Ast<'a>) -> Option<Ast<'a>> {
    let call = awaited_value(receiver)?;
    if call.kind() != "call_expression"
        || callee_name(file, call)? != "fetch"
        || file.bindings.contains_key("fetch")
        || scope_binds(file, file.tree.root_node(), "fetch")
        || locally_shadowed(file, call, "fetch")
    {
        return None;
    }
    fetch_url_argument(file, call)
}
