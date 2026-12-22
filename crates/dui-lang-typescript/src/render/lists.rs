//! Renders list callbacks and the values they bind.

use super::{
    Context,
    reads::push_binding_pattern_names,
    syntax_values::{attr, object_key, tag},
};
use crate::{
    declared_types::unknown,
    syntax::{children, field, first},
};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

impl Context<'_> {
    pub(super) fn list(&mut self, n: Ast<'_>, id: String) -> m::Node {
        let source = field(n, "function").and_then(|f| field(f, "object"));
        let callback = field(n, "arguments").and_then(first);
        let Some((source, callback)) = source
            .zip(callback)
            .filter(|(_, c)| c.kind() == "arrow_function")
        else {
            return self.placeholder(n, id, "Unsupported map callback");
        };
        let first_parameter = field(callback, "parameter").or_else(|| {
            field(callback, "parameters")
                .and_then(first)
                .map(|p| self.pattern_node(p))
        });
        let Some((param, body)) = first_parameter.zip(crate::symbols::returned(callback)) else {
            return self.placeholder(n, id, "Unsupported map template");
        };
        let source = self.expr(source);
        let ty = if let m::Expr::Slot { slot, path } = &source
            && path.is_empty()
            && let Some(m::TypeRef::Array { item }) =
                self.slots.iter().find(|s| &s.id == slot).map(|s| &s.ty)
        {
            (**item).clone()
        } else {
            unknown()
        };
        let (item, bound) = self.bind_list_parameter(param, &id);
        if bound.is_empty() {
            return self.placeholder(n, id, "Unsupported map template");
        }
        for (name, path) in &bound {
            self.items.push((name.clone(), id.clone(), path.clone()));
        }
        self.item_types.insert(id.clone(), ty.clone());
        let key = attr(self.file, tag(body), "key").map(|n| self.expr(n));
        let child = self.node(body, format!("{id}.0"));
        for _ in &bound {
            self.items.pop();
        }
        self.item_types.remove(&id);
        m::Node::List(m::List {
            id,
            source,
            item,
            item_type: ty,
            key,
            children: vec![child],
            location: self.file.loc(n),
        })
    }
    /// Bind one map item parameter. Additional positional parameters (commonly the index)
    /// are outside the schema's list item binding; their uses simply remain unresolved.
    fn bind_list_parameter(
        &self,
        pattern: Ast<'_>,
        _list: &str,
    ) -> (String, Vec<(String, Vec<String>)>) {
        let mut bound = Vec::new();
        match pattern.kind() {
            "identifier" => {
                let name = self.file.text(pattern).to_owned();
                bound.push((name.clone(), Vec::new()));
                (name, bound)
            }
            "object_pattern" => {
                for child in children(pattern) {
                    match child.kind() {
                        "shorthand_property_identifier_pattern" => {
                            let name = self.file.text(child).to_owned();
                            bound.push((name.clone(), vec![name]));
                        }
                        "pair_pattern" => {
                            let Some(key) =
                                field(child, "key").and_then(|key| object_key(self.file, key))
                            else {
                                continue;
                            };
                            let value = field(child, "value").unwrap_or(child);
                            let value = if value.kind() == "assignment_pattern" {
                                field(value, "left").unwrap_or(value)
                            } else {
                                value
                            };
                            if matches!(
                                value.kind(),
                                "identifier" | "shorthand_property_identifier_pattern"
                            ) {
                                bound.push((self.file.text(value).to_owned(), vec![key]));
                            }
                        }
                        // Default initializers change the value when the item field is absent.
                        // They need a real fallback expression rather than a plain item path.
                        "object_assignment_pattern" => {}
                        _ => {}
                    }
                }
                ("item".into(), bound)
            }
            "array_pattern" => {
                for (index, child) in children(pattern).into_iter().enumerate() {
                    if child.kind() == "assignment_pattern" {
                        continue;
                    }
                    if matches!(
                        child.kind(),
                        "identifier" | "shorthand_property_identifier_pattern"
                    ) {
                        bound.push((self.file.text(child).to_owned(), vec![index.to_string()]));
                    }
                }
                ("item".into(), bound)
            }
            _ => ("item".into(), bound),
        }
    }
    pub(super) fn parameter_nodes<'a>(&self, f: Ast<'a>) -> Vec<Ast<'a>> {
        if let Some(parameter) = field(f, "parameter") {
            return vec![parameter];
        }
        field(f, "parameters")
            .map(children)
            .unwrap_or_default()
            .into_iter()
            .filter(|parameter| {
                matches!(
                    parameter.kind(),
                    "required_parameter" | "optional_parameter" | "identifier" | "object_pattern"
                )
            })
            .collect()
    }
    fn pattern_node<'a>(&self, parameter: Ast<'a>) -> Ast<'a> {
        field(parameter, "pattern")
            .or_else(|| field(parameter, "name"))
            .unwrap_or(parameter)
    }
    pub(super) fn binding_pattern(&self, parameter: Ast<'_>) -> Option<m::BindingPattern> {
        let pattern = self.pattern_node(parameter);
        if pattern.kind() == "identifier" {
            return Some(m::BindingPattern::Identifier {
                name: self.file.text(pattern).into(),
            });
        }
        if pattern.kind() != "object_pattern" {
            return None;
        }
        let mut properties = BTreeMap::new();
        for binding in children(pattern) {
            match binding.kind() {
                "shorthand_property_identifier_pattern" => {
                    let name = self.file.text(binding);
                    properties.insert(name.into(), name.into());
                }
                "pair_pattern" | "object_assignment_pattern" => {
                    let key = field(binding, "key")
                        .and_then(|key| object_key(self.file, key))
                        .or_else(|| first(binding).map(|key| self.file.text(key).to_owned()))?;
                    let value = field(binding, "value").or_else(|| field(binding, "right"))?;
                    let value = if value.kind() == "assignment_pattern" {
                        field(value, "left")?
                    } else {
                        value
                    };
                    if !matches!(
                        value.kind(),
                        "identifier" | "shorthand_property_identifier_pattern"
                    ) {
                        return None;
                    }
                    properties.insert(key, self.file.text(value).into());
                }
                _ => return None,
            }
        }
        (!properties.is_empty()).then_some(m::BindingPattern::Object {
            properties,
            rest: None,
            defaults: BTreeMap::new(),
            unsupported_defaults: Default::default(),
        })
    }
    pub(crate) fn render_function(&mut self, n: Ast<'_>, id: String) -> m::Node {
        let parameters = self.parameter_nodes(n);
        let mut patterns = Vec::new();
        for parameter in parameters {
            let Some(pattern) = self.binding_pattern(parameter) else {
                return self.placeholder(n, id, "Unsupported render function parameters");
            };
            patterns.push(pattern);
        }
        let names = patterns
            .iter()
            .flat_map(|pattern| match pattern {
                m::BindingPattern::Identifier { name } => vec![name.clone()],
                m::BindingPattern::Rest { name } => vec![name.clone()],
                m::BindingPattern::Object { properties, .. } => {
                    properties.values().cloned().collect()
                }
                m::BindingPattern::Array { items, rest } => {
                    items.iter().cloned().chain(rest.iter().cloned()).collect()
                }
                m::BindingPattern::Default { pattern, .. } => {
                    let mut names = std::collections::BTreeSet::new();
                    push_binding_pattern_names(pattern, &mut names);
                    names.into_iter().collect()
                }
            })
            .collect::<std::collections::BTreeSet<_>>();
        let Some(body) = crate::symbols::returned(n) else {
            return self.placeholder(n, id, "Unsupported render function body");
        };
        self.bindings.push(names);
        let child = self.node(body, format!("{id}.0"));
        self.bindings.pop();
        m::Node::RenderFunction(m::RenderFunction {
            id,
            parameters: patterns,
            children: vec![child],
            location: self.file.loc(n),
        })
    }
}
