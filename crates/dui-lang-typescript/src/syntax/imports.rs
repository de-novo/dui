//! Reads what a file imports, re-exports and requires.

use super::{
    File, JsonModule,
    aliases::{Alias, importer_aliases},
    children, field, first,
    json_modules::read_json_module,
    module_paths::{installed_javascript_extension, path_in_node_modules, relative, request_text},
    package_exports::{ExportSearch, PackageModules},
    resolution::{Importer, ResolveOutcome},
};
use crate::{
    css_source::{BuildTimeFinding, CssImportResolution, import_request, resolve_css_import},
    workspace_package::WorkspacePackages,
};
use dui_core::source_model::Diagnostic;
use dui_ports::{CompilerFileFacts, CompilerModuleResolution};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};
use tree_sitter::Node as Ast;

/// What the import statements of one file say. `File` documents the parts.
#[derive(Default)]
pub(crate) struct ImportScan {
    imports: BTreeSet<String>,
    ordered_imports: Vec<String>,
    bindings: BTreeMap<String, (String, String)>,
    binding_resolutions: BTreeMap<String, (String, String)>,
    diagnostics: Vec<Diagnostic>,
    reexports: BTreeMap<String, String>,
    dynamic_imports: BTreeMap<String, String>,
    json_modules: BTreeMap<String, JsonModule>,
    unresolved_json: bool,
    build_time_imports: Vec<BuildTimeFinding>,
}

impl ImportScan {
    pub(crate) fn differs_from(&self, file: &File) -> bool {
        file.imports != self.imports
            || file.ordered_imports != self.ordered_imports
            || file.bindings != self.bindings
            || file.binding_resolutions != self.binding_resolutions
            || file.reexports != self.reexports
            || file.dynamic_imports != self.dynamic_imports
            || file.unresolved_json != self.unresolved_json
            || file.json_modules != self.json_modules
            || file.build_time_imports != self.build_time_imports
            || file.import_diagnostics != self.diagnostics
    }

    pub(crate) fn store_in(self, file: &mut File) {
        file.dynamic_aliases.take();
        if file.bindings != self.bindings {
            file.router_sites = Default::default();
        }
        file.imports = self.imports;
        file.ordered_imports = self.ordered_imports;
        file.bindings = self.bindings;
        file.binding_resolutions = self.binding_resolutions;
        file.reexports = self.reexports;
        file.dynamic_imports = self.dynamic_imports;
        file.unresolved_json = self.unresolved_json;
        file.json_modules = self.json_modules;
        file.build_time_imports = self.build_time_imports;
        file.import_diagnostics = self.diagnostics;
    }

    fn import(&mut self, module: String) {
        self.imports.insert(module.clone());
        self.ordered_imports.push(module);
    }

    fn unresolved(&mut self, file: &File, request: &str, node: Ast<'_>) {
        self.diagnostics.push(Diagnostic {
            code: "unresolved-import".into(),
            message: request.into(),
            location: Some(file.loc(node)),
        });
    }

    fn needs_compiler(&mut self, file: &File, request: &str, node: Ast<'_>) {
        self.diagnostics.push(Diagnostic {
            code: "compiler-fallback-import".into(),
            message: format!(
                "Import `{request}` could not be resolved without an official TypeScript compiler"
            ),
            location: Some(file.loc(node)),
        });
    }
}

fn may_contain_dynamic_import(src: &str) -> bool {
    let bytes = src.as_bytes();
    let mut at = 0;
    while let Some(found) = src[at..].find("import").map(|index| at + index) {
        let before = found
            .checked_sub(1)
            .and_then(|index| bytes.get(index))
            .copied();
        let after = bytes.get(found + 6).copied();
        if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'$')
            || after.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'$')
        {
            at = found + 6;
            continue;
        }
        let mut cursor = found + 6;
        loop {
            while bytes.get(cursor).is_some_and(|c| c.is_ascii_whitespace()) {
                cursor += 1;
            }
            if bytes.get(cursor) == Some(&b'/') && bytes.get(cursor + 1) == Some(&b'/') {
                cursor += 2;
                while bytes.get(cursor).is_some_and(|c| *c != b'\n') {
                    cursor += 1;
                }
                continue;
            }
            if bytes.get(cursor) == Some(&b'/') && bytes.get(cursor + 1) == Some(&b'*') {
                cursor += 2;
                while cursor + 1 < bytes.len()
                    && !(bytes[cursor] == b'*' && bytes[cursor + 1] == b'/')
                {
                    cursor += 1;
                }
                cursor = (cursor + 2).min(bytes.len());
                continue;
            }
            break;
        }
        if bytes.get(cursor) == Some(&b'(') {
            return true;
        }
        at = found + 6;
    }
    false
}

