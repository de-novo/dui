//! Owns finding files that mount an app into the document.

use super::project_files::{MAX_SOURCE_BYTES, collect_project_tsx_files};
use crate::failure;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use tree_sitter::{Node as Ast, Parser};

#[derive(Clone, Copy, Debug)]
struct BootstrapLib(&'static crate::stacks::BootstrapSpec);

impl BootstrapLib {
    fn from_module(spec: &str) -> Option<Self> {
        crate::stacks::bootstrap_specs()
            .iter()
            .find(|entry| entry.module == spec)
            .map(Self)
    }

    fn from_ambient_global(name: &str) -> Option<Self> {
        crate::stacks::bootstrap_specs()
            .iter()
            .find(|entry| entry.ambient_globals.iter().any(|global| global == name))
            .map(Self)
    }

    fn min_mount_args(self, method: &str) -> Option<usize> {
        if self.0.mount_methods_min1.iter().any(|item| item == method) {
            Some(1)
        } else if self.0.mount_methods_min2.iter().any(|item| item == method) {
            Some(2)
        } else {
            None
        }
    }
}

fn might_have_bootstrap(src: &str) -> bool {
    crate::stacks::bootstrap_specs().iter().any(|spec| {
        src.contains(spec.module.as_str())
            || spec
                .ambient_globals
                .iter()
                .any(|global| src.contains(global.as_str()))
    })
}

fn unquote_js_string(raw: &str) -> Option<&str> {
    raw.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
}

fn ast_children<'a>(node: Ast<'a>) -> Vec<Ast<'a>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|child| child.kind() != "comment")
        .collect()
}

fn unwrap_ts_expr(mut node: Ast<'_>) -> Ast<'_> {
    while matches!(
        node.kind(),
        "parenthesized_expression"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
    ) {
        let Some(first) = ast_children(node).into_iter().next() else {
            break;
        };
        node = first;
    }
    node
}

fn require_lib(src: &str, node: Ast<'_>) -> Option<BootstrapLib> {
    let node = unwrap_ts_expr(node);
    if node.kind() != "call_expression" {
        return None;
    }
    let callee = node.child_by_field_name("function")?;
    if callee.kind() != "identifier" || &src[callee.byte_range()] != "require" {
        return None;
    }
    let args = node.child_by_field_name("arguments")?;
    let first = ast_children(args).into_iter().next()?;
    if first.kind() != "string" {
        return None;
    }
    let spec = unquote_js_string(&src[first.byte_range()])?;
    BootstrapLib::from_module(spec)
}

#[derive(Default)]
struct BootstrapBindings {
    namespaces: BTreeMap<String, BootstrapLib>,
    direct_fns: BTreeMap<String, (BootstrapLib, String)>,
}

fn collect_bootstrap_bindings(src: &str, root: Ast<'_>) -> BootstrapBindings {
    let mut collector = BindingCollector {
        src,
        bindings: BootstrapBindings::default(),
        ambient_globals: BTreeMap::new(),
        redeclared_globals: BTreeSet::new(),
    };
    for stmt in ast_children(root) {
        match stmt.kind() {
            "import_statement" => collector.import(stmt),
            "lexical_declaration" | "variable_declaration" => collector.variables(stmt),
            "function_declaration" | "class_declaration" => {
                if let Some(name) = stmt.child_by_field_name("name") {
                    collector.redeclare(name);
                }
            }
            "ambient_declaration" => collector.ambient(stmt),
            _ => {}
        }
    }
    collector.finish()
}

/// Reads the top-level statements of a file that can name a mount library.
struct BindingCollector<'a> {
    src: &'a str,
    bindings: BootstrapBindings,
    /// Globals that the file declares with `declare`.
    ambient_globals: BTreeMap<String, BootstrapLib>,
    /// Names of known globals that the file gives to something else.
    redeclared_globals: BTreeSet<String>,
}

