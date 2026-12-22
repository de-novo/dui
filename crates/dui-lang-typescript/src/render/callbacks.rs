//! Preserve UI-producing functions in named JSX props and bounded descriptor records.
use super::{Context, enclosing_const, object_key, syntax_values::find_declarator};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

/// Only effective fields of the dictionaries referenced by this component are retained.
pub(crate) struct ReferencedFactories<'tree> {
    slots: BTreeMap<String, IndexedFactory<'tree>>,
}

type FactoryFields<'tree> = BTreeMap<String, Ast<'tree>>;

struct IndexedFactory<'tree> {
    key: m::Expr,
    arms: BTreeMap<String, FactoryFields<'tree>>,
}

impl<'tree> ReferencedFactories<'tree> {
    pub(crate) fn direct_calls(&self) -> impl Iterator<Item = Ast<'tree>> + '_ {
        self.slots
            .values()
            .flat_map(|factory| factory.arms.values())
            .flat_map(|fields| fields.values().copied())
            .map(unwrap_expr)
            .filter(|node| node.kind() == "call_expression")
    }
}

impl Context<'_> {
    pub(super) fn callback_input(&mut self, expression: Ast<'_>, id: &str) -> Option<m::Expr> {
        let mut value = unwrap_expr(expression);
        if value.kind() == "identifier" {
            value = enclosing_const(self.file, value, self.file.text(value))?;
        }
        if value.kind() == "call_expression" {
            let callee = field(value, "function")?;
            let binding = self.file.bindings.get(self.file.text(callee))?;
            if binding.0 != "react" || binding.1 != "useMemo" {
                return None;
            }
            let callback = first(field(value, "arguments")?)?;
            if !matches!(callback.kind(), "arrow_function" | "function_expression") {
                return None;
            }
            value = unwrap_expr(crate::symbols::returned(callback)?);
        }
        let (expression, contains_callback) = self.callback_value(value, id, 0)?;
        contains_callback.then_some(expression)
    }

    fn callback_value(
        &mut self,
        value: Ast<'_>,
        id: &str,
        depth: usize,
    ) -> Option<(m::Expr, bool)> {
        if depth >= 12 {
            return None;
        }
        let value = unwrap_expr(value);
        match value.kind() {
            "arrow_function" | "function_expression" => {
                let body = unwrap_expr(crate::symbols::returned(value)?);
                if !matches!(body.kind(), "jsx_element" | "jsx_self_closing_element") {
                    return None;
                }
                let node = self.render_function(value, id.into());
                matches!(node, m::Node::RenderFunction(_)).then(|| {
                    (
                        m::Expr::Template {
                            node: Box::new(node),
                        },
                        true,
                    )
                })
            }
            "array" | "object" => {
                let mut found = false;
                let mut items = Vec::new();
                let mut properties = BTreeMap::new();
                for (i, child) in children(value)
                    .into_iter()
                    .filter(|c| c.kind() != "comment")
                    .enumerate()
                {
                    let (key, operand) = match (value.kind(), child.kind()) {
                        ("array", "spread_element") => return None,
                        ("array", _) => (None, child),
                        ("object", "pair") => (
                            Some(object_key(self.file, field(child, "key")?)?),
                            field(child, "value")?,
                        ),
                        ("object", "shorthand_property_identifier") => {
                            (Some(self.file.text(child).to_owned()), child)
                        }
                        _ => return None,
                    };
                    let nested = self.callback_value(operand, &format!("{id}.{i}"), depth + 1);
                    let (expr, nested_callback) =
                        nested.unwrap_or_else(|| (self.expr(operand), false));
                    found |= nested_callback;
                    if let Some(key) = key {
                        properties.insert(key, expr);
                    } else {
                        items.push(expr);
                    }
                }
                Some((
                    {
                        if value.kind() == "array" {
                            m::Expr::Array { items }
                        } else {
                            m::Expr::Object { properties }
                        }
                    },
                    found,
                ))
            }
            _ => None,
        }
    }
}

