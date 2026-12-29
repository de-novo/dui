//! Source ranges, declarations and local module imports. No project code is executed.
//!
//! `File` is one parsed source with its imports resolved. `parse` makes it, `compiler_facts` adds what
//! the official compiler knows, `declarations` finds its components and exports, and `imports`
//! resolves what it imports through `resolution`, `package_exports` and `json_modules`. `aliases`,
//! `installed_packages` and `module_paths` know where modules live.

mod aliases;
mod columns;
mod compiler_facts;
mod declarations;
mod imports;
mod installed_packages;
mod json_modules;
mod module_paths;
mod package_exports;
mod parse;
mod resolution;
mod sites;

pub(crate) use compiler_facts::{apply_syntax_facts, localized_compiler_default};
use dui_core::source_model::{Diagnostic, FetchRead, Location, SessionRead, SessionWrite};
use dui_ports::CompilerExternalSymbol;
pub(crate) use imports::ImportScanner;
pub(crate) use json_modules::json_modules_current;
pub(crate) use module_paths::{module_candidates, path_in_node_modules, relative};
pub(crate) use parse::{location_from_byte_range, parse_file, tree_error_ranges};
pub(crate) use resolution::message_import;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex, MutexGuard, OnceLock},
};
use tree_sitter::{Node as Ast, Tree};

#[derive(Default)]
pub(crate) struct SyncCache<T>(Mutex<T>);

impl<T> SyncCache<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(Mutex::new(value))
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, T> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn clear(&mut self)
    where
        T: Default,
    {
        *self
            .0
            .get_mut()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = T::default();
    }
}

impl<T: Clone> Clone for SyncCache<T> {
    fn clone(&self) -> Self {
        Self::new(self.lock().clone())
    }
}