impl<'a> BindingCollector<'a> {
    fn text(&self, node: Ast<'_>) -> &'a str {
        &self.src[node.byte_range()]
    }

    fn name_library(&mut self, name: Ast<'_>, lib: BootstrapLib) {
        self.bindings
            .namespaces
            .insert(self.text(name).to_owned(), lib);
    }

    fn name_mount_function(&mut self, local: Ast<'_>, lib: BootstrapLib, exported: Ast<'_>) {
        let exported = self.text(exported);
        if lib.min_mount_args(exported).is_some() {
            self.bindings
                .direct_fns
                .insert(self.text(local).to_owned(), (lib, exported.to_owned()));
        }
    }

    fn redeclare(&mut self, name: Ast<'_>) {
        let name = self.text(name);
        if BootstrapLib::from_ambient_global(name).is_some() {
            self.redeclared_globals.insert(name.to_owned());
        }
    }

    fn import(&mut self, stmt: Ast<'_>) {
        if is_type_only(stmt) {
            return;
        }
        let parts = ast_children(stmt);
        if let Some(clause) = parts.iter().find(|c| c.kind() == "import_require_clause") {
            self.import_require(*clause);
            return;
        }
        let Some(lib) = stmt
            .child_by_field_name("source")
            .and_then(|source| unquote_js_string(self.text(source)))
            .and_then(BootstrapLib::from_module)
        else {
            return;
        };
        for clause in parts
            .into_iter()
            .filter(|c| c.kind() == "import_clause")
            .flat_map(ast_children)
        {
            match clause.kind() {
                "identifier" => self.name_library(clause, lib),
                "namespace_import" => {
                    if let Some(alias) = ast_children(clause).into_iter().next() {
                        self.name_library(alias, lib);
                    }
                }
                "named_imports" => {
                    for specifier in ast_children(clause) {
                        if specifier.kind() == "import_specifier"
                            && !is_type_only(specifier)
                            && let Some(name) = specifier.child_by_field_name("name")
                        {
                            let local = specifier.child_by_field_name("alias").unwrap_or(name);
                            self.name_mount_function(local, lib, name);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// `import name = require("module")`
    fn import_require(&mut self, clause: Ast<'_>) {
        let parts = ast_children(clause);
        let last = |kind: &str| parts.iter().rfind(|part| part.kind() == kind).copied();
        if let (Some(alias), Some(source)) = (last("identifier"), last("string"))
            && let Some(lib) =
                unquote_js_string(self.text(source)).and_then(BootstrapLib::from_module)
        {
            self.name_library(alias, lib);
        }
    }

    fn variables(&mut self, stmt: Ast<'_>) {
        for decl in ast_children(stmt) {
            if decl.kind() == "variable_declarator"
                && let Some(name) = decl.child_by_field_name("name")
                && let Some(value) = decl.child_by_field_name("value")
            {
                match (self.library_of(value), name.kind()) {
                    (Some(lib), "identifier") => self.name_library(name, lib),
                    (Some(lib), "object_pattern") => self.destructure(name, lib),
                    (None, "identifier") => self.redeclare(name),
                    _ => {}
                }
            }
        }
    }

    /// The library that a `require` call or a name already bound to it gives.
    fn library_of(&self, value: Ast<'_>) -> Option<BootstrapLib> {
        require_lib(self.src, value).or_else(|| {
            let name = unwrap_ts_expr(value);
            (name.kind() == "identifier")
                .then(|| self.bindings.namespaces.get(self.text(name)).copied())
                .flatten()
        })
    }

    fn destructure(&mut self, pattern: Ast<'_>, lib: BootstrapLib) {
        for prop in ast_children(pattern) {
            match prop.kind() {
                "shorthand_property_identifier_pattern" => {
                    self.name_mount_function(prop, lib, prop);
                }
                "pair_pattern" => {
                    if let Some(key) = prop.child_by_field_name("key")
                        && let Some(value) = prop.child_by_field_name("value")
                        && value.kind() == "identifier"
                    {
                        self.name_mount_function(value, lib, key);
                    }
                }
                _ => {}
            }
        }
    }

    fn ambient(&mut self, stmt: Ast<'_>) {
        for decl in ast_children(stmt) {
            let declared = match decl.kind() {
                "variable_declaration" | "lexical_declaration" => ast_children(decl),
                "internal_module" | "module" => vec![decl],
                _ => continue,
            };
            for name in declared
                .into_iter()
                .filter_map(|node| node.child_by_field_name("name"))
            {
                let name = self.text(name);
                if let Some(lib) = BootstrapLib::from_ambient_global(name) {
                    self.ambient_globals.insert(name.to_owned(), lib);
                }
            }
        }
    }

    fn finish(self) -> BootstrapBindings {
        let mut bindings = self.bindings;
        for (name, lib) in self.ambient_globals {
            if !self.redeclared_globals.contains(&name) {
                bindings.namespaces.entry(name).or_insert(lib);
            }
        }
        bindings
    }
}

/// Whether an import or one of its names has the `type` keyword.
fn is_type_only(node: Ast<'_>) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|c| c.kind() == "type")
}

fn collect_pattern_identifiers(src: &str, node: Ast<'_>, out: &mut BTreeSet<String>) {
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        match cur.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                out.insert(src[cur.byte_range()].to_owned());
            }
            "pair_pattern" => {
                if let Some(val) = cur.child_by_field_name("value") {
                    stack.push(val);
                }
            }
            "assignment_pattern" => {
                if let Some(left) = cur.child_by_field_name("left") {
                    stack.push(left);
                }
            }
            "required_parameter" | "optional_parameter" => {
                if let Some(pattern) = cur.child_by_field_name("pattern") {
                    stack.push(pattern);
                }
            }
            "rest_pattern" | "array_pattern" | "object_pattern" | "formal_parameters" => {
                stack.extend(ast_children(cur));
            }
            _ => {}
        }
    }
}

fn call_matches_bootstrap(
    src: &str,
    call: Ast<'_>,
    bindings: &BootstrapBindings,
    shadowed: &BTreeSet<String>,
) -> bool {
    let Some(callee) = call.child_by_field_name("function").map(unwrap_ts_expr) else {
        return false;
    };
    let Some(args_node) = call.child_by_field_name("arguments") else {
        return false;
    };
    let arg_count = ast_children(args_node).len();
    match callee.kind() {
        "identifier" => {
            let name = &src[callee.byte_range()];
            if shadowed.contains(name) {
                return false;
            }
            let Some((lib, method)) = bindings.direct_fns.get(name) else {
                return false;
            };
            lib.min_mount_args(method)
                .is_some_and(|min_args| arg_count >= min_args)
        }
        "member_expression" => {
            let Some(prop) = callee.child_by_field_name("property") else {
                return false;
            };
            let method = &src[prop.byte_range()];
            let Some(obj) = callee.child_by_field_name("object").map(unwrap_ts_expr) else {
                return false;
            };
            let lib = if obj.kind() == "identifier" {
                let name = &src[obj.byte_range()];
                if shadowed.contains(name) {
                    return false;
                }
                bindings.namespaces.get(name).copied()
            } else {
                require_lib(src, obj)
            };
            lib.and_then(|l| l.min_mount_args(method))
                .is_some_and(|min_args| arg_count >= min_args)
        }
        _ => false,
    }
}

fn collect_block_shadowed(src: &str, block: Ast<'_>, out: &mut BTreeSet<String>) {
    for stmt in ast_children(block) {
        match stmt.kind() {
            "function_declaration" => {
                if let Some(name) = stmt.child_by_field_name("name") {
                    out.insert(src[name.byte_range()].to_owned());
                }
            }
            "lexical_declaration" | "variable_declaration" => {
                for decl in ast_children(stmt)
                    .into_iter()
                    .filter(|c| c.kind() == "variable_declarator")
                {
                    let is_bootstrap_init = decl
                        .child_by_field_name("value")
                        .and_then(|v| require_lib(src, v))
                        .is_some();
                    if !is_bootstrap_init && let Some(name) = decl.child_by_field_name("name") {
                        collect_pattern_identifiers(src, name, out);
                    }
                }
            }
            _ => {}
        }
    }
}

fn walk_for_bootstrap(
    src: &str,
    node: Ast<'_>,
    bindings: &BootstrapBindings,
    shadowed: &BTreeSet<String>,
) -> bool {
    if node.kind() == "call_expression" && call_matches_bootstrap(src, node, bindings, shadowed) {
        return true;
    }
    if node.kind() == "statement_block" {
        let mut inner_shadowed = shadowed.clone();
        collect_block_shadowed(src, node, &mut inner_shadowed);
        for child in ast_children(node) {
            if walk_for_bootstrap(src, child, bindings, &inner_shadowed) {
                return true;
            }
        }
        return false;
    }
    let introduces_scope = matches!(
        node.kind(),
        "function_declaration" | "function_expression" | "arrow_function" | "method_definition"
    );
    if introduces_scope {
        let mut inner_shadowed = shadowed.clone();
        if let Some(params) = node.child_by_field_name("parameters") {
            collect_pattern_identifiers(src, params, &mut inner_shadowed);
        }
        if let Some(param) = node.child_by_field_name("parameter") {
            collect_pattern_identifiers(src, param, &mut inner_shadowed);
        }
        for child in ast_children(node) {
            if walk_for_bootstrap(src, child, bindings, &inner_shadowed) {
                return true;
            }
        }
        return false;
    }
    for child in ast_children(node) {
        if walk_for_bootstrap(src, child, bindings, shadowed) {
            return true;
        }
    }
    false
}

fn has_supported_bootstrap(src: &str, parser: &mut Parser) -> bool {
    if !might_have_bootstrap(src) {
        return false;
    }
    let Some(tree) = parser.parse(src.as_bytes(), None) else {
        return false;
    };
    let root = tree.root_node();
    let bindings = collect_bootstrap_bindings(src, root);
    if bindings.namespaces.is_empty() && bindings.direct_fns.is_empty() {
        return false;
    }
    walk_for_bootstrap(src, root, &bindings, &BTreeSet::new())
}

pub(super) fn bootstrap_entries(root: &Path) -> Result<BTreeMap<String, PathBuf>, (u8, Value)> {
    let tsx_files = collect_project_tsx_files(root)?;
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_typescript::LANGUAGE_TSX.into())
        .map_err(|e| failure(3, &format!("failed to initialize TSX parser: {e}")))?;
    let mut entries = BTreeMap::new();
    for (rel, full) in tsx_files {
        let Ok(meta) = fs::metadata(&full) else {
            continue;
        };
        if meta.len() > MAX_SOURCE_BYTES {
            continue;
        }
        let Ok(src) = fs::read_to_string(&full) else {
            continue;
        };
        if has_supported_bootstrap(&src, &mut parser) {
            entries.insert(rel, full);
        }
    }
    Ok(entries)
}