fn is_non_module_css(path: &str) -> bool {
    path.ends_with(".css") && !path.ends_with(".module.css")
}

/// The value of every call that passes a string to a matching callee.
fn string_arguments<'t>(file: &'t File, is_callee: impl Fn(Ast<'t>) -> bool) -> Vec<Ast<'t>> {
    let mut arguments = Vec::new();
    let mut pending = vec![file.tree.root_node()];
    while let Some(node) = pending.pop() {
        if node.kind() == "call_expression"
            && field(node, "function").is_some_and(&is_callee)
            && let Some(argument) = field(node, "arguments").and_then(first)
            && argument.kind() == "string"
        {
            arguments.push(argument);
        }
        pending.extend(children(node));
    }
    arguments
}

/// The local name and the exported name of everything an import statement binds.
fn imported_names(file: &File, stmt: Ast<'_>) -> Vec<(String, String)> {
    let mut names = Vec::new();
    for clause in children(stmt)
        .into_iter()
        .filter(|n| n.kind() == "import_clause")
        .flat_map(children)
    {
        match clause.kind() {
            "identifier" => names.push((file.text(clause).to_owned(), "default".to_owned())),
            "namespace_import" => {
                if let Some(alias) = first(clause) {
                    names.push((file.text(alias).into(), "*".into()));
                }
            }
            "named_imports" => {
                for spec in children(clause) {
                    if let Some(name) = file.name(spec, "name") {
                        names.push((
                            file.name(spec, "alias").unwrap_or(name).to_owned(),
                            name.to_owned(),
                        ));
                    }
                }
            }
            _ => {}
        }
    }
    names
}

/// Reads the imports of the files of one project and keeps what they share.
pub(crate) struct ImportScanner<'a> {
    root: &'a Path,
    built_css: &'a [String],
    has_built_css: bool,
    aliases: BTreeMap<PathBuf, Arc<[Alias]>>,
    packages: WorkspacePackages,
    package_modules: PackageModules,
    declared_workspace: Option<BTreeMap<String, Option<PathBuf>>>,
}

impl<'a> ImportScanner<'a> {
    pub(crate) fn new(
        root: &'a Path,
        built_css: &'a [String],
        has_built_css: bool,
        packages: WorkspacePackages,
    ) -> Self {
        Self {
            root,
            built_css,
            has_built_css,
            aliases: BTreeMap::new(),
            packages,
            package_modules: PackageModules::default(),
            declared_workspace: None,
        }
    }

    /// Read the import statements of an already parsed file against the current filesystem. This
    /// refreshes added and removed imports without re-parsing the file's source.
    pub(crate) fn scan(
        &mut self,
        file: &File,
        compiler_facts: Option<&CompilerFileFacts>,
    ) -> ImportScan {
        let aliases = importer_aliases(self.root, &file.path, &mut self.aliases);
        let mut scan = FileScan {
            importer: Importer {
                root: self.root,
                path: &file.path,
                aliases: &aliases,
            },
            file,
            compiler_facts,
            project: self,
            found: ImportScan::default(),
        };
        if !file.path.ends_with(".css") {
            scan.script();
        } else if !scan.project.built_css.contains(&file.path) {
            scan.stylesheet();
        }
        scan.found
    }
}