impl Context<'_> {
    /// Data-only projections use the same binding environment as JSX callbacks.
    /// Lower only a single parameter and expression body, never statements or handlers.
    fn collection_expression(&mut self, node: Ast<'_>, depth: usize) -> Option<m::Expr> {
        if depth > 12 {
            return None;
        }
        let n = unwrap_expr(node);
        let next = depth + 1;
        if n.kind() == "non_null_expression" {
            return self.collection_expression(first(n)?, next);
        }
        if n.kind() == "array" || n.kind() == "object" {
            if n.kind() == "array" {
                let items = children(n)
                    .into_iter()
                    .filter(|c| c.kind() != "comment")
                    .map(|c| self.collection_expression(c, next))
                    .collect::<Option<Vec<_>>>()?;
                return Some(m::Expr::Array { items });
            }
            let mut properties = BTreeMap::new();
            for pair in children(n).into_iter().filter(|c| c.kind() != "comment") {
                let (key, val) = if pair.kind() == "pair" {
                    (
                        object_key(self.file, field(pair, "key")?)?,
                        field(pair, "value")?,
                    )
                } else if pair.kind() == "shorthand_property_identifier" {
                    (self.file.text(pair).into(), pair)
                } else {
                    return None;
                };
                properties.insert(key, self.collection_expression(val, next)?);
            }
            return Some(m::Expr::Object { properties });
        }
        if n.kind() == "new_expression"
            && self.file.name(n, "constructor") == Some("Map")
            && !self.shadowed_builtin("Map", n)
        {
            let args = children(field(n, "arguments")?);
            let [entries] = args.as_slice() else {
                return None;
            };
            return Some(m::Expr::Entries {
                source: Box::new(self.collection_expression(*entries, next)?),
            });
        }
        if n.kind() == "call_expression" {
            let fun = field(n, "function")?;
            let args = children(field(n, "arguments")?);
            if self
                .file
                .bindings
                .get(self.file.text(fun))
                .is_some_and(|(m, k)| m == "react" && k == "useMemo")
            {
                let callback = *args.first()?;
                if !self.parameter_nodes(callback).is_empty() || callback.kind() != "arrow_function"
                {
                    return None;
                }
                let body = field(callback, "body")?;
                if body.kind() == "statement_block" {
                    return None;
                }
                return self.collection_expression(body, next);
            }
            if fun.kind() == "member_expression" {
                let object = field(fun, "object")?;
                let method = self.file.name(fun, "property")?;
                match (method, args.as_slice()) {
                    ("map", [callback]) if callback.kind() == "arrow_function" => {
                        let params = self.parameter_nodes(*callback);
                        let [param] = params.as_slice() else {
                            return None;
                        };
                        let m::BindingPattern::Identifier { name: parameter } =
                            self.binding_pattern(*param)?
                        else {
                            return None;
                        };
                        let body = field(*callback, "body")?;
                        if body.kind() == "statement_block" {
                            return None;
                        }
                        let source = Box::new(self.collection_expression(object, next)?);
                        self.bindings
                            .push(std::collections::BTreeSet::from([parameter.clone()]));
                        let body = self.collection_expression(body, next);
                        self.bindings.pop();
                        return Some(m::Expr::Project {
                            source,
                            parameter,
                            body: Box::new(body?),
                        });
                    }
                    ("fromEntries", [entries])
                        if self.file.text(object) == "Object"
                            && !self.shadowed_builtin("Object", n) =>
                    {
                        return Some(m::Expr::Entries {
                            source: Box::new(self.collection_expression(*entries, next)?),
                        });
                    }
                    ("get", [key]) if object.kind() == "identifier" => {
                        let declaration = enclosing_const(self.file, n, self.file.text(object))
                            .or_else(|| {
                                let slot = self
                                    .slots
                                    .iter()
                                    .find(|slot| slot.name == self.file.text(object))?;
                                if self.bindings.iter().any(|layer| layer.contains(&slot.name)) {
                                    return None;
                                }
                                let root = self.file.tree.root_node();
                                let declarator = root.descendant_for_byte_range(
                                    slot.location.start as usize,
                                    slot.location.end as usize,
                                )?;
                                let mut candidate = Some(declarator);
                                while let Some(node) = candidate {
                                    if node.kind() == "variable_declarator" {
                                        return field(node, "value");
                                    }
                                    candidate = node.parent();
                                }
                                None
                            })?;
                        let initializer = if declaration.kind() == "call_expression" {
                            let callee = field(declaration, "function")?;
                            if !self
                                .file
                                .bindings
                                .get(self.file.text(callee))
                                .is_some_and(|(m, k)| m == "react" && k == "useMemo")
                            {
                                return None;
                            }
                            unwrap_expr(field(first(field(declaration, "arguments")?)?, "body")?)
                        } else {
                            declaration
                        };
                        if initializer.kind() == "new_expression"
                            && self.file.name(initializer, "constructor") == Some("Map")
                            && !self.shadowed_builtin("Map", initializer)
                        {
                            return Some(m::Expr::Index {
                                object: Box::new(self.binding(object)?),
                                key: Box::new(self.collection_expression(*key, next)?),
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        let value = self.expr(n);
        (!matches!(value, m::Expr::Opaque { .. })).then_some(value)
    }

    fn shadowed_builtin(&self, name: &str, n: Ast<'_>) -> bool {
        self.file.bindings.contains_key(name)
            || self.named_read(name).is_some()
            || enclosing_const(self.file, n, name).is_some()
            || find_declarator(self.file, self.file.tree.root_node(), name).is_some()
    }

    pub(crate) fn collection_initials(&mut self, root: Ast<'_>) -> BTreeMap<String, m::Expr> {
        let mut result = BTreeMap::new();
        let Some(body) = field(root, "body") else {
            return result;
        };
        for stmt in children(body)
            .into_iter()
            .filter(|s| s.kind() == "lexical_declaration")
        {
            for var in children(stmt) {
                let Some(name) = self.file.name(var, "name") else {
                    continue;
                };
                let Some(slot) = self
                    .slots
                    .iter()
                    .find(|s| s.name == name && s.initial.is_none())
                else {
                    continue;
                };
                let Some(value) = field(var, "value") else {
                    continue;
                };
                let Some(expr) = self.collection_expression(value, 0) else {
                    continue;
                };
                if matches!(expr, m::Expr::Project { .. } | m::Expr::Entries { .. }) {
                    result.insert(slot.id.clone(), expr);
                }
            }
        }
        result
    }

    /// Lower `const base = defaults[kind]()` when `defaults` is a same-file module
    /// const of zero-argument factories. A present field is kept even when its
    /// value stays unresolved. A missing field is omitted. A spread or computed
    /// key rejects that dictionary. A call with arguments, an async factory, a
    /// `let` dictionary, or a key that is not a slot or a string literal stays
    /// external.
    pub(crate) fn referenced_factories<'tree>(
        file: &'tree File,
        root: Ast<'tree>,
        slots: &[m::Slot],
    ) -> ReferencedFactories<'tree> {
        let mut result = ReferencedFactories {
            slots: BTreeMap::new(),
        };
        let Some(body) = field(root, "body") else {
            return result;
        };
        for stmt in children(body)
            .into_iter()
            .filter(|statement| statement.kind() == "lexical_declaration")
        {
            if stmt.child(0).is_none_or(|token| token.kind() != "const") {
                continue;
            }
            for var in children(stmt) {
                let Some(name) = file.name(var, "name") else {
                    continue;
                };
                let Some(slot) = slots
                    .iter()
                    .find(|candidate| candidate.name == name && candidate.initial.is_none())
                else {
                    continue;
                };
                let Some(value) = field(var, "value") else {
                    continue;
                };
                let Some((object, index)) = factory_call(value) else {
                    continue;
                };
                let dict_name = file.text(object);
                if slots.iter().any(|candidate| candidate.name == dict_name)
                    || file.bindings.contains_key(dict_name)
                    || enclosing_const(file, value, dict_name).is_some()
                    || body_declares(file, root, dict_name)
                {
                    continue;
                }
                let Some(dictionary) = module_const_object(file, dict_name) else {
                    continue;
                };
                let Some(key) = factory_key(file, slots, index) else {
                    continue;
                };
                if let Some(arms) = factory_arms(file, dictionary, &key) {
                    result
                        .slots
                        .insert(slot.id.clone(), IndexedFactory { key, arms });
                }
            }
        }
        result
    }

    pub(crate) fn factory_initials(
        &mut self,
        factories: ReferencedFactories<'_>,
    ) -> BTreeMap<String, m::Expr> {
        let mut initials = BTreeMap::new();
        for (slot, factory) in factories.slots {
            let mut arms = BTreeMap::new();
            for (arm, fields) in factory.arms {
                let mut properties = BTreeMap::new();
                for (name, value) in fields {
                    let field = self.factory_field(value, format!("{slot}.{arm}.{name}"));
                    properties.insert(name, field);
                }
                arms.insert(arm, m::Expr::Object { properties });
            }
            initials.insert(
                slot,
                m::Expr::Index {
                    object: Box::new(m::Expr::Object { properties: arms }),
                    key: Box::new(factory.key),
                },
            );
        }
        initials
    }

    /// A directly authored JSX prop is an element value with the caller's lexical scope.
    /// Function-local immutable JSX constants resolve to the same value, including a
    /// conditional const whose arms are JSX. Functions supplied in the same position still
    /// follow the callback path.
    pub(crate) fn jsx_prop_template(&mut self, value: Ast<'_>, id: String) -> Option<m::Expr> {
        let value = unwrap_expr(value);
        if matches!(value.kind(), "jsx_element" | "jsx_self_closing_element") {
            return self.node_value_expr(value, id);
        }
        if value.kind() != "identifier" {
            return None;
        }
        if let Some((condition, consequent, alternate)) =
            crate::jsx_locals::proven_conditional_jsx_at_use(self.file, value)
        {
            let condition = self.expr(condition);
            let arm = |renderer: &mut Self, node, suffix: &str| match node {
                Some(node) => renderer.node_value_expr(node, format!("{id}.{suffix}")),
                None => Some(m::Expr::Literal {
                    value: serde_json::Value::Null,
                }),
            };
            return Some(m::Expr::Conditional {
                condition: Box::new(condition),
                consequent: Box::new(arm(self, consequent, "then")?),
                alternate: Box::new(arm(self, alternate, "else")?),
            });
        }
        if let Some(node) = crate::jsx_locals::proven_jsx_at_use(self.file, value) {
            return self.node_value_expr(node, id);
        }
        None
    }

    fn node_value_expr(&mut self, value: Ast<'_>, id: String) -> Option<m::Expr> {
        let edge_count = self.model.edges.len();
        let screen_count = self.model.screens.len();
        let diagnostic_count = self.model.diagnostics.len();
        let rendered = self.node(value, format!("{id}.0"));
        // A prop value is not unconditional screen structure. Navigation discovered while
        // lowering it is not a proven screen edge, and discarded placeholders must not leak one.
        self.model.edges.truncate(edge_count);
        self.model.screens.truncate(screen_count);
        if matches!(rendered, m::Node::Placeholder(_)) {
            self.model.diagnostics.truncate(diagnostic_count);
            return None;
        }
        Some(m::Expr::NodeValue {
            node: Box::new(rendered),
        })
    }

    fn factory_field(&mut self, value: Ast<'_>, id: String) -> m::Expr {
        let value = unwrap_expr(value);
        if let Some(literal_value) = crate::symbols::literal(self.file, value) {
            return m::Expr::Literal {
                value: literal_value,
            };
        }
        if matches!(value.kind(), "jsx_element" | "jsx_self_closing_element")
            && self.jsx_closed(value)
        {
            let rendered = self.node(value, format!("{id}.0"));
            if !matches!(rendered, m::Node::Placeholder(_)) {
                return m::Expr::NodeValue {
                    node: Box::new(rendered),
                };
            }
        }
        if let Some(catalog) = self.message_catalog
            && let Some(message) = crate::message_namespace::resolve_message_parent(
                catalog, self.files, self.file, value, self.slots,
            )
        {
            return message;
        }
        m::Expr::Opaque {
            text: self.file.text(value).into(),
            reads: vec![],
        }
    }

    fn jsx_closed(&self, node: Ast<'_>) -> bool {
        let open = field(node, "open_tag").unwrap_or(node);
        let Some(name) = self.file.name(open, "name") else {
            return false;
        };
        if name.is_empty()
            || !name.starts_with(|character: char| character.is_ascii_lowercase())
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        {
            return false;
        }
        let mut walk = open.walk();
        for attribute in open.children_by_field_name("attribute", &mut walk) {
            if attribute.kind() != "jsx_attribute" {
                return false;
            }
            let parts = children(attribute);
            if let Some(value) = parts.get(1)
                && crate::symbols::literal(self.file, unwrap_expr(*value)).is_none()
            {
                return false;
            }
        }
        if node.kind() == "jsx_self_closing_element" {
            return true;
        }
        children(node).into_iter().all(|child| match child.kind() {
            "jsx_opening_element" | "jsx_closing_element" | "jsx_text" => true,
            "jsx_element" | "jsx_self_closing_element" => self.jsx_closed(child),
            _ => false,
        })
    }
}

fn factory_key(file: &File, slots: &[m::Slot], index: Ast<'_>) -> Option<m::Expr> {
    let index = unwrap_expr(index);
    if let Some(serde_json::Value::String(text)) = crate::symbols::literal(file, index) {
        if text.is_empty() {
            return None;
        }
        return Some(m::Expr::Literal { value: text.into() });
    }
    if matches!(index.kind(), "identifier" | "shorthand_property_identifier") {
        let name = file.text(index);
        let slot = slots.iter().find(|candidate| candidate.name == name)?;
        return Some(m::Expr::Slot {
            slot: slot.id.clone(),
            path: vec![],
        });
    }
    None
}

fn factory_arms<'tree>(
    file: &File,
    object: Ast<'tree>,
    key: &m::Expr,
) -> Option<BTreeMap<String, FactoryFields<'tree>>> {
    let selected = if let m::Expr::Literal { value } = key {
        value.as_str()
    } else {
        None
    };
    let mut arms = BTreeMap::new();
    for child in children(object) {
        if child.kind() != "pair" {
            return None;
        }
        let name = object_key(file, field(child, "key")?)?;
        if selected.is_some_and(|selected| selected != name) {
            continue;
        }
        let value = unwrap_expr(field(child, "value")?);
        if let Some(fields) =
            factory_return(value).and_then(|returned| factory_fields(file, returned))
        {
            arms.insert(name, fields);
        } else {
            // An unsupported last write also supersedes the previous factory at this key.
            arms.remove(&name);
        }
    }
    (!arms.is_empty()).then_some(arms)
}

fn factory_fields<'tree>(file: &File, object: Ast<'tree>) -> Option<FactoryFields<'tree>> {
    let mut fields = BTreeMap::new();
    for child in children(object) {
        let (name, value) = match child.kind() {
            "pair" => (
                object_key(file, field(child, "key")?)?,
                field(child, "value")?,
            ),
            "shorthand_property_identifier" => (file.text(child).to_owned(), child),
            _ => return None,
        };
        fields.insert(name, value);
    }
    Some(fields)
}

