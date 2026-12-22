//! Owns removing a private memo cache around a pure computation.

use super::{
    Compiler,
    lexical::Scope,
    opacity::is_opaque,
    statements::{Continuation, declaration_bindings},
    syntax_facts::{
        block_statements, declaration_is_const, declaration_keyword, is_identifier, same_syntax,
    },
};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

/// `let local = cache.get(key)`
struct CacheRead<'t> {
    local: String,
    cache: String,
    key: Ast<'t>,
}

/// `cache.set(key, value)`
struct CacheWrite<'t> {
    key: Ast<'t>,
    value: Ast<'t>,
    call_id: usize,
}

/// `let local = cache.get(key); if (!local) { …setup; local = value; cache.set(key, local); }
/// return local;`
struct CachedResult<'t> {
    cache: String,
    setup: Vec<Ast<'t>>,
    value: Ast<'t>,
    write_id: usize,
}

/// `cache.method(…)` on a plain identifier: the cache name and the arguments.
fn cache_call<'t>(file: &File, call: Ast<'t>, method: &str) -> Option<(String, Vec<Ast<'t>>)> {
    let function = field(call, "function").filter(|_| call.kind() == "call_expression")?;
    if file.name(function, "property") != Some(method) {
        return None;
    }
    let cache = field(function, "object")
        .map(unwrap_expr)
        .filter(|cache| cache.kind() == "identifier")?;
    Some((
        file.text(cache).to_owned(),
        children(field(call, "arguments")?),
    ))
}

fn cache_read<'t>(file: &File, statement: Ast<'t>) -> Option<CacheRead<'t>> {
    declaration_keyword(file, statement).filter(|keyword| *keyword == "let")?;
    let declarators = children(statement);
    let [declarator] = declarators.as_slice() else {
        return None;
    };
    let name = field(*declarator, "name").filter(|name| name.kind() == "identifier")?;
    let value = unwrap_expr(field(*declarator, "value")?);
    let (cache, arguments) = cache_call(file, value, "get")?;
    let [key] = arguments.as_slice() else {
        return None;
    };
    Some(CacheRead {
        local: file.text(name).to_owned(),
        cache,
        key: *key,
    })
}

/// The statements of `if (!local) { … }`.
fn miss_branch<'t>(file: &File, statement: Ast<'t>, local: &str) -> Option<Vec<Ast<'t>>> {
    if statement.kind() != "if_statement" || field(statement, "alternative").is_some() {
        return None;
    }
    let condition = unwrap_expr(field(statement, "condition")?);
    let tests_local = condition.kind() == "unary_expression"
        && file.name(condition, "operator") == Some("!")
        && field(condition, "argument")
            .is_some_and(|argument| is_identifier(file, argument, local));
    tests_local
        .then(|| field(statement, "consequence").map(block_statements))
        .flatten()
}

fn cache_write<'t>(file: &File, statement: Ast<'t>, cache: &str) -> Option<CacheWrite<'t>> {
    if statement.kind() != "expression_statement" {
        return None;
    }
    let call = unwrap_expr(first(statement)?);
    let (written, arguments) = cache_call(file, call, "set")?;
    let [key, value] = arguments.as_slice() else {
        return None;
    };
    (written == cache).then(|| CacheWrite {
        key: *key,
        value: unwrap_expr(*value),
        call_id: call.id(),
    })
}

/// The value in `name = value`.
fn assigned_value<'t>(file: &File, assignment: Ast<'t>, name: &str) -> Option<Ast<'t>> {
    let left =
        field(assignment, "left").filter(|_| assignment.kind() == "assignment_expression")?;
    is_identifier(file, left, name)
        .then(|| field(assignment, "right").map(unwrap_expr))
        .flatten()
}

fn cached_result<'t>(file: &File, statements: &[Ast<'t>]) -> Option<CachedResult<'t>> {
    let [read, miss, returned] = statements else {
        return None;
    };
    let read = cache_read(file, *read)?;
    let miss = miss_branch(file, *miss, &read.local)?;
    let [setup @ .., assignment, write] = miss.as_slice() else {
        return None;
    };
    let assignment = first(*assignment)
        .filter(|_| assignment.kind() == "expression_statement")
        .map(unwrap_expr)?;
    let value = assigned_value(file, assignment, &read.local)?;
    let write = cache_write(file, *write, &read.cache)?;
    let returns_local = returned.kind() == "return_statement"
        && first(*returned).is_some_and(|value| is_identifier(file, value, &read.local));
    (same_syntax(file, read.key, write.key)
        && is_identifier(file, write.value, &read.local)
        && returns_local)
        .then(|| CachedResult {
            cache: read.cache,
            setup: setup.to_vec(),
            value,
            write_id: write.call_id,
        })
}

fn is_empty_cache(file: &File, node: Ast<'_>) -> bool {
    let node = unwrap_expr(node);
    node.kind() == "new_expression"
        && field(node, "constructor").is_some_and(|constructor| {
            constructor.kind() == "identifier"
                && matches!(file.text(constructor), "Map" | "WeakMap")
        })
        && field(node, "arguments").is_none_or(|arguments| children(arguments).is_empty())
}

