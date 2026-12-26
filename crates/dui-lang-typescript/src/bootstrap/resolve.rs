//! Follows a mounted element to the component it shows.

use super::collect::top_level_local_functions;
use crate::module_exports;
use crate::symbols::{Files, literal, symbol};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

const MAX_JSX_RESOLVE_DEPTH: usize = 16;

const MAX_HOC_UNWRAP_DEPTH: usize = 8;

fn jsx_open_tag<'a>(node: Ast<'a>) -> Ast<'a> {
    field(node, "open_tag").unwrap_or(node)
}

fn jsx_string_attr(file: &File, open: Ast<'_>, attr_name: &str) -> Option<String> {
    for attr in children(open) {
        if attr.kind() != "jsx_attribute" {
            continue;
        }
        let mut parts = children(attr).into_iter();
        let Some(name_node) = parts.next() else {
            continue;
        };
        if file.text(name_node) != attr_name {
            continue;
        }
        let Some(value_node) = parts.next() else {
            continue;
        };
        if let Some(serde_json::Value::String(text)) = literal(file, value_node) {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}

fn unwrap_hoc_target<'a>(
    files: &'a Files,
    file: &'a File,
    export_name: &'a str,
    depth: usize,
    seen: &mut BTreeSet<(String, String)>,
) -> Option<(&'a File, &'a str)> {
    if depth >= MAX_HOC_UNWRAP_DEPTH || !seen.insert((file.path.clone(), export_name.to_owned())) {
        return None;
    }
    let expr = if export_name == module_exports::DEFAULT_COMPONENT_NAME {
        children(file.tree.root_node())
            .into_iter()
            .filter(|n| n.kind() == "export_statement")
            .find_map(|stmt| {
                let is_default = stmt
                    .children(&mut stmt.walk())
                    .any(|child| child.kind() == "default");
                (is_default && field(stmt, "source").is_none())
                    .then(|| field(stmt, "value"))
                    .flatten()
            })
    } else {
        file.declarations().into_iter().find_map(|decl| {
            (decl.kind() == "variable_declarator" && file.name(decl, "name") == Some(export_name))
                .then(|| field(decl, "value"))
                .flatten()
        })
    }?;
    let call = unwrap_expr(expr);
    if call.kind() != "call_expression" {
        return None;
    }
    let callee = field(call, "function").map(unwrap_expr)?;
    let wrapper = if callee.kind() == "member_expression" {
        file.name(callee, "property")?
    } else if callee.kind() == "identifier" {
        file.text(callee)
    } else {
        return None;
    };
    if !matches!(wrapper, "memo" | "observer" | "forwardRef") {
        return None;
    }
    let arg = field(call, "arguments").and_then(first).map(unwrap_expr)?;
    if arg.kind() != "identifier" {
        return None;
    }
    let (target, next_export) = symbol(files, file, file.text(arg))?;
    Some((target, next_export))
}

fn resolve_component_id(
    files: &Files,
    file: &File,
    model: &m::SourceModel,
    dynamic: &BTreeMap<String, (String, String)>,
    name_node: Ast<'_>,
) -> Option<String> {
    let mut resolved = match name_node.kind() {
        "identifier" => {
            let name = file.text(name_node);
            if let Some((module, export)) = dynamic.get(name) {
                let target = files.get(module)?;
                module_exports::resolve_export(files, target, export.as_str()).ok()?
            } else {
                symbol(files, file, name)?
            }
        }
        "member_expression" => {
            let obj = field(name_node, "object").map(unwrap_expr)?;
            if obj.kind() != "identifier" {
                return None;
            }
            let prop = file.name(name_node, "property")?;
            let (module, export) = file.bindings.get(file.text(obj))?;
            if export != "*" {
                return None;
            }
            let target = files.get(module)?;
            module_exports::resolve_export(files, target, prop).ok()?
        }
        _ => return None,
    };

    let mut seen = BTreeSet::new();
    for depth in 0..=MAX_HOC_UNWRAP_DEPTH {
        let id = format!("{}#{}", resolved.0.path, resolved.1);
        if model.components.iter().any(|c| c.id == id) {
            return Some(id);
        }
        let Some(next) = unwrap_hoc_target(files, resolved.0, resolved.1, depth, &mut seen) else {
            break;
        };
        resolved = next;
    }
    None
}

fn is_react_create_element(file: &File, call: Ast<'_>, shadowed: &BTreeSet<String>) -> bool {
    let Some(callee) = field(call, "function").map(unwrap_expr) else {
        return false;
    };
    match callee.kind() {
        "identifier" => {
            let name = file.text(callee);
            !shadowed.contains(name)
                && file
                    .bindings
                    .get(name)
                    .is_some_and(|(module, export)| module == "react" && export == "createElement")
        }
        "member_expression" => {
            file.name(callee, "property") == Some("createElement")
                && field(callee, "object")
                    .map(unwrap_expr)
                    .filter(|obj| obj.kind() == "identifier")
                    .is_some_and(|obj| {
                        let name = file.text(obj);
                        !shadowed.contains(name)
                            && file.bindings.get(name).is_some_and(|(module, export)| {
                                module == "react" && matches!(export.as_str(), "*" | "default")
                            })
                    })
        }
        _ => false,
    }
}

// Only unwrap a local component when its returned markup forwards the input unchanged.
fn forwards_children(files: &Files, id: &str) -> bool {
    let Some((path, name)) = id.rsplit_once('#') else {
        return false;
    };
    let Some(file) = files.get(path) else {
        return false;
    };
    let Some(&function) = top_level_local_functions(file).get(name) else {
        return false;
    };
    let Some(pattern) = field(function, "parameters")
        .and_then(first)
        .and_then(|p| field(p, "pattern"))
        .or_else(|| field(function, "parameter"))
    else {
        return false;
    };
    let mut value = match crate::symbols::returned(function) {
        Some(node) => node,
        None => return false,
    };
    while value.kind() == "jsx_element" {
        if field(jsx_open_tag(value), "name").is_some_and(|tag| !is_intrinsic_tag(file, tag)) {
            return false;
        }
        let kids = jsx_meaningful_children(file, value);
        let [child] = kids.as_slice() else {
            return false;
        };
        value = *child;
    }
    if value.kind() == "jsx_expression" {
        let Some(expr) = first(value) else {
            return false;
        };
        value = unwrap_expr(expr);
    }
    match pattern.kind() {
        "object_pattern" => {
            value.kind() == "identifier"
                && file.text(value) == "children"
                && children(pattern).iter().any(|p| {
                    p.kind() == "shorthand_property_identifier_pattern"
                        && file.text(*p) == "children"
                })
        }
        "identifier" => {
            value.kind() == "member_expression"
                && file.name(value, "object") == Some(file.text(pattern))
                && file.name(value, "property") == Some("children")
        }
        _ => false,
    }
}

fn jsx_meaningful_children<'a>(file: &File, node: Ast<'a>) -> Vec<Ast<'a>> {
    let mut out = Vec::new();
    for child in children(node) {
        match child.kind() {
            "jsx_opening_element" | "jsx_closing_element" => continue,
            "jsx_text" => {
                if !file.text(child).trim().is_empty() {
                    out.push(child);
                }
            }
            "jsx_expression" => {
                if first(child).is_some() {
                    out.push(child);
                }
            }
            _ => out.push(child),
        }
    }
    out
}