#[derive(Clone)]
pub struct File {
    pub path: String,
    pub src: String,
    pub tree: Tree,
    columns: columns::Columns,
    pub imports: BTreeSet<String>,
    /// Resolved static imports in source order. The schema stores the sorted set in `imports`;
    /// stylesheet discovery uses this evaluation-order trace without executing the modules.
    pub ordered_imports: Vec<String>,
    // Local alias -> (module or relative file, exported name). Installed package imports keep
    // their package specifier here so semantic package rules still recognize them.
    pub bindings: BTreeMap<String, (String, String)>,
    /// Local alias -> resolved installed-package module and export for entries whose semantic
    /// binding remains the package specifier. This is static module-resolution data only.
    pub binding_resolutions: BTreeMap<String, (String, String)>,
    /// Official compiler resolution of non-intrinsic JSX tag names (UTF-8 start byte -> export).
    pub compiler_jsx_symbols: BTreeMap<u32, CompilerExternalSymbol>,
    /// Source spelling to the canonical target chosen while scanning re-exports.
    pub reexports: BTreeMap<String, String>,
    pub dynamic_imports: BTreeMap<String, String>,
    /// Literal aliases depend on both the syntax tree and the resolved imports.
    pub(crate) dynamic_aliases: OnceLock<BTreeMap<String, (String, String)>>,
    /// Syntax locations survive a new module resolution. The router's
    /// possible callees also depend on which local names are imported.
    pub(crate) router_sites: sites::Sites,
    import_strings: sites::Sites,
    require_strings: sites::Sites,
    /// Static JSON objects keyed by a default-import alias or `require:<specifier>`.
    /// A template specifier is never entered. The value is the file's object, not a fallback.
    pub json_modules: BTreeMap<String, JsonModule>,
    pub(super) unresolved_json: bool,
    pub parse_diagnostics: Vec<Diagnostic>,
    pub import_diagnostics: Vec<Diagnostic>,
    pub(crate) compiler_default_export: Option<CompilerDefaultExportResolution>,
    pub(crate) build_time_at_rules: Vec<crate::css_source::BuildTimeFinding>,
    pub(crate) build_time_imports: Vec<crate::css_source::BuildTimeFinding>,
    pub(crate) assignment_cache: SyncCache<BTreeMap<String, bool>>,
    /// Scope node IDs are local to this parsed tree.
    pub(crate) mutation_cache: SyncCache<BTreeMap<usize, Arc<crate::mutation::MutationSites>>>,
    pub sha256: String,
    /// Storage reads the compiler checked for this file; `None` when the compiler did not
    /// inspect it, so the syntax fallback applies. An empty list is an authoritative answer.
    pub compiler_session_reads: Option<Vec<SessionRead>>,
    pub compiler_session_writes: Vec<SessionWrite>,
    pub compiler_fetch_reads: Vec<FetchRead>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CompilerDefaultExportResolution {
    Resolved { file: String, name: String },
    Missing,
    Unresolved { reason: String },
}

#[derive(Clone, PartialEq)]
pub struct JsonModule {
    pub path: String,
    pub sha256: String,
    pub value: serde_json::Value,
}
pub fn children(n: Ast<'_>) -> Vec<Ast<'_>> {
    n.named_children(&mut n.walk())
        .filter(|n| n.kind() != "comment")
        .collect()
}
pub fn first(n: Ast<'_>) -> Option<Ast<'_>> {
    children(n).into_iter().next()
}
pub fn field<'a>(n: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    n.child_by_field_name(key)
}
pub fn unwrap_expr(mut n: Ast<'_>) -> Ast<'_> {
    while matches!(
        n.kind(),
        "parenthesized_expression"
            | "jsx_expression"
            | "type_annotation"
            | "literal_type"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
    ) {
        let Some(child) = first(n) else { break };
        n = child;
    }
    n
}
impl dui_css::Stylesheet for File {
    fn path(&self) -> &str {
        &self.path
    }

    fn src(&self) -> &str {
        &self.src
    }

    fn tree(&self) -> &Tree {
        &self.tree
    }

    fn loc(&self, node: Ast<'_>) -> Location {
        File::loc(self, node)
    }
}

impl File {
    pub(super) fn replace_tree(&mut self, tree: Tree) {
        self.tree = tree;
        self.router_sites = Default::default();
        self.import_strings = Default::default();
        self.require_strings = Default::default();
        self.dynamic_aliases.take();
        self.mutation_cache.clear();
        self.assignment_cache.clear();
        self.columns = columns::Columns::default();
    }

    pub fn text(&self, n: Ast<'_>) -> &str {
        &self.src[n.byte_range()]
    }
    pub fn loc(&self, n: Ast<'_>) -> Location {
        let p = n.start_position();
        Location {
            file: self.path.clone(),
            line: p.row as u32 + 1,
            column: self.columns.column(&self.src, n.start_byte(), p.column),
            start: n.start_byte() as u32,
            end: n.end_byte() as u32,
        }
    }
    pub fn name(&self, n: Ast<'_>, key: &str) -> Option<&str> {
        field(n, key).map(|x| self.text(x))
    }
}

#[cfg(test)]
mod tests {
    use super::{children, field, first};
    use crate::syntax::parse::parse_file;
    use std::sync::Arc;
    use tree_sitter::Parser;

    #[test]
    fn mutation_evidence_is_shared_per_scope_and_reset_on_reparse() {
        let mut parser = Parser::new();
        let source = r#"function outer() {
            let count = 0, rows = [], stable = 1;
            function inner({ count }) { count++; rows.push("첫 번째"); rows.push("second"); }
            function read() { return stable; }
            useEffect(() => { stable++; });
            return <button onClick={() => count++} />;
        }"#;
        let mut file = parse_file("App.tsx", source.into(), &mut parser).expect("parse");
        let outer = field(first(file.tree.root_node()).expect("outer"), "body").expect("block");
        let functions = children(outer)
            .into_iter()
            .filter(|node| node.kind() == "function_declaration")
            .map(|node| field(node, "body").expect("body"))
            .collect::<Vec<_>>();
        let writes = crate::mutation::mutated_locals(&file, outer);
        for _ in 0..10 {
            assert!(!crate::local_is_mutated(&file, outer, "count"));
            assert!(!crate::local_is_mutated(&file, outer, "stable"));
            assert!(crate::local_is_mutated(&file, outer, "rows"));
        }
        assert!(Arc::ptr_eq(
            &writes,
            &crate::mutation::mutated_locals(&file, outer)
        ));
        assert_eq!(file.mutation_cache.lock().len(), 1);
        let first_write = &writes["rows"];
        assert_eq!(
            &source[first_write.start as usize..first_write.end as usize],
            r#"rows.push("첫 번째")"#
        );
        assert!(crate::local_is_mutated(&file, functions[0], "count"));
        let empty = crate::mutation::mutated_locals(&file, functions[1]);
        assert!(empty.is_empty());
        assert!(Arc::ptr_eq(
            &empty,
            &crate::mutation::mutated_locals(&file, functions[1])
        ));
        assert_eq!(file.mutation_cache.lock().len(), 3);

        file.replace_tree(parser.parse(source, None).expect("reparse"));
        assert!(file.mutation_cache.lock().is_empty());
    }
}