struct FileScan<'s, 'a> {
    importer: Importer<'s>,
    file: &'s File,
    compiler_facts: Option<&'s CompilerFileFacts>,
    project: &'s mut ImportScanner<'a>,
    found: ImportScan,
}

impl<'s> FileScan<'s, '_> {
    fn stylesheet(&mut self) {
        for stmt in self.statements("import_statement") {
            if let Some((request, node)) = import_request(self.file, stmt) {
                self.stylesheet_import(request, node);
            }
        }
    }

    fn stylesheet_import(&mut self, request: String, node: Ast<'_>) {
        let file = self.file;
        let declared = &mut self.project.declared_workspace;
        let build_time_import =
            match resolve_css_import(self.importer.root, &file.path, &request, declared) {
                CssImportResolution::Css(resolved) => return self.import_other(resolved),
                CssImportResolution::NonCss(target) => {
                    format!("non-CSS stylesheet import {request} -> {target}")
                }
                CssImportResolution::UnresolvedBarePackage => {
                    format!("unresolved package stylesheet import {request}")
                }
                CssImportResolution::MissingLocal => {
                    if request.starts_with('.') {
                        self.found.unresolved(file, &request, node);
                    }
                    return;
                }
                CssImportResolution::Remote => return,
            };
        self.found.build_time_imports.push(BuildTimeFinding {
            summary: build_time_import,
            location: file.loc(node),
        });
    }

    fn script(&mut self) {
        for stmt in self.statements("import_statement") {
            self.import_statement(stmt);
        }
        for stmt in self.statements("export_statement") {
            self.reexport_statement(stmt);
        }
        if may_contain_dynamic_import(&self.file.src) {
            let file = self.file;
            for argument in file.import_strings.nodes(file, || {
                string_arguments(file, |callee| callee.kind() == "import")
            }) {
                self.dynamic_import(argument);
            }
        }
        self.compiler_imports();
        if self.file.src.contains("require(") {
            let file = self.file;
            for argument in file.require_strings.nodes(file, || {
                string_arguments(file, |callee| {
                    callee.kind() == "identifier" && file.text(callee) == "require"
                })
            }) {
                self.required_json(argument);
            }
        }
    }

    fn statements(&self, kind: &'static str) -> impl Iterator<Item = Ast<'s>> + use<'s> {
        children(self.file.tree.root_node())
            .into_iter()
            .filter(move |n| n.kind() == kind)
    }

    fn import_other(&mut self, module: String) {
        if module != self.file.path {
            self.found.import(module);
        }
    }

    /// The file a request names. A request that names none is reported unless it is external.
    fn resolve(&mut self, request: &str, node: Ast<'_>) -> Option<String> {
        match self
            .importer
            .resolve_module(request, &mut self.project.packages, self.compiler_facts)
        {
            ResolveOutcome::Resolved(module) => return Some(module),
            ResolveOutcome::ExternalConfirmed => {}
            ResolveOutcome::Unresolved => self.found.unresolved(self.file, request, node),
            ResolveOutcome::FallbackUnhandled => {
                self.found.needs_compiler(self.file, request, node);
            }
        }
        None
    }

    fn import_statement(&mut self, stmt: Ast<'s>) {
        let Some(source) = field(stmt, "source").or_else(|| {
            children(stmt)
                .into_iter()
                .find(|node| matches!(node.kind(), "string" | "string_value"))
        }) else {
            return;
        };
        let Some(request) = request_text(self.file, source) else {
            return;
        };
        if self.project.has_built_css && is_non_module_css(request) {
            return;
        }
        if request.ends_with(".json") {
            return self.json_import(stmt, source, request);
        }
        let module = self.resolve(request, source);
        if module
            .as_ref()
            .is_some_and(|module| self.is_unbuilt_stylesheet(module))
        {
            return;
        }
        if let Some(module) = &module {
            self.import_other(module.clone());
        }
        let module = module.as_deref().unwrap_or(request);
        for (alias, name) in imported_names(self.file, stmt) {
            self.bind(request, module, alias, name);
        }
    }

    /// A build replaces the stylesheets it was made from.
    fn is_unbuilt_stylesheet(&self, module: &String) -> bool {
        self.project.has_built_css
            && is_non_module_css(module)
            && !self.project.built_css.contains(module)
    }

    fn bind(&mut self, request: &str, module: &str, alias: String, name: String) {
        let is_installed = installed_javascript_extension(Path::new(module));
        let declaration = (is_installed && name != "*")
            .then(|| {
                ExportSearch::new(
                    self.importer,
                    &mut self.project.packages,
                    &mut self.project.package_modules,
                )
                .declaration_of(module, &name)
            })
            .flatten()
            .unwrap_or_else(|| (module.to_owned(), name.clone()));
        if declaration.0 != module {
            self.import_other(declaration.0.clone());
        }
        if is_installed && !request.starts_with('.') {
            self.found
                .bindings
                .insert(alias.clone(), (request.to_owned(), name));
            self.found.binding_resolutions.insert(alias, declaration);
        } else {
            self.found.bindings.insert(alias, declaration);
        }
    }

    fn json_module(&mut self, request: &str) -> Option<JsonModule> {
        let module = read_json_module(
            self.importer,
            request,
            &mut self.project.packages,
            self.compiler_facts,
        );
        self.found.unresolved_json |= module.is_none();
        module
    }

    fn json_import(&mut self, stmt: Ast<'_>, source: Ast<'_>, request: &str) {
        if let Some(module) = self.json_module(request) {
            for (alias, name) in imported_names(self.file, stmt) {
                if name == "default" {
                    self.found
                        .bindings
                        .insert(alias.clone(), (module.path.clone(), name));
                    self.found.json_modules.insert(alias, module.clone());
                }
            }
        } else if self.importer.names_project_file(request) {
            self.found.unresolved(self.file, request, source);
        } else if self.compiler_facts.is_none_or(|facts| !facts.in_program)
            && !self.importer.is_installed()
        {
            self.found.needs_compiler(self.file, request, source);
        }
    }

    fn required_json(&mut self, argument: Ast<'_>) {
        if let Some(request) = request_text(self.file, argument)
            && request.ends_with(".json")
            && let Some(module) = self.json_module(request)
        {
            self.found
                .json_modules
                .insert(format!("require:{request}"), module);
        }
    }

    fn reexport_statement(&mut self, stmt: Ast<'s>) {
        let Some(source) = field(stmt, "source") else {
            return;
        };
        let Some(request) = request_text(self.file, source) else {
            return;
        };
        let Some(module) = self.resolve(request, source) else {
            return;
        };
        if module == self.file.path {
            return;
        }
        self.found
            .reexports
            .insert(request.to_owned(), module.clone());
        if !installed_javascript_extension(Path::new(&self.file.path)) {
            self.found.import(module);
        }
    }

    fn dynamic_import(&mut self, argument: Ast<'_>) {
        if let Some(request) = request_text(self.file, argument)
            && let Some(module) = self.resolve(request, argument)
        {
            self.found
                .dynamic_imports
                .insert(request.to_owned(), module.clone());
            if module != self.file.path {
                self.found.imports.insert(module);
            }
        }
    }

    /// The compiler also resolves requests that no statement above states, such as type imports.
    fn compiler_imports(&mut self) {
        let Some(facts) = self.compiler_facts.filter(|facts| facts.in_program) else {
            return;
        };
        let Importer { root, path, .. } = self.importer;
        if installed_javascript_extension(Path::new(path)) {
            return;
        }
        for (request, entry) in &facts.resolutions {
            if request.ends_with(".css") || request.ends_with(".json") {
                continue;
            }
            if let CompilerModuleResolution::File {
                path: resolved,
                is_declaration: _,
                is_external_library: _,
            } = entry
                && let Some(rel) = relative(root, resolved)
                && !path_in_node_modules(&rel)
                && rel != path
                && self
                    .project
                    .packages
                    .allows_local(root, path, &root.join(&rel))
                && self.found.imports.insert(rel.clone())
            {
                self.found.ordered_imports.push(rel);
            }
        }
    }
}