fn is_intrinsic_tag(file: &File, name_node: Ast<'_>) -> bool {
    name_node.kind() == "identifier"
        && file
            .text(name_node)
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_lowercase())
}

fn is_purely_static_markup_child(file: &File, node: Ast<'_>) -> bool {
    match node.kind() {
        "jsx_text" => true,
        "jsx_self_closing_element" => {
            field(node, "name").is_some_and(|name| is_intrinsic_tag(file, name))
        }
        "jsx_element" => {
            let open = jsx_open_tag(node);
            field(open, "name").is_some_and(|name| is_intrinsic_tag(file, name))
                && jsx_meaningful_children(file, node)
                    .into_iter()
                    .all(|child| is_purely_static_markup_child(file, child))
        }
        "jsx_fragment" => jsx_meaningful_children(file, node)
            .into_iter()
            .all(|child| is_purely_static_markup_child(file, child)),
        _ => false,
    }
}

fn inline_root_name(file: &File, jsx_node: Ast<'_>) -> String {
    let open = jsx_open_tag(jsx_node);
    if let Some(label) = jsx_string_attr(file, open, "aria-label") {
        return label;
    }
    if let Some(title) = jsx_string_attr(file, open, "title") {
        return title;
    }
    if let Some(name) = field(open, "name").map(|n| file.text(n))
        && !name.is_empty()
    {
        return name.to_owned();
    }
    "Root".to_owned()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum ResolvedTarget<'a> {
    Component(String),
    InlineJsx { node: Ast<'a>, name: String },
    TextOnly,
    Unknown(&'static str),
}

pub(super) struct ResolveCtx<'a, 'b> {
    pub(super) files: &'a Files,
    pub(super) file: &'a File,
    pub(super) model: &'b m::SourceModel,
    pub(super) dynamic: &'a BTreeMap<String, (String, String)>,
    pub(super) local_consts: &'b BTreeMap<String, Ast<'a>>,
    pub(super) shadowed: &'b BTreeSet<String>,
}

/// How an element that wraps children is read, and why it may show no single component.
struct WrapperRules {
    /// Static markup beside the children keeps the wrapper itself the root.
    static_siblings: bool,
    no_component: &'static str,
    only_text: &'static str,
    several_children: &'static str,
}

const JSX_WRAPPER: WrapperRules = WrapperRules {
    static_siblings: true,
    no_component: "mounted JSX component does not resolve to a project component",
    only_text: "mounted wrapper contains only text without a project component",
    several_children: "mounted wrapper contains multiple children without an unambiguous root component",
};

const CREATE_ELEMENT_WRAPPER: WrapperRules = WrapperRules {
    static_siblings: false,
    no_component: "createElement root does not resolve to a project component",
    only_text: "createElement wrapper contains only text without a project component",
    several_children: "createElement wrapper contains multiple children without an unambiguous root component",
};

impl<'a> ResolveCtx<'a, '_> {
    pub(super) fn resolve(
        &self,
        node: Ast<'a>,
        depth: usize,
        seen_ids: &mut BTreeSet<String>,
    ) -> ResolvedTarget<'a> {
        if depth > MAX_JSX_RESOLVE_DEPTH {
            return ResolvedTarget::Unknown("mounted root expression exceeded resolution depth");
        }
        let node = unwrap_expr(node);
        match node.kind() {
            "jsx_text" => ResolvedTarget::TextOnly,
            "arrow_function" if depth == 0 => self.resolve_thunk(node, depth, seen_ids),
            "identifier" => self.resolve_constant(node, depth, seen_ids),
            "jsx_fragment" => match jsx_meaningful_children(self.file, node).as_slice() {
                [only] => self.resolve(*only, depth + 1, seen_ids),
                [] => ResolvedTarget::Unknown("mounted JSX fragment is empty"),
                _ => {
                    ResolvedTarget::Unknown("mounted JSX fragment contains multiple root children")
                }
            },
            "jsx_self_closing_element" => self.resolve_element(node, &[], depth, seen_ids),
            "jsx_element" => {
                let children = jsx_meaningful_children(self.file, node);
                self.resolve_element(node, &children, depth, seen_ids)
            }
            "call_expression" if is_react_create_element(self.file, node, self.shadowed) => {
                self.resolve_create_element(node, depth, seen_ids)
            }
            _ => ResolvedTarget::Unknown("mounted root expression is dynamic or unsupported"),
        }
    }

    /// Solid-style `render(() => <App />, container)`.
    fn resolve_thunk(
        &self,
        thunk: Ast<'a>,
        depth: usize,
        seen_ids: &mut BTreeSet<String>,
    ) -> ResolvedTarget<'a> {
        let has_params = field(thunk, "parameter").is_some()
            || field(thunk, "parameters").is_some_and(|p| !children(p).is_empty());
        if has_params {
            return ResolvedTarget::Unknown("mounted root thunk accepts parameters");
        }
        match field(thunk, "body") {
            Some(body) if body.kind() != "statement_block" => {
                self.resolve(body, depth + 1, seen_ids)
            }
            _ => ResolvedTarget::Unknown("mounted root thunk body is not static JSX"),
        }
    }

    fn resolve_constant(
        &self,
        identifier: Ast<'a>,
        depth: usize,
        seen_ids: &mut BTreeSet<String>,
    ) -> ResolvedTarget<'a> {
        let name = self.file.text(identifier);
        let Some(&init) = self.local_consts.get(name) else {
            return ResolvedTarget::Unknown(
                "mounted root identifier does not resolve to a static JSX constant",
            );
        };
        if !seen_ids.insert(name.to_owned()) {
            return ResolvedTarget::Unknown("mounted root constant forms a cycle");
        }
        let result = self.resolve(init, depth + 1, seen_ids);
        seen_ids.remove(name);
        result
    }

    fn component_id(&self, name: Ast<'a>) -> Option<String> {
        resolve_component_id(self.files, self.file, self.model, self.dynamic, name)
    }

    fn resolve_element(
        &self,
        element: Ast<'a>,
        children: &[Ast<'a>],
        depth: usize,
        seen_ids: &mut BTreeSet<String>,
    ) -> ResolvedTarget<'a> {
        let Some(name) = field(jsx_open_tag(element), "name") else {
            return ResolvedTarget::Unknown("mounted JSX element has no tag name");
        };
        if !is_intrinsic_tag(self.file, name) {
            let component = self.component_id(name);
            return self.resolve_wrapper(component, children, &JSX_WRAPPER, depth, seen_ids);
        }
        if let [only] = children
            && let ResolvedTarget::Component(id) = self.resolve(*only, depth + 1, seen_ids)
        {
            return ResolvedTarget::Component(id);
        }
        ResolvedTarget::InlineJsx {
            node: element,
            name: inline_root_name(self.file, element),
        }
    }

    fn resolve_create_element(
        &self,
        call: Ast<'a>,
        depth: usize,
        seen_ids: &mut BTreeSet<String>,
    ) -> ResolvedTarget<'a> {
        let args = field(call, "arguments").map(children).unwrap_or_default();
        let Some(tag) = args.first().map(|tag| unwrap_expr(*tag)) else {
            return ResolvedTarget::Unknown("createElement call has no tag argument");
        };
        let component = matches!(tag.kind(), "identifier" | "member_expression")
            .then(|| self.component_id(tag))
            .flatten();
        let children = args.get(2..).unwrap_or_default();
        self.resolve_wrapper(
            component,
            children,
            &CREATE_ELEMENT_WRAPPER,
            depth,
            seen_ids,
        )
    }

    /// The root of an element that may be a component and may wrap `children`.
    fn resolve_wrapper(
        &self,
        component: Option<String>,
        children: &[Ast<'a>],
        rules: &WrapperRules,
        depth: usize,
        seen_ids: &mut BTreeSet<String>,
    ) -> ResolvedTarget<'a> {
        if let Some(id) = &component
            && !forwards_children(self.files, id)
        {
            return ResolvedTarget::Component(id.clone());
        }
        let otherwise = match children {
            [] => ResolvedTarget::Unknown(rules.no_component),
            [only] => match self.resolve(*only, depth + 1, seen_ids) {
                inline @ ResolvedTarget::InlineJsx { .. } => inline,
                ResolvedTarget::TextOnly => ResolvedTarget::Unknown(rules.only_text),
                resolved @ (ResolvedTarget::Component(_) | ResolvedTarget::Unknown(_)) => {
                    return resolved;
                }
            },
            _ if rules.static_siblings
                && children
                    .iter()
                    .all(|child| is_purely_static_markup_child(self.file, *child)) =>
            {
                ResolvedTarget::Unknown(rules.several_children)
            }
            _ => return ResolvedTarget::Unknown(rules.several_children),
        };
        component.map_or(otherwise, ResolvedTarget::Component)
    }
}
