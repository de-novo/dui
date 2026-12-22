//! Resolves a name at its place of use to a parameter, a constant or a table row.

use super::{
    Context,
    reads::push_direct_reads,
    syntax_values::{mentions_identifier, object_key, parameter_binding, pattern_binds_name},
};
use crate::{
    symbols::literal,
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

pub(super) fn opaque_local_parameters(
    file: &File,
    node: Ast<'_>,
    out: &mut std::collections::BTreeSet<String>,
) {
    if matches!(
        node.kind(),
        "arrow_function" | "function_expression" | "function_declaration"
    ) && let Some(parameters) = field(node, "parameters").or_else(|| field(node, "parameter"))
    {
        let nodes = if parameters.kind() == "formal_parameters" {
            children(parameters)
        } else {
            vec![parameters]
        };
        for parameter in nodes {
            if let Some((name, _, _)) = parameter_binding(file, parameter) {
                out.insert(name);
            }
        }
    }
    for child in children(node) {
        opaque_local_parameters(file, child, out);
    }
}

impl Context<'_> {
    pub(super) fn append_static_key(expr: m::Expr, key: String) -> m::Expr {
        match expr {
            m::Expr::Slot { slot, mut path } => {
                path.push(key);
                m::Expr::Slot { slot, path }
            }
            m::Expr::Item { list, mut path } => {
                path.push(key);
                m::Expr::Item { list, path }
            }
            m::Expr::Binding { name, mut path } => {
                path.push(key);
                m::Expr::Binding { name, path }
            }
            object => m::Expr::Index {
                object: Box::new(object),
                key: Box::new(m::Expr::Literal { value: key.into() }),
            },
        }
    }

    pub(super) fn binding(&self, n: Ast<'_>) -> Option<m::Expr> {
        self.binding_at(n, 0)
    }

    /// An initializer may be inlined only when every free slot, item, or render-function
    /// binding in the lowered expression is still in scope at the use site. Callback-local
    /// parameters are not free reads; `push_direct_reads` keeps them inside their function.
    fn inlined_reads_in_scope(&self, expr: &m::Expr) -> bool {
        let mut reads = Vec::new();
        push_direct_reads(expr, &mut reads);
        reads.iter().all(|read| {
            if matches!(read, m::Expr::Slot { .. }) {
                return true;
            }
            if let m::Expr::Item { list, .. } = read {
                return self.items.iter().any(|(_, item_list, _)| item_list == list);
            }
            if let m::Expr::Binding { name, .. } = read {
                return self.bindings.iter().rev().any(|scope| scope.contains(name));
            }
            false
        })
    }

    /// Resolve a constant object destructuring visible at an identifier, such as
    /// `const { error } = bag`. The outer `Option` records whether the identifier is
    /// locally bound; the inner one is `None` when that binding is not source-proven.
    /// This distinction prevents an unresolved local from falling through to an outer prop.
    fn destructured_local_read(&self, usage: Ast<'_>, name: &str) -> Option<Option<m::Expr>> {
        let mut blocks = Vec::new();
        let mut cursor = usage;
        while let Some(parent) = cursor.parent() {
            if parent.kind() == "statement_block" {
                blocks.push(parent);
            }
            if matches!(
                parent.kind(),
                "arrow_function"
                    | "function_expression"
                    | "function_declaration"
                    | "generator_function"
                    | "generator_function_declaration"
                    | "method_definition"
            ) {
                let parameters = field(parent, "parameters").or_else(|| field(parent, "parameter"));
                if parameters.is_some_and(|params| pattern_binds_name(self.file, params, name)) {
                    break;
                }
            }
            cursor = parent;
        }
        for block in blocks {
            for statement in children(block) {
                if !matches!(
                    statement.kind(),
                    "lexical_declaration" | "variable_declaration"
                ) {
                    continue;
                }
                for declarator in children(statement) {
                    if declarator.kind() != "variable_declarator" {
                        continue;
                    }
                    let Some(pattern) = field(declarator, "name") else {
                        continue;
                    };
                    if !pattern_binds_name(self.file, pattern, name) {
                        continue;
                    }
                    let slot_origin = |node: Ast<'_>| {
                        self.slots.iter().any(|slot| {
                            slot.name == name
                                && slot.location.file == self.file.path
                                && slot.location.start as usize == node.start_byte()
                        })
                    };
                    // Plain declarations can shadow a runtime input. Array destructuring is
                    // the hook slot's own binding shape (`const [narrow] = useState(...)`),
                    // so it is not a destructive object-property read and must fall through
                    // to ordinary slot resolution.
                    if pattern.kind() == "identifier" {
                        // A prior immutable local shadows a prop or external input of the same
                        // name. When its initializer is inside the structured or bounded-pure
                        // subset, inline that exact value instead of falling back to the
                        // shadowed slot. Mutable or unsupported bindings stay opaque, except
                        // hook-owned slots which keep their ordinary slot meaning.
                        if statement
                            .child(0)
                            .is_some_and(|token| token.kind() == "const")
                            && statement.end_byte() <= usage.start_byte()
                            && !crate::local_is_mutated(self.file, block, name)
                            && let Some(value) = field(declarator, "value").map(unwrap_expr)
                            && !mentions_identifier(self.file, value, name)
                            && let Some(expr) = self
                                .structured_operand_at(value, 0)
                                .or_else(|| {
                                    let locals = self.const_local_expressions(
                                        block,
                                        declarator.start_byte(),
                                        0,
                                    );
                                    self.pure_expression_with_locals(value, &locals)
                                })
                                .filter(|expr| self.inlined_reads_in_scope(expr))
                        {
                            return Some(Some(expr));
                        }
                        if slot_origin(pattern) {
                            continue;
                        }
                        return Some(None);
                    }
                    if pattern.kind() != "object_pattern" {
                        continue;
                    }
                    if !statement
                        .child(0)
                        .is_some_and(|token| token.kind() == "const")
                        || statement.end_byte() > usage.start_byte()
                    {
                        return Some(None);
                    }
                    let mut key = None;
                    let mut binding_node = None;
                    let mut unsupported = false;
                    for binding in children(pattern) {
                        match binding.kind() {
                            "shorthand_property_identifier_pattern"
                                if self.file.text(binding) == name =>
                            {
                                key = Some(name.to_owned());
                                binding_node = Some(binding);
                            }
                            "pair_pattern" => {
                                let value = field(binding, "value").unwrap_or(binding);
                                if matches!(
                                    value.kind(),
                                    "identifier" | "shorthand_property_identifier_pattern"
                                ) && self.file.text(value) == name
                                {
                                    key = field(binding, "key")
                                        .and_then(|key| object_key(self.file, key));
                                    binding_node = Some(value);
                                }
                            }
                            "object_assignment_pattern" | "assignment_pattern"
                                if pattern_binds_name(self.file, binding, name) =>
                            {
                                unsupported = true;
                            }
                            _ if pattern_binds_name(self.file, binding, name) => {
                                unsupported = true;
                            }
                            _ => {}
                        }
                    }
                    if let Some(binding_node) = binding_node
                        && let Some(slot) = self.slots.iter().find(|slot| {
                            slot.name == name
                                && slot.location.file == self.file.path
                                && slot.location.start as usize == binding_node.start_byte()
                        })
                        && !matches!(slot.initial, Some(m::Expr::Slot { .. }))
                    {
                        continue;
                    }
                    if unsupported {
                        return Some(None);
                    }
                    let Some(key) = key else {
                        return Some(None);
                    };
                    let Some(value) = field(declarator, "value") else {
                        return Some(None);
                    };
                    let base = self.binding(value).or_else(|| {
                        self.structured_operand_at(unwrap_expr(value), 0)
                            .or_else(|| self.pure_expression(unwrap_expr(value)))
                            .filter(|expr| self.inlined_reads_in_scope(expr))
                    });
                    return Some(base.map(|base| Self::append_static_key(base, key)));
                }
            }
        }
        None
    }

    /// Lower a bounded member/subscript chain. Static properties remain field paths on direct
    /// reads; computed keys become explicit indexed expressions. Unsupported or deeply nested
    /// chains return `None` so the caller records opaque source instead of guessing a value.
    pub(super) fn binding_at(&self, mut n: Ast<'_>, depth: usize) -> Option<m::Expr> {
        const EXPRESSION_DEPTH_LIMIT: usize = 24;
        if depth >= EXPRESSION_DEPTH_LIMIT {
            return None;
        }
        enum Segment<'a> {
            Static(String, bool),
            Key(Ast<'a>, bool),
        }
        let mut segments = Vec::new();
        while matches!(n.kind(), "member_expression" | "subscript_expression") {
            if segments.len() >= EXPRESSION_DEPTH_LIMIT {
                return None;
            }
            let optional = field(n, "optional_chain").is_some();
            if n.kind() == "member_expression" {
                segments.push(Segment::Static(
                    self.file.name(n, "property")?.into(),
                    optional,
                ));
            } else {
                let index = field(n, "index")?;
                let static_key = literal(self.file, index).and_then(|value| match value {
                    serde_json::Value::String(value) => Some(value),
                    serde_json::Value::Number(value) => Some(value.to_string()),
                    _ => None,
                });
                if let Some(key) = static_key.filter(|key| !key.is_empty()) {
                    segments.push(Segment::Static(key, optional));
                } else {
                    segments.push(Segment::Key(index, optional));
                }
            }
            n = field(n, "object")?;
        }
        segments.reverse();
        let mut expr = if self.class_render && n.kind() == "this" {
            if matches!(segments.first(), Some(Segment::Static(name, _)) if name == "state") {
                let slot = self
                    .slots
                    .iter()
                    .find(|slot| slot.name == "state" && slot.kind == m::SlotKind::Local)?;
                let Some(m::Expr::Literal { value }) = slot.initial.as_ref() else {
                    return None;
                };
                if matches!(segments.first(), Some(Segment::Static(_, true))) {
                    return None;
                }
                let mut keys = Vec::new();
                for segment in segments.iter().skip(1) {
                    match segment {
                        Segment::Static(key, false) => keys.push(key.as_str()),
                        _ => return None,
                    }
                }
                let path = crate::class_initial_state::field_path(value, &keys)?;
                let slot_id = slot.id.clone();
                segments.clear();
                m::Expr::Slot {
                    slot: slot_id,
                    path,
                }
            } else {
                if !matches!(segments.first(), Some(Segment::Static(props, _)) if props == "props")
                {
                    return None;
                }
                let Some(Segment::Static(name, _)) = segments.get(1) else {
                    return None;
                };
                let slot = self.slots.iter().find(|s| &s.name == name)?;
                segments.drain(..2);
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                }
            }
        } else if matches!(n.kind(), "identifier" | "shorthand_property_identifier") {
            let name = self.file.text(n);
            if Some(name) == self.props_object {
                let Some(Segment::Static(first, _)) = segments.first() else {
                    return None;
                };
                let slot = self.slots.iter().find(|s| &s.name == first)?;
                segments.drain(..1);
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                }
            } else if self.bindings.iter().rev().any(|scope| scope.contains(name)) {
                m::Expr::Binding {
                    name: name.into(),
                    path: vec![],
                }
            } else if let Some((_, list, path)) =
                self.items.iter().rev().find(|(item, ..)| item == name)
            {
                m::Expr::Item {
                    list: list.clone(),
                    path: path.clone(),
                }
            } else if self.class_render {
                return None;
            } else if let Some(destructured) = self.destructured_local_read(n, name) {
                destructured?
            } else {
                let slot = if let Some(slot) = self.slots.iter().find(|s| s.name == name) {
                    slot
                } else {
                    let rest = self.slots.iter().find(|s| {
                        s.kind == m::SlotKind::Prop && s.name.strip_prefix("...") == Some(name)
                    })?;
                    match segments.first() {
                        None => rest,
                        Some(Segment::Static(key, _)) if key == "children" => {
                            if let Some(child) = self
                                .slots
                                .iter()
                                .find(|s| s.name == "children" && s.location == rest.location)
                            {
                                segments.remove(0);
                                child
                            } else {
                                rest
                            }
                        }
                        Some(_) => rest,
                    }
                };
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                }
            }
        } else {
            return None;
        };
        for segment in segments {
            match segment {
                Segment::Static(key, true) => {
                    expr = m::Expr::OptionalIndex {
                        object: Box::new(expr),
                        key: Box::new(m::Expr::Literal { value: key.into() }),
                    }
                }
                Segment::Static(key, false) => expr = Self::append_static_key(expr, key),
                Segment::Key(key_node, optional) => {
                    let key = self.structured_operand_at(key_node, depth + 1)?;
                    expr = if optional {
                        m::Expr::OptionalIndex {
                            object: Box::new(expr),
                            key: Box::new(key),
                        }
                    } else {
                        m::Expr::Index {
                            object: Box::new(expr),
                            key: Box::new(key),
                        }
                    };
                }
            }
        }
        Some(expr)
    }

    pub(super) fn named_read(&self, name: &str) -> Option<m::Expr> {
        if self.bindings.iter().rev().any(|scope| scope.contains(name)) {
            Some(m::Expr::Binding {
                name: name.into(),
                path: vec![],
            })
        } else if let Some((_, list, path)) =
            self.items.iter().rev().find(|(item, ..)| item == name)
        {
            Some(m::Expr::Item {
                list: list.clone(),
                path: path.clone(),
            })
        } else {
            let slot = self.slots.iter().find(|slot| slot.name == name)?;
            Some(m::Expr::Slot {
                slot: slot.id.clone(),
                path: vec![],
            })
        }
    }
    /// Resolve a template literal built from constant destructuring of a callback argument.
    pub(super) fn local_template_parts(&self, usage: Ast<'_>) -> Option<Vec<m::Expr>> {
        if usage.kind() != "identifier" {
            return None;
        }
        let mut scope = usage.parent()?;
        while scope.kind() != "statement_block" {
            if matches!(scope.kind(), "arrow_function" | "function_expression") {
                return None;
            }
            scope = scope.parent()?;
        }
        let mut reads = BTreeMap::new();
        for statement in children(scope)
            .into_iter()
            .take_while(|s| s.end_byte() <= usage.start_byte())
        {
            if statement.kind() != "lexical_declaration"
                || self.file.name(statement, "kind") != Some("const")
            {
                continue;
            }
            for declaration in children(statement) {
                let pattern = field(declaration, "name")?;
                let value = field(declaration, "value")?;
                if pattern.kind() == "object_pattern" {
                    if let Some(base) = self.binding(value) {
                        for key in children(pattern)
                            .into_iter()
                            .filter(|n| n.kind() == "shorthand_property_identifier_pattern")
                        {
                            let key = self.file.text(key);
                            reads.insert(key, Self::append_static_key(base.clone(), key.into()));
                        }
                    }
                } else if self.file.text(pattern) == self.file.text(usage)
                    && value.kind() == "template_string"
                {
                    return children(value)
                        .into_iter()
                        .map(|part| match part.kind() {
                            "string_fragment" => Some(m::Expr::Literal {
                                value: self.file.text(part).into(),
                            }),
                            "template_substitution" => {
                                reads.get(self.file.text(first(part)?)).cloned()
                            }
                            _ => None,
                        })
                        .collect();
                }
            }
        }
        None
    }

    pub(super) fn table_chain(&self, n: Ast<'_>) -> Option<m::Expr> {
        let text = self.file.text(n).trim();
        if self.table_template
            && n.kind() == "call_expression"
            && let Some(function) = field(n, "function")
            && self.file.name(function, "property") == Some("getValue")
            && let Some(receiver) = field(function, "object")
            && let Some(m::Expr::Binding { name, .. }) = self.named_read(self.file.text(receiver))
            && let Some(arguments) = field(n, "arguments")
            && let [key] = children(arguments).as_slice()
            && let Some(serde_json::Value::String(key)) = literal(self.file, *key)
        {
            return Some(m::Expr::Binding {
                name,
                path: vec!["values".into(), key],
            });
        }
        let rules = [
            (
                ".getRowModel().rows.length",
                &["rowModel", "rows", "length"][..],
            ),
            (
                ".getRowModel().rows?.length",
                &["rowModel", "rows", "length"][..],
            ),
            (
                ".getState().pagination.pageIndex",
                &["state", "pagination", "pageIndex"][..],
            ),
            (".getRowModel().rows", &["rowModel", "rows"][..]),
            (".getCanSort()", &["canSort"][..]),
            (".getVisibleLeafColumns()", &["visibleColumns"][..]),
            (".getHeaderGroups()", &["headerGroups"][..]),
            (".getVisibleCells()", &["visibleCells"][..]),
            (".getPageCount()", &["pageCount"][..]),
            (".getCanPreviousPage()", &["canPreviousPage"][..]),
            (".getCanNextPage()", &["canNextPage"][..]),
        ];
        for (suffix, path) in rules {
            let Some(base) = text.strip_suffix(suffix).map(str::trim) else {
                continue;
            };
            if !base
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
            {
                continue;
            }
            let mut expr = self.named_read(base)?;
            for key in path {
                expr = Self::append_static_key(expr, (*key).into());
            }
            return Some(expr);
        }
        None
    }

    /// Immutable values declared earlier in one statement block are local evidence, not
    /// runtime inputs. Compile them in source order so a later initializer can use the same
    /// bounded pure mechanism as a direct expression; unsupported initializers simply have
    /// no entry and therefore keep every dependent use opaque.
    fn const_local_expressions(
        &self,
        block: Ast<'_>,
        before: usize,
        depth: usize,
    ) -> BTreeMap<String, m::Expr> {
        let mut out = BTreeMap::new();
        if depth >= 8 {
            return out;
        }
        let mut declarators = Vec::new();
        for statement in children(block) {
            if statement.start_byte() >= before {
                break;
            }
            if !matches!(
                statement.kind(),
                "lexical_declaration" | "variable_declaration"
            ) || !statement
                .child(0)
                .is_some_and(|token| token.kind() == "const")
            {
                continue;
            }
            for declarator in children(statement) {
                if declarator.kind() == "variable_declarator" && declarator.start_byte() < before {
                    declarators.push(declarator);
                }
            }
        }
        declarators.sort_by_key(|declarator| declarator.start_byte());
        for declarator in declarators {
            let Some(pattern) = field(declarator, "name") else {
                continue;
            };
            if pattern.kind() != "identifier" {
                continue;
            }
            let name = self.file.text(pattern).to_owned();
            if crate::local_is_mutated(self.file, block, &name) {
                out.remove(&name);
                continue;
            }
            let Some(value) = field(declarator, "value").map(unwrap_expr) else {
                out.remove(&name);
                continue;
            };
            if mentions_identifier(self.file, value, &name) {
                out.remove(&name);
                continue;
            }
            if let Some(expr) = self
                .pure_expression_with_locals(value, &out)
                .filter(|expr| self.inlined_reads_in_scope(expr))
            {
                out.insert(name, expr);
            } else {
                out.remove(&name);
            }
        }
        out
    }
}