fn factory_call(value: Ast<'_>) -> Option<(Ast<'_>, Ast<'_>)> {
    let value = unwrap_expr(value);
    if value.kind() != "call_expression" || field(value, "optional_chain").is_some() {
        return None;
    }
    let arguments = field(value, "arguments")?;
    if !children(arguments).is_empty() {
        return None;
    }
    let callee = unwrap_expr(field(value, "function")?);
    if callee.kind() != "subscript_expression" || field(callee, "optional_chain").is_some() {
        return None;
    }
    let object = unwrap_expr(field(callee, "object")?);
    if object.kind() != "identifier" {
        return None;
    }
    Some((object, field(callee, "index")?))
}

fn factory_return(value: Ast<'_>) -> Option<Ast<'_>> {
    if !zero_arg_function(value) {
        return None;
    }
    let returned = unwrap_expr(crate::symbols::returned(value)?);
    (returned.kind() == "object").then_some(returned)
}

fn zero_arg_function(node: Ast<'_>) -> bool {
    if !matches!(node.kind(), "arrow_function" | "function_expression")
        || field(node, "parameter").is_some()
    {
        return false;
    }
    let mut walk = node.walk();
    if node
        .children(&mut walk)
        .any(|child| child.kind() == "async")
    {
        return false;
    }
    field(node, "parameters").is_some_and(|parameters| children(parameters).is_empty())
}

fn body_declares(file: &File, function: Ast<'_>, name: &str) -> bool {
    let Some(body) = field(function, "body") else {
        return false;
    };
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        if node.kind() == "variable_declarator" && file.name(node, "name") == Some(name) {
            return true;
        }
        pending.extend(children(node));
    }
    false
}

fn module_const_object<'a>(file: &'a File, name: &str) -> Option<Ast<'a>> {
    let mut found = None;
    for statement in children(file.tree.root_node()) {
        let declaration = if statement.kind() == "export_statement" {
            let Some(inner) = field(statement, "declaration") else {
                continue;
            };
            inner
        } else {
            statement
        };
        if declaration.kind() != "lexical_declaration" {
            continue;
        }
        if declaration
            .child(0)
            .is_none_or(|token| token.kind() != "const")
        {
            continue;
        }
        for declarator in children(declaration) {
            if file.name(declarator, "name") != Some(name) {
                continue;
            }
            if found.is_some() {
                return None;
            }
            let value = field(declarator, "value")?;
            let value = unwrap_expr(value);
            if value.kind() != "object" {
                return None;
            }
            found = Some(value);
        }
    }
    found
}
