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

fn is_type_only(node: Ast<'_>) -> bool {
    node.children(&mut node.walk())
        .any(|child| child.kind() == "type")
}

pub(super) fn declarators(statement: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    children(statement)
        .into_iter()
        .filter(|child| child.kind() == "variable_declarator")
}

impl BootstrapBindings {
    fn add_namespace(&mut self, name: &str, lib: &'static BootstrapSpec) {
        self.namespaces.insert(name.to_owned(), lib);
    }

    /// `import name = require("module")`.
    fn add_import_require(&mut self, file: &File, clause: Ast<'_>) {
        let mut alias = None;
        let mut source = None;
        for child in children(clause) {
            match child.kind() {
                "identifier" => alias = Some(file.text(child)),
                "string" => source = unquote_js_string(file.text(child)),
                _ => {}
            }
        }
        if let Some(alias) = alias
            && let Some(lib) = source.and_then(BootstrapSpec::from_module)
        {
            self.add_namespace(alias, lib);
        }
    }

    fn add_import(&mut self, file: &File, import: Ast<'_>) {
        if is_type_only(import) {
            return;
        }
        let parts = children(import);
        if let Some(clause) = parts
            .iter()
            .find(|child| child.kind() == "import_require_clause")
        {
            self.add_import_require(file, *clause);
            return;
        }
        let Some(lib) = field(import, "source")
            .and_then(|source| unquote_js_string(file.text(source)))
            .and_then(BootstrapSpec::from_module)
        else {
            return;
        };
        for name in parts
            .into_iter()
            .filter(|child| child.kind() == "import_clause")
            .flat_map(children)
        {
            match name.kind() {
                "identifier" => self.add_namespace(file.text(name), lib),
                "namespace_import" => {
                    if let Some(alias) = first(name) {
                        self.add_namespace(file.text(alias), lib);
                    }
                }
                "named_imports" => self.add_named_imports(file, name, lib),
                _ => {}
            }
        }
    }

    fn add_named_imports(&mut self, file: &File, names: Ast<'_>, lib: &'static BootstrapSpec) {
        for specifier in children(names) {
            if specifier.kind() == "import_specifier"
                && !is_type_only(specifier)
                && let Some(exported) = file.name(specifier, "name")
                && lib.min_mount_args(exported).is_some()
            {
                let local = file.name(specifier, "alias").unwrap_or(exported);
                self.direct_fns
                    .insert(local.to_owned(), (lib, exported.to_owned()));
            }
        }
    }

    /// Adds the names one declarator gives to a library. Returns whether it holds a library.
    fn add_declarator(&mut self, file: &File, name: Ast<'_>, value: Ast<'_>) -> bool {
        let lib = require_lib(file, value).or_else(|| {
            let value = unwrap_expr(value);
            (value.kind() == "identifier")
                .then(|| self.namespaces.get(file.text(value)).copied())
                .flatten()
        });
        let Some(lib) = lib else {
            return false;
        };
        match name.kind() {
            "identifier" => self.add_namespace(file.text(name), lib),
            "object_pattern" => collect_object_pattern_bindings(file, name, lib, self),
            _ => {}
        }
        true
    }
}

/// The library globals that `declare` statements of the file promise.
fn declared_globals(file: &File, ambient: Ast<'_>) -> Vec<(String, &'static BootstrapSpec)> {
    let mut names = Vec::new();
    for declaration in children(ambient) {
        match declaration.kind() {
            "variable_declaration" | "lexical_declaration" => names.extend(
                children(declaration)
                    .into_iter()
                    .filter_map(|variable| file.name(variable, "name")),
            ),
            "internal_module" | "module" => names.extend(file.name(declaration, "name")),
            _ => {}
        }
    }
    names
        .into_iter()
        .filter_map(|name| Some((name.to_owned(), BootstrapSpec::from_ambient_global(name)?)))
        .collect()
}

pub(super) fn collect_bindings(file: &File) -> BootstrapBindings {
    let mut bindings = BootstrapBindings::default();
    let mut globals: BTreeMap<String, &'static BootstrapSpec> = BTreeMap::new();
    let mut own_names: BTreeSet<&str> = BTreeSet::new();
    for statement in children(file.tree.root_node()) {
        match statement.kind() {
            "import_statement" => bindings.add_import(file, statement),
            "lexical_declaration" | "variable_declaration" => {
                for declarator in declarators(statement) {
                    if let Some(name) = field(declarator, "name")
                        && let Some(value) = field(declarator, "value")
                        && !bindings.add_declarator(file, name, value)
                        && name.kind() == "identifier"
                    {
                        own_names.insert(file.text(name));
                    }
                }
            }
            "function_declaration" | "class_declaration" => {
                own_names.extend(file.name(statement, "name"));
            }
            "ambient_declaration" => globals.extend(declared_globals(file, statement)),
            _ => {}
        }
    }
    for (name, lib) in globals {
        if !own_names.contains(name.as_str()) {
            bindings.namespaces.entry(name).or_insert(lib);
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
