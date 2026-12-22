//! Finds the components, functions and exports a file declares.

use super::{File, children, field, first, unwrap_expr};
use std::collections::BTreeSet;
use tree_sitter::Node as Ast;

fn expression_proven_nonrenderable(file: &File, node: Ast<'_>, depth: usize) -> bool {
    if depth > 8 {
        return false;
    }
    let node = unwrap_expr(node);
    if matches!(
        node.kind(),
        "object"
            | "arrow_function"
            | "function_expression"
            | "function_declaration"
            | "class_declaration"
            | "new_expression"
    ) {
        return true;
    }
    match node.kind() {
        "identifier" => crate::jsx_locals::visible_const(file, node, file.text(node))
            .and_then(|declarator| field(declarator, "value"))
            .is_some_and(|value| expression_proven_nonrenderable(file, value, depth + 1)),
        "array" | "spread_element" => children(node)
            .into_iter()
            .any(|child| expression_proven_nonrenderable(file, child, depth + 1)),
        "ternary_expression" => {
            field(node, "consequence").is_some_and(|consequence| {
                expression_proven_nonrenderable(file, consequence, depth + 1)
            }) && field(node, "alternative").is_some_and(|alternative| {
                expression_proven_nonrenderable(file, alternative, depth + 1)
            })
        }
        "sequence_expression" => children(node)
            .last()
            .is_some_and(|last| expression_proven_nonrenderable(file, *last, depth + 1)),
        _ => false,
    }
}

fn returns_prove_nonrenderable(file: &File, body: Ast<'_>) -> bool {
    let mut pending = children(body);
    let mut saw_nonrenderable = false;
    let mut all_returns_nonrenderable = true;
    while let Some(node) = pending.pop() {
        if matches!(
            node.kind(),
            "arrow_function" | "function_expression" | "function_declaration" | "class_declaration"
        ) {
            continue;
        }
        if node.kind() == "return_statement" {
            if let Some(expression) = first(node) {
                if expression_proven_nonrenderable(file, expression, 0) {
                    saw_nonrenderable = true;
                } else {
                    all_returns_nonrenderable = false;
                }
            } else {
                all_returns_nonrenderable = false;
            }
        }
        pending.extend(children(node));
    }
    saw_nonrenderable && all_returns_nonrenderable
}

fn function_is_renderable(file: &File, function: Ast<'_>) -> bool {
    let Some(body) = field(function, "body") else {
        return true;
    };
    if body.kind() == "statement_block" {
        !returns_prove_nonrenderable(file, body)
    } else {
        !expression_proven_nonrenderable(file, body, 0)
    }
}

