//! The names one entry file gives to a library's bootstrap functions.

use super::specs::BootstrapSpec;
use crate::syntax::{File, children, field, first, unwrap_expr};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

#[derive(Default)]
pub(super) struct BootstrapBindings {
    pub(super) namespaces: BTreeMap<String, &'static BootstrapSpec>,
    pub(super) direct_fns: BTreeMap<String, (&'static BootstrapSpec, String)>,
}

fn unquote_js_string(raw: &str) -> Option<&str> {
    raw.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
}

pub(super) fn require_lib(file: &File, node: Ast<'_>) -> Option<&'static BootstrapSpec> {
    let node = unwrap_expr(node);
    if node.kind() != "call_expression" {
        return None;
    }
    let callee = field(node, "function")?;
    if callee.kind() != "identifier" || file.text(callee) != "require" {
        return None;
    }
    let arg = field(node, "arguments").and_then(first)?;
    if arg.kind() != "string" {
        return None;
    }
    let spec = unquote_js_string(file.text(arg))?;
    BootstrapSpec::from_module(spec)
}

fn collect_object_pattern_bindings(
    file: &File,
    pattern: Ast<'_>,
    lib: &'static BootstrapSpec,
    bindings: &mut BootstrapBindings,
) {
    for prop in children(pattern) {
        match prop.kind() {
            "shorthand_property_identifier_pattern" => {
                let name = file.text(prop);
                if lib.min_mount_args(name).is_some() {
                    bindings
                        .direct_fns
                        .insert(name.to_owned(), (lib, name.to_owned()));
                }
            }
            "pair_pattern" => {
                let Some(key) = field(prop, "key") else {
                    continue;
                };
                let Some(value) = field(prop, "value") else {
                    continue;
                };
                let exported = file.text(key);
                if value.kind() == "identifier" && lib.min_mount_args(exported).is_some() {
                    bindings
                        .direct_fns
                        .insert(file.text(value).to_owned(), (lib, exported.to_owned()));
                }
            }
            _ => {}
        }
    }
}

pub(super) fn collect_bindings(file: &File) -> BootstrapBindings {
    let mut bindings = BootstrapBindings::default();
    let mut ambient_globals: BTreeMap<String, &'static BootstrapSpec> = BTreeMap::new();
    let mut local_top_level_globals: BTreeSet<String> = BTreeSet::new();

    for stmt in children(file.tree.root_node()) {
        match stmt.kind() {
            "import_statement" => {
                if stmt
                    .children(&mut stmt.walk())
                    .any(|child| child.kind() == "type")
                {
                    continue;
                }
                if let Some(req_clause) = children(stmt)
                    .into_iter()
                    .find(|child| child.kind() == "import_require_clause")
                {
                    let mut alias: Option<&str> = None;
                    let mut source: Option<&str> = None;
                    for child in children(req_clause) {
                        match child.kind() {
                            "identifier" => alias = Some(file.text(child)),
                            "string" => source = unquote_js_string(file.text(child)),
                            _ => {}
                        }
                    }
                    if let (Some(alias), Some(spec)) = (alias, source)
                        && let Some(lib) = BootstrapSpec::from_module(spec)
                    {
                        bindings.namespaces.insert(alias.to_owned(), lib);
                    }
                    continue;
                }
                let Some(source) = field(stmt, "source") else {
                    continue;
                };
                let Some(spec) = unquote_js_string(file.text(source)) else {
                    continue;
                };
                let Some(lib) = BootstrapSpec::from_module(spec) else {
                    continue;
                };
                for clause in children(stmt)
                    .into_iter()
                    .filter(|child| child.kind() == "import_clause")
                    .flat_map(children)
                {
                    match clause.kind() {
                        "identifier" => {
                            bindings
                                .namespaces
                                .insert(file.text(clause).to_owned(), lib);
                        }
                        "namespace_import" => {
                            if let Some(alias) = first(clause) {
                                bindings.namespaces.insert(file.text(alias).to_owned(), lib);
                            }
                        }
                        "named_imports" => {
                            for spec_node in children(clause) {
                                if spec_node.kind() != "import_specifier"
                                    || spec_node
                                        .children(&mut spec_node.walk())
                                        .any(|child| child.kind() == "type")
                                {
                                    continue;
                                }
                                let Some(exported) = file.name(spec_node, "name") else {
                                    continue;
                                };
                                if lib.min_mount_args(exported).is_none() {
                                    continue;
                                }
                                let local = file.name(spec_node, "alias").unwrap_or(exported);
                                bindings
                                    .direct_fns
                                    .insert(local.to_owned(), (lib, exported.to_owned()));
                            }
                        }
                        _ => {}
                    }
                }
            }
            "lexical_declaration" | "variable_declaration" => {
                for decl in children(stmt)
                    .into_iter()
                    .filter(|child| child.kind() == "variable_declarator")
                {
                    let Some(name_node) = field(decl, "name") else {
                        continue;
                    };
                    let Some(value_node) = field(decl, "value") else {
                        continue;
                    };
                    let resolved_lib = require_lib(file, value_node).or_else(|| {
                        let unwrapped = unwrap_expr(value_node);
                        if unwrapped.kind() == "identifier" {
                            bindings.namespaces.get(file.text(unwrapped)).copied()
                        } else {
                            None
                        }
                    });
                    if let Some(lib) = resolved_lib {
                        match name_node.kind() {
                            "identifier" => {
                                bindings
                                    .namespaces
                                    .insert(file.text(name_node).to_owned(), lib);
                            }
                            "object_pattern" => {
                                collect_object_pattern_bindings(
                                    file,
                                    name_node,
                                    lib,
                                    &mut bindings,
                                );
                            }
                            _ => {}
                        }
                    } else if name_node.kind() == "identifier"
                        && BootstrapSpec::from_ambient_global(file.text(name_node)).is_some()
                    {
                        local_top_level_globals.insert(file.text(name_node).to_owned());
                    }
                }
            }
            "function_declaration" | "class_declaration" => {
                if let Some(name) = file.name(stmt, "name")
                    && BootstrapSpec::from_ambient_global(name).is_some()
                {
                    local_top_level_globals.insert(name.to_owned());
                }
            }
            "ambient_declaration" => {
                for decl in children(stmt) {
                    if matches!(decl.kind(), "variable_declaration" | "lexical_declaration") {
                        for var in children(decl) {
                            if let Some(name) = file.name(var, "name")
                                && let Some(lib) = BootstrapSpec::from_ambient_global(name)
                            {
                                ambient_globals.insert(name.to_owned(), lib);
                            }
                        }
                    } else if matches!(decl.kind(), "internal_module" | "module")
                        && let Some(name) = file.name(decl, "name")
                        && let Some(lib) = BootstrapSpec::from_ambient_global(name)
                    {
                        ambient_globals.insert(name.to_owned(), lib);
                    }
                }
            }
            _ => {}
        }
    }

    for (name, lib) in ambient_globals {
        if !local_top_level_globals.contains(&name) && !bindings.namespaces.contains_key(&name) {
            bindings.namespaces.insert(name, lib);
        }
    }
    bindings
}

pub(super) fn collect_pattern_identifiers(file: &File, node: Ast<'_>, out: &mut BTreeSet<String>) {
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        match cur.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                out.insert(file.text(cur).to_owned());
            }
            "pair_pattern" => {
                if let Some(val) = field(cur, "value") {
                    stack.push(val);
                }
            }
            "assignment_pattern" => {
                if let Some(left) = field(cur, "left") {
                    stack.push(left);
                }
            }
            "required_parameter" | "optional_parameter" => {
                if let Some(pattern) = field(cur, "pattern") {
                    stack.push(pattern);
                }
            }
            "rest_pattern" | "array_pattern" | "object_pattern" | "formal_parameters" => {
                stack.extend(children(cur));
            }
            _ => {}
        }
    }
}