/// A chain of lookups that creates each missing inner cache:
/// `let inner = outer.get(key); if (!inner) outer.set(key, inner = new Map());`
struct NestedCaches<'t, 'n> {
    outermost: String,
    outermost_write: usize,
    innermost: String,
    /// The statements after the lookups.
    rest: &'n [Ast<'t>],
}

fn nested_lookup(file: &File, read: Ast<'_>, miss: Ast<'_>) -> Option<Option<NestedLookup>> {
    let Some(read) = cache_read(file, read) else {
        return Some(None);
    };
    let miss = miss_branch(file, miss, &read.local)?;
    let [write] = miss.as_slice() else {
        return Some(None);
    };
    let Some(write) = cache_write(file, *write, &read.cache) else {
        return Some(None);
    };
    let creates_cache = same_syntax(file, read.key, write.key)
        && assigned_value(file, write.value, &read.local)
            .is_some_and(|value| is_empty_cache(file, value));
    Some(creates_cache.then_some(NestedLookup {
        cache: read.cache,
        inner: read.local,
        write_id: write.call_id,
    }))
}

struct NestedLookup {
    cache: String,
    inner: String,
    write_id: usize,
}

fn nested_caches<'t, 'n>(file: &File, statements: &'n [Ast<'t>]) -> Option<NestedCaches<'t, 'n>> {
    let mut nested: Option<NestedCaches<'t, 'n>> = None;
    let mut rest = statements;
    while let [read, miss, after @ ..] = rest {
        let Some(lookup) = nested_lookup(file, *read, *miss)? else {
            break;
        };
        rest = after;
        nested = Some(match nested {
            Some(outer) => NestedCaches {
                innermost: lookup.inner,
                rest,
                ..outer
            },
            None => NestedCaches {
                outermost: lookup.cache,
                outermost_write: lookup.write_id,
                innermost: lookup.inner,
                rest,
            },
        });
    }
    nested
}

/// Whether nothing but the accepted write changes a module's private cache.
fn cache_is_memo_only(file: &File, cache: &str, accepted_write: usize) -> bool {
    if file.exported(cache).is_some() {
        return false;
    }
    let Some(declaration) = file.declarations().into_iter().find(|declaration| {
        declaration.kind() == "variable_declarator"
            && file.name(*declaration, "name") == Some(cache)
    }) else {
        return false;
    };
    let created_empty = field(declaration, "value").is_some_and(|value| {
        field(unwrap_expr(value), "arguments").is_some() && is_empty_cache(file, value)
    });
    declaration_is_const(file, declaration)
        && created_empty
        && !changes_cache(file, file.tree.root_node(), cache, accepted_write)
}

fn changes_cache(file: &File, node: Ast<'_>, cache: &str, accepted_write: usize) -> bool {
    let own = match node.kind() {
        "assignment_expression" | "augmented_assignment_expression" => {
            field(node, "left").is_some_and(|left| is_identifier(file, left, cache))
        }
        "call_expression" => field(node, "function").is_some_and(|function| {
            function.kind() == "member_expression"
                && matches!(
                    file.name(function, "property"),
                    Some("set" | "delete" | "clear")
                )
                && field(function, "object").is_some_and(|object| {
                    object.kind() == "identifier" && file.text(object) == cache
                })
                && node.id() != accepted_write
        }),
        _ => false,
    };
    own || children(node)
        .into_iter()
        .any(|child| changes_cache(file, child, cache, accepted_write))
}

impl<'a> Compiler<'a> {
    /// The computation behind `let x = cache.get(key); if (!x) { x = …; cache.set(key, x) }`,
    /// when the cache is provably private.
    pub(super) fn memo_body(&mut self, scope: Scope<'_>, body: Ast<'_>) -> Option<m::Expr> {
        let statements = children(body);
        if let Some(value) = self.nested_memo_body(scope.deeper(), &statements) {
            return Some(value);
        }
        if statements.len() != 3 || !self.spend() {
            return None;
        }
        let result = cached_result(scope.file, &statements)?;
        if !result.setup.is_empty()
            || !cache_is_memo_only(scope.file, &result.cache, result.write_id)
        {
            return None;
        }
        let value = self.operand(scope, result.value);
        (!is_opaque(&value)).then_some(value)
    }

    /// Elide a nested first-miss memo-cache read when the cache is provably private and
    /// the value stored for a key is the same pure value computed for that key. Cache
    /// construction and bookkeeping are not part of the returned model expression.
    fn nested_memo_body(&mut self, scope: Scope<'_>, statements: &[Ast<'_>]) -> Option<m::Expr> {
        let file = scope.file;
        let caches = nested_caches(file, statements)?;
        if !cache_is_memo_only(file, &caches.outermost, caches.outermost_write) {
            return None;
        }
        let (setup, result) = caches.rest.split_at(caches.rest.len().checked_sub(3)?);
        let result =
            cached_result(file, result).filter(|result| result.cache == caches.innermost)?;
        if setup
            .iter()
            .any(|statement| cache_read(file, *statement).is_some())
        {
            return None;
        }
        let mut bindings = Vec::new();
        for statement in setup.iter().chain(&result.setup) {
            bindings.extend(declaration_bindings(file, *statement)?);
        }
        self.with_bindings(scope.deeper(), &bindings, Continuation::Value(result.value))
    }
}
