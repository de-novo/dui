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

const EXPRESSION_DEPTH_LIMIT: usize = 24;

/// One property access in a member/subscript chain.
struct Segment<'t> {
    key: SegmentKey<'t>,
    optional: bool,
}

enum SegmentKey<'t> {
    Static(String),
    Computed(Ast<'t>),
}

impl Segment<'_> {
    fn static_key(&self) -> Option<&str> {
        match &self.key {
            SegmentKey::Static(key) => Some(key),
            SegmentKey::Computed(_) => None,
        }
    }
}

/// One declarator of a `const`, `let` or `var` statement.
struct Declaration<'t> {
    block: Ast<'t>,
    statement: Ast<'t>,
    declarator: Ast<'t>,
    pattern: Ast<'t>,
}

impl Declaration<'_> {
    fn is_const_before(&self, usage: Ast<'_>) -> bool {
        is_const(self.statement) && self.statement.end_byte() <= usage.start_byte()
    }
}

fn is_const(statement: Ast<'_>) -> bool {
    statement
        .child(0)
        .is_some_and(|token| token.kind() == "const")
}

/// The declarations directly in a statement block, in source order.
fn declarations(block: Ast<'_>) -> Vec<Declaration<'_>> {
    children(block)
        .into_iter()
        .filter(|statement| {
            matches!(
                statement.kind(),
                "lexical_declaration" | "variable_declaration"
            )
        })
        .flat_map(|statement| {
            children(statement)
                .into_iter()
                .filter(|declarator| declarator.kind() == "variable_declarator")
                .filter_map(move |declarator| {
                    Some(Declaration {
                        block,
                        statement,
                        declarator,
                        pattern: field(declarator, "name")?,
                    })
                })
        })
        .collect()
}

fn slot_read(slot: &m::Slot) -> m::Expr {
    m::Expr::Slot {
        slot: slot.id.clone(),
        path: vec![],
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
        self.enclosing_blocks(usage, name)
            .into_iter()
            .flat_map(declarations)
            .filter(|local| pattern_binds_name(self.file, local.pattern, name))
            .find_map(|local| match local.pattern.kind() {
                "identifier" => self.plain_local_read(&local, usage, name),
                "object_pattern" => self.object_pattern_read(&local, usage, name),
                // Array destructuring is the hook slot's own binding shape
                // (`const [narrow] = useState(...)`), so it is not a destructive
                // object-property read and must fall through to ordinary slot resolution.
                _ => None,
            })
    }

    /// The statement blocks around `usage`, innermost first, up to a function whose parameters
    /// bind `name`.
    fn enclosing_blocks<'t>(&self, usage: Ast<'t>, name: &str) -> Vec<Ast<'t>> {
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
        blocks
    }

    /// The slot that `name` introduces at `node`.
    fn slot_introduced_at(&self, node: Ast<'_>, name: &str) -> Option<&m::Slot> {
        self.slots.iter().find(|slot| {
            slot.name == name
                && slot.location.file == self.file.path
                && slot.location.start as usize == node.start_byte()
        })
    }

    /// A prior immutable local shadows a prop or external input of the same name. When its
    /// initializer is inside the structured or bounded-pure subset, inline that exact value
    /// instead of falling back to the shadowed slot. Mutable or unsupported bindings stay opaque,
    /// except hook-owned slots which keep their ordinary slot meaning.
    fn plain_local_read(
        &self,
        local: &Declaration<'_>,
        usage: Ast<'_>,
        name: &str,
    ) -> Option<Option<m::Expr>> {
        if local.is_const_before(usage)
            && !crate::local_is_mutated(self.file, local.block, name)
            && let Some(value) = field(local.declarator, "value").map(unwrap_expr)
            && !mentions_identifier(self.file, value, name)
            && let Some(expr) = self
                .structured_operand_at(value, 0)
                .or_else(|| {
                    let locals =
                        self.const_local_expressions(local.block, local.declarator.start_byte(), 0);
                    self.pure_expression_with_locals(value, &locals)
                })
                .filter(|expr| self.inlined_reads_in_scope(expr))
        {
            return Some(Some(expr));
        }
        match self.slot_introduced_at(local.pattern, name) {
            Some(_) => None,
            None => Some(None),
        }
    }

    fn object_pattern_read(
        &self,
        local: &Declaration<'_>,
        usage: Ast<'_>,
        name: &str,
    ) -> Option<Option<m::Expr>> {
        if !local.is_const_before(usage) {
            return Some(None);
        }
        let Some((key, binding)) = self.destructured_key(local.pattern, name) else {
            return Some(None);
        };
        if self
            .slot_introduced_at(binding, name)
            .is_some_and(|slot| !matches!(slot.initial, Some(m::Expr::Slot { .. })))
        {
            return None;
        }
        Some(key.and_then(|key| {
            let value = field(local.declarator, "value")?;
            let base = self.binding(value).or_else(|| {
                self.structured_operand_at(unwrap_expr(value), 0)
                    .or_else(|| self.pure_expression(unwrap_expr(value)))
                    .filter(|expr| self.inlined_reads_in_scope(expr))
            })?;
            Some(Self::append_static_key(base, key))
        }))
    }

    /// The key an object pattern reads into `name` and the node that introduces the name. The key
    /// is `None` when the read is not a plain property read, because the property has a default or
    /// a computed key. A nested pattern and a rest element introduce no such name.
    fn destructured_key<'t>(
        &self,
        pattern: Ast<'t>,
        name: &str,
    ) -> Option<(Option<String>, Ast<'t>)> {
        let introduces = |node: &Ast<'_>| {
            matches!(
                node.kind(),
                "identifier" | "shorthand_property_identifier_pattern"
            ) && self.file.text(*node) == name
        };
        children(pattern)
            .into_iter()
            .find_map(|binding| match binding.kind() {
                "shorthand_property_identifier_pattern" => {
                    introduces(&binding).then(|| (Some(name.to_owned()), binding))
                }
                "object_assignment_pattern" => field(binding, "left")
                    .filter(introduces)
                    .map(|left| (None, left)),
                "pair_pattern" => {
                    let value = field(binding, "value")?;
                    if value.kind() == "assignment_pattern" {
                        return field(value, "left")
                            .filter(introduces)
                            .map(|left| (None, left));
                    }
                    introduces(&value).then(|| {
                        let key = field(binding, "key").and_then(|key| object_key(self.file, key));
                        (key, value)
                    })
                }
                _ => None,
            })
    }

    /// Lower a bounded member/subscript chain. Static properties remain field paths on direct
    /// reads; computed keys become explicit indexed expressions. Unsupported or deeply nested
    /// chains return `None` so the caller records opaque source instead of guessing a value.
    pub(super) fn binding_at(&self, n: Ast<'_>, depth: usize) -> Option<m::Expr> {
        if depth >= EXPRESSION_DEPTH_LIMIT {
            return None;
        }
        let (root, segments) = self.access_chain(n)?;
        let (mut expr, used) = match root.kind() {
            "this" if self.class_render => self.this_read(&segments)?,
            "identifier" | "shorthand_property_identifier" => {
                self.identifier_read(root, &segments)?
            }
            _ => return None,
        };
        for Segment { key, optional } in segments.into_iter().skip(used) {
            let key = match key {
                SegmentKey::Static(key) if !optional => {
                    expr = Self::append_static_key(expr, key);
                    continue;
                }
                SegmentKey::Static(key) => m::Expr::Literal { value: key.into() },
                SegmentKey::Computed(key) => self.structured_operand_at(key, depth + 1)?,
            };
            let (object, key) = (Box::new(expr), Box::new(key));
            expr = if optional {
                m::Expr::OptionalIndex { object, key }
            } else {
                m::Expr::Index { object, key }
            };
        }
        Some(expr)
    }

    /// Splits `root.a[b]?.c` into its root and the segments read from it, in source order.
    fn access_chain<'t>(&self, mut n: Ast<'t>) -> Option<(Ast<'t>, Vec<Segment<'t>>)> {
        let mut segments = Vec::new();
        while matches!(n.kind(), "member_expression" | "subscript_expression") {
            if segments.len() >= EXPRESSION_DEPTH_LIMIT {
                return None;
            }
            let key = if n.kind() == "member_expression" {
                SegmentKey::Static(self.file.name(n, "property")?.into())
            } else {
                let index = field(n, "index")?;
                let static_key = literal(self.file, index).and_then(|value| match value {
                    serde_json::Value::String(value) => Some(value),
                    serde_json::Value::Number(value) => Some(value.to_string()),
                    _ => None,
                });
                static_key
                    .filter(|key| !key.is_empty())
                    .map_or(SegmentKey::Computed(index), SegmentKey::Static)
            };
            segments.push(Segment {
                key,
                optional: field(n, "optional_chain").is_some(),
            });
            n = field(n, "object")?;
        }
        segments.reverse();
        Some((n, segments))
    }

    /// `this.state.key` or `this.props.name` in a class component, with the number of segments
    /// the read takes up.
    fn this_read(&self, segments: &[Segment<'_>]) -> Option<(m::Expr, usize)> {
        let (owner, rest) = segments.split_first()?;
        if owner.static_key() == Some("state") {
            let slot = self
                .slots
                .iter()
                .find(|slot| slot.name == "state" && slot.kind == m::SlotKind::Local)?;
            let Some(m::Expr::Literal { value }) = slot.initial.as_ref() else {
                return None;
            };
            if owner.optional || rest.iter().any(|segment| segment.optional) {
                return None;
            }
            let keys = rest
                .iter()
                .map(Segment::static_key)
                .collect::<Option<Vec<_>>>()?;
            let read = m::Expr::Slot {
                slot: slot.id.clone(),
                path: crate::class_initial_state::field_path(value, &keys)?,
            };
            return Some((read, segments.len()));
        }
        if owner.static_key() != Some("props") {
            return None;
        }
        let name = rest.first()?.static_key()?;
        let slot = self.slots.iter().find(|slot| slot.name == name)?;
        Some((slot_read(slot), 2))
    }

    /// What a name stands for at its place of use, with the number of segments the read takes up.
    fn identifier_read(&self, n: Ast<'_>, segments: &[Segment<'_>]) -> Option<(m::Expr, usize)> {
        let name = self.file.text(n);
        if Some(name) == self.props_object {
            let prop = segments.first()?.static_key()?;
            let slot = self.slots.iter().find(|slot| slot.name == prop)?;
            return Some((slot_read(slot), 1));
        }
        if let Some(read) = self.callback_local_read(name) {
            return Some((read, 0));
        }
        if self.class_render {
            return None;
        }
        if let Some(destructured) = self.destructured_local_read(n, name) {
            return Some((destructured?, 0));
        }
        if let Some(slot) = self.slots.iter().find(|slot| slot.name == name) {
            return Some((slot_read(slot), 0));
        }
        let rest = self.slots.iter().find(|slot| {
            slot.kind == m::SlotKind::Prop && slot.name.strip_prefix("...") == Some(name)
        })?;
        if segments.first().and_then(Segment::static_key) == Some("children")
            && let Some(children) = self
                .slots
                .iter()
                .find(|slot| slot.name == "children" && slot.location == rest.location)
        {
            return Some((slot_read(children), 1));
        }
        Some((slot_read(rest), 0))
    }

    /// A name bound by a render function or a list callback around the place of use.
    fn callback_local_read(&self, name: &str) -> Option<m::Expr> {
        if self.bindings.iter().rev().any(|scope| scope.contains(name)) {
            return Some(m::Expr::Binding {
                name: name.into(),
                path: vec![],
            });
        }
        let (_, list, path) = self.items.iter().rev().find(|(item, ..)| item == name)?;
        Some(m::Expr::Item {
            list: list.clone(),
            path: path.clone(),
        })
    }

    pub(super) fn named_read(&self, name: &str) -> Option<m::Expr> {
        self.callback_local_read(name).or_else(|| {
            self.slots
                .iter()
                .find(|slot| slot.name == name)
                .map(slot_read)
        })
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
        let earlier = declarations(block).into_iter().filter(|local| {
            is_const(local.statement)
                && local.declarator.start_byte() < before
                && local.pattern.kind() == "identifier"
        });
        for Declaration {
            declarator,
            pattern,
            ..
        } in earlier
        {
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
