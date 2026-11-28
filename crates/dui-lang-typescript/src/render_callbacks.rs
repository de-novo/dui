//! Preserve UI-producing functions in named JSX props and bounded descriptor records.
use super::*;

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
            value = unwrap_expr(crate::returned(callback)?);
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
                let body = unwrap_expr(crate::returned(value)?);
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
}
