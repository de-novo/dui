//! Owns removing a private memo cache around a pure computation.

use super::{
    Compiler,
    lexical::Lexical,
    opacity::is_opaque,
    syntax_facts::{declaration_is_const, same_syntax},
};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

impl<'a> Compiler<'a> {
    fn memo_get_declaration<'n>(
        &self,
        file: &File,
        statement: Ast<'n>,
    ) -> Option<(String, String, Ast<'n>)> {
        if !matches!(
            statement.kind(),
            "lexical_declaration" | "variable_declaration"
        ) || !statement_kind_is(file, statement, "let")
        {
            return None;
        }
        let declarators = children(statement);
        let [declarator] = declarators.as_slice() else {
            return None;
        };
        let name_node = field(*declarator, "name")?;
        if name_node.kind() != "identifier" {
            return None;
        }
        let get = unwrap_expr(field(*declarator, "value")?);
        if get.kind() != "call_expression" {
            return None;
        }
        let get_fn = field(get, "function")?;
        if file.name(get_fn, "property") != Some("get") {
            return None;
        }
        let cache_node = unwrap_expr(field(get_fn, "object")?);
        if cache_node.kind() != "identifier" {
            return None;
        }
        let args = children(field(get, "arguments")?);
        let [key] = args.as_slice() else {
            return None;
        };
        Some((
            file.text(name_node).to_owned(),
            file.text(cache_node).to_owned(),
            *key,
        ))
    }

    fn memo_miss_if<'n>(
        &self,
        file: &File,
        statement: Ast<'n>,
        local: &str,
    ) -> Option<Vec<Ast<'n>>> {
        if statement.kind() != "if_statement" || field(statement, "alternative").is_some() {
            return None;
        }
        let condition = unwrap_expr(field(statement, "condition")?);
        if condition.kind() != "unary_expression"
            || file.name(condition, "operator") != Some("!")
            || field(condition, "argument")
                .map(unwrap_expr)
                .is_none_or(|argument| {
                    argument.kind() != "identifier" || file.text(argument) != local
                })
        {
            return None;
        }
        let consequence = field(statement, "consequence")?;
        Some(if consequence.kind() == "statement_block" {
            children(consequence)
        } else {
            vec![consequence]
        })
    }

    fn memo_set_call<'n>(
        &self,
        file: &File,
        statement: Ast<'n>,
        cache: &str,
    ) -> Option<(Ast<'n>, Ast<'n>, usize)> {
        if statement.kind() != "expression_statement" {
            return None;
        }
        let set = unwrap_expr(first(statement)?);
        if set.kind() != "call_expression" {
            return None;
        }
        let set_fn = field(set, "function")?;
        if file.name(set_fn, "property") != Some("set")
            || field(set_fn, "object")
                .map(unwrap_expr)
                .is_none_or(|object| object.kind() != "identifier" || file.text(object) != cache)
        {
            return None;
        }
        let args = children(field(set, "arguments")?);
        let [key, value] = args.as_slice() else {
            return None;
        };
        Some((*key, unwrap_expr(*value), set.id()))
    }

    fn empty_cache_constructor(&self, file: &File, node: Ast<'_>) -> bool {
        let node = unwrap_expr(node);
        node.kind() == "new_expression"
            && field(node, "constructor").is_some_and(|constructor| {
                constructor.kind() == "identifier"
                    && matches!(file.text(constructor), "Map" | "WeakMap")
            })
            && field(node, "arguments").is_none_or(|arguments| children(arguments).is_empty())
    }

    /// Elide a nested first-miss memo-cache read when the cache is provably private and
    /// the value stored for a key is the same pure value computed for that key. Cache
    /// construction and bookkeeping are not part of the returned model expression.
    fn nested_memo_body(
        &mut self,
        file: &File,
        body: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        let statements = children(body);
        let mut position = 0;
        let mut outer_cache: Option<(String, usize)> = None;
        let mut last_cache: Option<String> = None;
        while position + 1 < statements.len() {
            let Some((local, cache, key)) = self.memo_get_declaration(file, statements[position])
            else {
                break;
            };
            let miss = self.memo_miss_if(file, statements[position + 1], &local)?;
            let [set_statement] = miss.as_slice() else {
                break;
            };
            let Some((set_key, set_value, set_id)) =
                self.memo_set_call(file, *set_statement, &cache)
            else {
                break;
            };
            if !same_syntax(file, key, set_key) || set_value.kind() != "assignment_expression" {
                break;
            }
            let left = unwrap_expr(field(set_value, "left")?);
            let right = unwrap_expr(field(set_value, "right")?);
            if left.kind() != "identifier"
                || file.text(left) != local
                || !self.empty_cache_constructor(file, right)
            {
                break;
            }
            if outer_cache.is_none() {
                outer_cache = Some((cache.clone(), set_id));
            }
            last_cache = Some(local);
            position += 2;
        }
        let result_cache = last_cache?;
        let (outer_cache, outer_set) = outer_cache?;
        if !self.cache_is_memo_only(file, &outer_cache, outer_set) || position >= statements.len() {
            return None;
        }

        let setup_start = position;
        while position < statements.len()
            && self
                .memo_get_declaration(file, statements[position])
                .is_none()
            && Self::declaration_bindings(file, statements[position]).is_some()
        {
            position += 1;
        }
        let setup = &statements[setup_start..position];
        if position + 2 >= statements.len() {
            return None;
        }
        let (result, cache, key) = self.memo_get_declaration(file, statements[position])?;
        if cache != result_cache {
            return None;
        }
        let miss = self.memo_miss_if(file, statements[position + 1], &result)?;
        let (set_statement, before_set) = miss.as_slice().split_last()?;
        let (assign_statement, miss_setup) = before_set.split_last()?;
        if assign_statement.kind() != "expression_statement" {
            return None;
        }
        let assignment = unwrap_expr(first(*assign_statement)?);
        if assignment.kind() != "assignment_expression"
            || field(assignment, "left")
                .map(unwrap_expr)
                .is_none_or(|left| left.kind() != "identifier" || file.text(left) != result)
        {
            return None;
        }
        let compute = unwrap_expr(field(assignment, "right")?);
        let (set_key, set_value, _) = self.memo_set_call(file, *set_statement, &cache)?;
        if !same_syntax(file, key, set_key)
            || set_value.kind() != "identifier"
            || file.text(set_value) != result
        {
            return None;
        }
        let returned = statements.get(position + 2)?;
        if returned.kind() != "return_statement"
            || first(*returned)
                .map(unwrap_expr)
                .is_none_or(|value| value.kind() != "identifier" || file.text(value) != result)
            || position + 3 != statements.len()
        {
            return None;
        }

        let mut bindings = Vec::new();
        for statement in setup.iter().chain(miss_setup.iter()) {
            bindings.extend(Self::declaration_bindings(file, *statement)?);
        }
        self.bindings_expression(file, &bindings, compute, lexical, host_active, depth + 1)
    }

    pub(super) fn memo_body(
        &mut self,
        file: &File,
        body: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        let statements = children(body);
        if let Some(value) = self.nested_memo_body(file, body, lexical, host_active, depth + 1) {
            return Some(value);
        }
        if statements.len() != 3 || !self.spend() {
            return None;
        }
        let declaration = statements[0];
        if !matches!(
            declaration.kind(),
            "lexical_declaration" | "variable_declaration"
        ) || !statement_kind_is(file, declaration, "let")
        {
            return None;
        }
        let declarators = children(declaration);
        let [declarator] = declarators.as_slice() else {
            return None;
        };
        let name_node = field(*declarator, "name")?;
        if name_node.kind() != "identifier" {
            return None;
        }
        let local = file.text(name_node);
        let get = unwrap_expr(field(*declarator, "value")?);
        if get.kind() != "call_expression" {
            return None;
        }
        let get_fn = field(get, "function")?;
        if file.name(get_fn, "property") != Some("get") {
            return None;
        }
        let cache_node = unwrap_expr(field(get_fn, "object")?);
        if cache_node.kind() != "identifier" {
            return None;
        }
        let cache = file.text(cache_node);
        let get_args = children(field(get, "arguments")?);
        let [key] = get_args.as_slice() else {
            return None;
        };

        let if_statement = statements[1];
        if if_statement.kind() != "if_statement" || field(if_statement, "alternative").is_some() {
            return None;
        }
        let condition = unwrap_expr(field(if_statement, "condition")?);
        if condition.kind() != "unary_expression"
            || file.name(condition, "operator") != Some("!")
            || field(condition, "argument")
                .map(unwrap_expr)
                .is_none_or(|argument| {
                    argument.kind() != "identifier" || file.text(argument) != local
                })
        {
            return None;
        }
        let consequence = field(if_statement, "consequence")?;
        let block = if consequence.kind() == "statement_block" {
            children(consequence)
        } else {
            vec![consequence]
        };
        let [assign_statement, set_statement] = block.as_slice() else {
            return None;
        };
        if assign_statement.kind() != "expression_statement"
            || set_statement.kind() != "expression_statement"
        {
            return None;
        }
        let assignment = unwrap_expr(first(*assign_statement)?);
        if assignment.kind() != "assignment_expression"
            || field(assignment, "left")
                .map(unwrap_expr)
                .is_none_or(|left| left.kind() != "identifier" || file.text(left) != local)
        {
            return None;
        }
        let compute = unwrap_expr(field(assignment, "right")?);
        let set = unwrap_expr(first(*set_statement)?);
        if set.kind() != "call_expression" {
            return None;
        }
        let set_fn = field(set, "function")?;
        if file.name(set_fn, "property") != Some("set")
            || field(set_fn, "object")
                .map(unwrap_expr)
                .is_none_or(|object| object.kind() != "identifier" || file.text(object) != cache)
        {
            return None;
        }
        let set_args = children(field(set, "arguments")?);
        let [set_key, set_value] = set_args.as_slice() else {
            return None;
        };
        if !same_syntax(file, *key, *set_key)
            || unwrap_expr(*set_value).kind() != "identifier"
            || file.text(unwrap_expr(*set_value)) != local
        {
            return None;
        }
        let returned = statements[2];
        if returned.kind() != "return_statement"
            || first(returned)
                .map(unwrap_expr)
                .is_none_or(|value| value.kind() != "identifier" || file.text(value) != local)
        {
            return None;
        }
        if !self.cache_is_memo_only(file, cache, set.id()) {
            return None;
        }
        let value = self.expression(file, compute, lexical, host_active, depth + 1);
        (!is_opaque(&value)).then_some(value)
    }

    fn cache_is_memo_only(&self, file: &File, cache: &str, accepted_set: usize) -> bool {
        if file.exported(cache).is_some() {
            return false;
        }
        let Some(declaration) = file.declarations().into_iter().find(|declaration| {
            declaration.kind() == "variable_declarator"
                && file.name(*declaration, "name") == Some(cache)
        }) else {
            return false;
        };
        if !declaration_is_const(file, declaration) {
            return false;
        }
        let init = unwrap_expr(field(declaration, "value").unwrap_or(declaration));
        if init.kind() != "new_expression"
            || field(init, "constructor")
                .is_none_or(|constructor| !matches!(file.text(constructor), "Map" | "WeakMap"))
            || !children(field(init, "arguments").unwrap_or(init)).is_empty()
        {
            return false;
        }
        fn bad_use(file: &File, node: Ast<'_>, cache: &str, accepted_set: usize) -> bool {
            let own = match node.kind() {
                "assignment_expression" | "augmented_assignment_expression" => field(node, "left")
                    .map(unwrap_expr)
                    .is_some_and(|left| left.kind() == "identifier" && file.text(left) == cache),
                "call_expression" => field(node, "function").is_some_and(|function| {
                    function.kind() == "member_expression"
                        && matches!(
                            file.name(function, "property"),
                            Some("set" | "delete" | "clear")
                        )
                        && field(function, "object").is_some_and(|object| {
                            object.kind() == "identifier" && file.text(object) == cache
                        })
                        && node.id() != accepted_set
                }),
                _ => false,
            };
            own || children(node)
                .into_iter()
                .any(|child| bad_use(file, child, cache, accepted_set))
        }
        !bad_use(file, file.tree.root_node(), cache, accepted_set)
    }
}

fn statement_kind_is(file: &File, statement: Ast<'_>, kind: &str) -> bool {
    statement
        .child(0)
        .is_some_and(|token| file.text(token) == kind)
}
