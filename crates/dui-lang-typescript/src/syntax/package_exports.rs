//! Follows re-exports of an installed package to the module that declares an export.

use super::{
    File, children, field,
    installed_packages::PACKAGE_MODULE_LIMIT,
    module_paths::{installed_javascript_extension, request_text},
    parse::parse_file,
    resolution::Importer,
};
use crate::workspace_package::WorkspacePackages;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    sync::Arc,
};
use tree_sitter::{Node as Ast, Parser};

/// The installed package modules read so far. A module that cannot be read is remembered too.
#[derive(Default)]
pub(super) struct PackageModules {
    files: BTreeMap<String, Option<Arc<File>>>,
    parser: Parser,
}

impl PackageModules {
    fn file(&mut self, root: &Path, module: &str) -> Option<Arc<File>> {
        if let Some(cached) = self.files.get(module) {
            return cached.clone();
        }
        let loaded = read_package_module(root, module)
            .and_then(|src| parse_file(module, src, &mut self.parser).ok())
            .map(Arc::new);
        self.files.insert(module.to_owned(), loaded.clone());
        loaded
    }
}

fn read_package_module(root: &Path, module: &str) -> Option<String> {
    if !installed_javascript_extension(Path::new(module)) {
        return None;
    }
    let absolute = root.join(module).canonicalize().ok()?;
    let root_canonical = root.canonicalize().ok()?;
    let is_installed = absolute.strip_prefix(&root_canonical).is_ok_and(|rest| {
        rest.components()
            .any(|part| part.as_os_str() == "node_modules")
    });
    if !is_installed {
        return None;
    }
    let metadata = fs::metadata(&absolute).ok()?;
    if !metadata.is_file() || metadata.len() > PACKAGE_MODULE_LIMIT {
        return None;
    }
    fs::read_to_string(absolute).ok()
}

fn direct_package_export(file: &File, requested: &str) -> bool {
    for stmt in children(file.tree.root_node())
        .into_iter()
        .filter(|node| node.kind() == "export_statement")
    {
        if field(stmt, "source").is_some() {
            continue;
        }
        for spec in children(stmt)
            .into_iter()
            .filter(|node| node.kind() == "export_clause")
            .flat_map(children)
            .filter(|node| node.kind() == "export_specifier")
        {
            let Some(name) = file.name(spec, "name") else {
                continue;
            };
            if file.name(spec, "alias").unwrap_or(name) == requested {
                return true;
            }
        }
        let Some(declaration) = field(stmt, "declaration") else {
            continue;
        };
        if requested == "default"
            && file
                .text(stmt)
                .split_whitespace()
                .any(|word| word == "default")
        {
            return true;
        }
        if declaration.kind() == "lexical_declaration" {
            for declarator in children(declaration)
                .into_iter()
                .filter(|node| node.kind() == "variable_declarator")
            {
                if file.name(declarator, "name") == Some(requested) {
                    return true;
                }
            }
        } else if file.name(declaration, "name") == Some(requested) {
            return true;
        }
    }
    false
}

/// The name an `export … from` statement reads from its module for the requested export.
fn reexported_name(file: &File, stmt: Ast<'_>, requested: &str) -> Option<String> {
    let clauses = || {
        children(stmt)
            .into_iter()
            .filter(|node| node.kind() == "export_clause")
    };
    let named = clauses()
        .flat_map(children)
        .filter(|node| node.kind() == "export_specifier")
        .find_map(|spec| {
            let local = file.name(spec, "name")?;
            (file.name(spec, "alias").unwrap_or(local) == requested).then_some(local)
        });
    if let Some(local) = named {
        return Some(local.to_owned());
    }
    let is_star = field(stmt, "declaration").is_none()
        && clauses().next().is_none()
        && file.text(stmt).trim_start().starts_with("export *")
        && !file.text(stmt).contains(" as ");
    is_star.then(|| requested.to_owned())
}

/// Follow static package re-exports only for the export a consumer actually imports.
/// This keeps package barrels selective: unrelated re-exported modules are never entered.
pub(super) struct ExportSearch<'a> {
    importer: Importer<'a>,
    packages: &'a mut WorkspacePackages,
    modules: &'a mut PackageModules,
    visited: BTreeSet<(String, String)>,
}

impl<'a> ExportSearch<'a> {
    pub(super) fn new(
        importer: Importer<'a>,
        packages: &'a mut WorkspacePackages,
        modules: &'a mut PackageModules,
    ) -> Self {
        Self {
            importer,
            packages,
            modules,
            visited: BTreeSet::new(),
        }
    }

    /// The module that declares the export and the name it has there.
    pub(super) fn declaration_of(
        &mut self,
        module: &str,
        requested: &str,
    ) -> Option<(String, String)> {
        self.follow(module, requested, 0)
    }

    fn follow(&mut self, module: &str, requested: &str, depth: usize) -> Option<(String, String)> {
        if depth >= 8
            || !self
                .visited
                .insert((module.to_owned(), requested.to_owned()))
        {
            return None;
        }
        let file = self.modules.file(self.importer.root, module)?;
        if direct_package_export(&file, requested) {
            return Some((module.to_owned(), requested.to_owned()));
        }
        let barrel = Importer {
            path: &file.path,
            ..self.importer
        };
        children(file.tree.root_node())
            .into_iter()
            .filter(|node| node.kind() == "export_statement")
            .find_map(|stmt| {
                let request = request_text(&file, field(stmt, "source")?)?;
                let local = reexported_name(&file, stmt, requested)?;
                // Resolve only the matching re-export. Large package barrels can contain
                // thousands of unrelated file references; touching each one is outside the
                // bounded selective-resolution design even when those files are never parsed.
                let target = barrel.resolve(request, self.packages)?;
                self.follow(&target, &local, depth + 1)
            })
    }
}