impl File {
    pub fn declarations(&self) -> Vec<Ast<'_>> {
        children(self.tree.root_node())
            .into_iter()
            .filter_map(|n| {
                if n.kind() == "export_statement" {
                    field(n, "declaration")
                } else {
                    Some(n)
                }
            })
            .flat_map(|n| {
                if matches!(n.kind(), "lexical_declaration" | "ambient_declaration") {
                    children(n)
                } else {
                    vec![n]
                }
            })
            .collect()
    }
    fn declaration_component<'a>(&'a self, n: Ast<'a>) -> Option<Ast<'a>> {
        match n.kind() {
            "function_declaration" => Some(n),
            "class_declaration" => self.class_render(n),
            "variable_declarator" => self.component_function(field(n, "value")?, 0),
            _ => None,
        }
    }

    /// Local names bound to the module's default export without leaving this module.
    /// Re-exports are resolved by the module graph resolver; this set only makes the
    /// declaring file's own default-exported function eligible independent of casing.
    fn default_local_names(&self) -> BTreeSet<&str> {
        let mut out = BTreeSet::new();
        for statement in children(self.tree.root_node())
            .into_iter()
            .filter(|node| node.kind() == "export_statement")
        {
            let is_default = statement
                .children(&mut statement.walk())
                .any(|child| child.kind() == "default");
            if !is_default {
                continue;
            }
            if let Some(declaration) = field(statement, "declaration") {
                let declarations = if matches!(
                    declaration.kind(),
                    "ambient_declaration" | "lexical_declaration"
                ) {
                    children(declaration)
                } else {
                    vec![declaration]
                };
                out.extend(
                    declarations
                        .into_iter()
                        .filter_map(|d| self.name(d, "name")),
                );
                continue;
            }
            if field(statement, "source").is_some() {
                continue;
            }
            if let Some(clause) = children(statement)
                .into_iter()
                .find(|node| node.kind() == "export_clause")
            {
                for specifier in children(clause) {
                    if specifier.kind() != "export_specifier" {
                        continue;
                    }
                    let Some(local) = field(specifier, "name") else {
                        continue;
                    };
                    let exported = field(specifier, "alias")
                        .map(|alias| export_text(self.text(alias)))
                        .unwrap_or_else(|| export_text(self.text(local)));
                    if exported == "default" {
                        out.insert(export_text(self.text(local)));
                    }
                }
                continue;
            }
            if let Some(value) = field(statement, "value").map(unwrap_expr)
                && value.kind() == "identifier"
            {
                out.insert(self.text(value));
            }
        }
        out
    }

    /// Component-shaped declarations, regardless of casing or export visibility. Callers
    /// decide whether a declaration is eligible; this lookup must remain available for a
    /// lowercase binding proven to be a module default through a re-export chain.
    pub(crate) fn component_declaration<'a>(&'a self, name: &str) -> Option<Ast<'a>> {
        if name == crate::module_exports::DEFAULT_COMPONENT_NAME {
            for statement in children(self.tree.root_node())
                .into_iter()
                .filter(|node| node.kind() == "export_statement")
            {
                if !statement
                    .children(&mut statement.walk())
                    .any(|child| child.kind() == "default")
                    || field(statement, "source").is_some()
                {
                    continue;
                }
                let Some(value) = field(statement, "value").map(unwrap_expr) else {
                    continue;
                };
                if value.kind() == "identifier" {
                    continue;
                }
                if let Some(function) = self.component_function(value, 0) {
                    return Some(function);
                }
            }
        }
        self.declarations().into_iter().find_map(|n| {
            (self.name(n, "name") == Some(name)).then(|| self.declaration_component(n))?
        })
    }

    pub(crate) fn renderable_component_declaration<'a>(&'a self, name: &str) -> Option<Ast<'a>> {
        self.component_declaration(name)
            .filter(|function| function_is_renderable(self, *function))
    }

    pub fn functions(&self) -> Vec<(&str, Ast<'_>)> {
        let default_names = self.default_local_names();
        let mut out: Vec<(&str, Ast<'_>)> = self
            .declarations()
            .into_iter()
            .filter_map(|n| {
                let name = self.name(n, "name")?;
                let uppercase = name.starts_with(char::is_uppercase);
                let lowercase_default = !uppercase && default_names.contains(name);
                if !uppercase && !lowercase_default {
                    return None;
                }
                let f = self.declaration_component(n)?;
                if lowercase_default && !function_is_renderable(self, f) {
                    return None;
                }
                Some((name, f))
            })
            .collect();
        for statement in children(self.tree.root_node())
            .into_iter()
            .filter(|node| node.kind() == "export_statement")
        {
            if !statement
                .children(&mut statement.walk())
                .any(|child| child.kind() == "default")
                || field(statement, "source").is_some()
            {
                continue;
            }
            let Some(value) = field(statement, "value").map(unwrap_expr) else {
                continue;
            };
            if value.kind() == "identifier" {
                continue;
            }
            if let Some(function) = self.component_function(value, 0)
                && function_is_renderable(self, function)
                && !out
                    .iter()
                    .any(|(name, _)| *name == crate::module_exports::DEFAULT_COMPONENT_NAME)
            {
                out.push((crate::module_exports::DEFAULT_COMPONENT_NAME, function));
            }
        }
        out
    }
    /// Transparent component wrappers keep the wrapped function as the source of the declared UI.
    /// Wrapper arguments may be an inline function or a local component alias (`memo(Item)`).
    /// The wrapper itself is not executed; only a bounded set of well-known React/observer HOC
    /// names is treated as transparent, and cycles or other calls remain unsupported.
    fn component_function<'a>(&'a self, value: Ast<'a>, depth: usize) -> Option<Ast<'a>> {
        if depth > 8 {
            return None;
        }
        let value = unwrap_expr(value);
        if matches!(value.kind(), "arrow_function" | "function_expression") {
            return Some(value);
        }
        if value.kind() == "identifier" {
            let name = self.text(value);
            if let Some(declarator) = self.find_local_declarator(name) {
                return self.component_function(field(declarator, "value")?, depth + 1);
            }
            return self.declarations().into_iter().find(|node| {
                node.kind() == "function_declaration" && self.name(*node, "name") == Some(name)
            });
        }
        if value.kind() != "call_expression" {
            return None;
        }
        // Framework route factories keep the renderable component inside their options
        // object (`createFileRoute(...)({ component: () => ... })`). That inline function is
        // still statically declared UI, so expose it as the uppercase variable's component
        // instead of treating the factory call as an opaque wrapper.
        let mut pending = vec![value];
        while let Some(node) = pending.pop() {
            if node.kind() == "pair"
                && field(node, "key").is_some_and(|key| self.text(key) == "component")
                && let Some(component) = field(node, "value").map(unwrap_expr)
                && matches!(component.kind(), "arrow_function" | "function_expression")
            {
                return Some(component);
            }
            pending.extend(children(node));
        }
        let function = field(value, "function")?;
        let wrapper = if function.kind() == "member_expression" {
            self.name(function, "property")?
        } else {
            self.text(function)
        };
        if !matches!(wrapper, "memo" | "observer" | "forwardRef") {
            return None;
        }
        let argument = field(value, "arguments").and_then(first)?;
        self.component_function(argument, depth + 1)
    }
    fn find_local_declarator<'a>(&'a self, name: &str) -> Option<Ast<'a>> {
        let mut pending = vec![self.tree.root_node()];
        while let Some(node) = pending.pop() {
            if node.kind() == "variable_declarator"
                && field(node, "name").is_some_and(|n| self.text(n) == name)
            {
                return Some(node);
            }
            pending.extend(children(node));
        }
        None
    }
    fn class_render<'a>(&self, class: Ast<'a>) -> Option<Ast<'a>> {
        let heritage = children(class)
            .into_iter()
            .find(|n| n.kind() == "class_heritage")?;
        let base = children(heritage)
            .into_iter()
            .find(|n| n.kind() == "extends_clause")
            .and_then(|n| field(n, "value"))?;
        let (alias, component) = if base.kind() == "member_expression" {
            let receiver = self.name(base, "object")?;
            let (module, export) = self.bindings.get(receiver)?;
            if module != "react" || !matches!(export.as_str(), "*" | "default") {
                return None;
            }
            (receiver, self.name(base, "property")?)
        } else {
            let name = self.text(base);
            (name, self.bindings.get(name)?.1.as_str())
        };
        if self.bindings.get(alias)?.0 != "react"
            || !matches!(component, "Component" | "PureComponent")
        {
            return None;
        }
        children(field(class, "body")?).into_iter().find(|n| {
            n.kind() == "method_definition"
                && self.name(*n, "name") == Some("render")
                && !n
                    .children(&mut n.walk())
                    .any(|child| child.kind() == "static")
        })
    }
    /// Local component names exported by this module, excluding the default export.
    pub fn exported_names(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for node in children(self.tree.root_node()) {
            if node.kind() != "export_statement" {
                continue;
            }
            if node
                .children(&mut node.walk())
                .any(|c| c.kind() == "default")
            {
                continue;
            }
            if let Some(decl) = field(node, "declaration") {
                let decls = if matches!(decl.kind(), "ambient_declaration" | "lexical_declaration")
                {
                    children(decl)
                } else {
                    vec![decl]
                };
                out.extend(decls.into_iter().filter_map(|d| self.name(d, "name")));
                continue;
            }
            if field(node, "source").is_some() {
                continue;
            }
            for clause in children(node)
                .into_iter()
                .filter(|c| c.kind() == "export_clause")
            {
                for spec in children(clause) {
                    if spec.kind() == "export_specifier"
                        && let Some(local) = field(spec, "name")
                    {
                        out.push(export_text(self.text(local)));
                    }
                }
            }
        }
        out
    }
    pub fn exported(&self, name: &str) -> Option<&str> {
        children(self.tree.root_node())
            .into_iter()
            .filter(|n| n.kind() == "export_statement")
            .find_map(|n| {
                let default = n.children(&mut n.walk()).any(|c| c.kind() == "default");
                if let Some(decl) = field(n, "declaration") {
                    if default != (name == "default") {
                        return None;
                    }
                    let decls =
                        if matches!(decl.kind(), "ambient_declaration" | "lexical_declaration") {
                            children(decl)
                        } else {
                            vec![decl]
                        };
                    return decls
                        .into_iter()
                        .filter_map(|d| self.name(d, "name"))
                        .find(|s| default || *s == name);
                }
                if field(n, "source").is_some() {
                    return None;
                }
                if let Some(clause) = children(n)
                    .into_iter()
                    .find(|c| c.kind() == "export_clause")
                {
                    return children(clause).into_iter().find_map(|spec| {
                        if spec.kind() != "export_specifier" {
                            return None;
                        }
                        let local_node = field(spec, "name")?;
                        let exported = field(spec, "alias")
                            .map(|alias| export_text(self.text(alias)))
                            .unwrap_or_else(|| export_text(self.text(local_node)));
                        (exported == name).then(|| export_text(self.text(local_node)))
                    });
                }
                if default {
                    if name != "default" {
                        return None;
                    }
                    return field(n, "value")
                        .or_else(|| children(n).into_iter().find(|c| c.kind() == "identifier"))
                        .filter(|v| v.kind() == "identifier")
                        .map(|v| self.text(v));
                }
                None
            })
    }
}

fn export_text(text: &str) -> &str {
    text.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| text.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(text)
}
