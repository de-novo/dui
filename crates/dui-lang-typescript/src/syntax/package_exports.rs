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
    time::SystemTime,
};
use tree_sitter::{Node as Ast, Parser};

/// The length and the time of a file when it was read.
type Stamp = (u64, SystemTime);

/// A module and the name of one of its exports.
type Export = (String, String);

/// The installed package modules read so far. A module that cannot be read is remembered too.
#[derive(Default)]
pub(super) struct PackageModules {
    files: BTreeMap<String, Option<(Arc<File>, Stamp)>>,
    stamps: BTreeMap<String, Option<Stamp>>,
    parser: Parser,
}

impl PackageModules {
    fn file(&mut self, root: &Path, module: &str) -> Option<(Arc<File>, Stamp)> {
        if let Some(cached) = self.files.get(module) {
            return cached.clone();
        }
        let loaded = read_package_module(root, module).and_then(|(src, stamp)| {
            let file = parse_file(module, src, &mut self.parser).ok()?;
            Some((Arc::new(file), stamp))
        });
        self.files.insert(module.to_owned(), loaded.clone());
        loaded
    }

    /// Whether the module is still the one that was read then.
    fn is_same(&mut self, root: &Path, module: &str, stamp: Stamp) -> bool {
        let now = self.stamps.entry(module.to_owned()).or_insert_with(|| {
            let metadata = fs::metadata(root.join(module)).ok()?;
            Some((metadata.len(), metadata.modified().ok()?))
        });
        *now == Some(stamp)
    }
}

/// Where the exports of installed packages are declared, as it was found before. The index of a
/// package can list thousands of modules, and is not read again while it stays the same.
#[derive(Default)]
pub(crate) struct KnownDeclarations(BTreeMap<Export, KnownDeclaration>);

struct KnownDeclaration {
    declaration: Option<Export>,
    /// The modules that were read to find it.
    modules: BTreeMap<String, Stamp>,
}

fn read_package_module(root: &Path, module: &str) -> Option<(String, Stamp)> {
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
    let stamp = (metadata.len(), metadata.modified().ok()?);
    Some((fs::read_to_string(absolute).ok()?, stamp))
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
    known: &'a mut KnownDeclarations,
    visited: BTreeSet<Export>,
    read: BTreeMap<String, Stamp>,
    /// Whether every module was asked for by its place in the package, and could be read. What
    /// other requests name can change with the project.
    is_within_packages: bool,
}

impl<'a> ExportSearch<'a> {
    pub(super) fn new(
        importer: Importer<'a>,
        packages: &'a mut WorkspacePackages,
        modules: &'a mut PackageModules,
        known: &'a mut KnownDeclarations,
    ) -> Self {
        Self {
            importer,
            packages,
            modules,
            known,
            visited: BTreeSet::new(),
            read: BTreeMap::new(),
            is_within_packages: true,
        }
    }

    /// The module that declares the export and the name it has there.
    pub(super) fn declaration_of(mut self, module: &str, requested: &str) -> Option<Export> {
        let export = (module.to_owned(), requested.to_owned());
        let root = self.importer.root;
        if let Some(known) = self.known.0.get(&export)
            && known
                .modules
                .iter()
                .all(|(module, stamp)| self.modules.is_same(root, module, *stamp))
        {
            return known.declaration.clone();
        }
        let declaration = self.follow(module, requested, 0);
        if self.is_within_packages {
            let known = KnownDeclaration {
                declaration: declaration.clone(),
                modules: self.read,
            };
            self.known.0.insert(export, known);
        } else {
            self.known.0.remove(&export);
        }
        declaration
    }

    fn follow(&mut self, module: &str, requested: &str, depth: usize) -> Option<Export> {
        if depth >= 8
            || !self
                .visited
                .insert((module.to_owned(), requested.to_owned()))
        {
            return None;
        }
        let Some((file, stamp)) = self.modules.file(self.importer.root, module) else {
            self.is_within_packages = false;
            return None;
        };
        self.read.insert(module.to_owned(), stamp);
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
                self.is_within_packages &= request.starts_with('.');
                let target = barrel.resolve(request, self.packages);
                // A module that is missing now can be installed later.
                self.is_within_packages &= target.is_some();
                let target = target?;
                self.follow(&target, &local, depth + 1)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = "node_modules/icons/index.js";

    fn write(root: &Path, module: &str, text: &str) {
        let path = root.join(module);
        fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        fs::write(path, text).expect("module");
    }

    /// The module that declares `Bell`, and how many modules were read to find it.
    fn bell(root: &Path, known: &mut KnownDeclarations) -> (Option<String>, usize) {
        let importer = Importer {
            root,
            path: "src/page.tsx",
            aliases: &[],
        };
        let mut packages = WorkspacePackages::default();
        let mut modules = PackageModules::default();
        let search = ExportSearch::new(importer, &mut packages, &mut modules, known);
        let declaration = search.declaration_of(INDEX, "Bell");
        (declaration.map(|(module, _)| module), modules.files.len())
    }

    #[test]
    fn a_package_is_read_again_only_after_it_changed() {
        let temp = tempfile::tempdir().expect("project");
        let root = temp.path().canonicalize().expect("root");
        write(&root, INDEX, "export { Bell } from './bell.js';");
        write(
            &root,
            "node_modules/icons/bell.js",
            "export const Bell = 1;",
        );
        let mut known = KnownDeclarations::default();
        let first = Some("node_modules/icons/bell.js".to_owned());
        assert_eq!(bell(&root, &mut known), (first.clone(), 2));
        assert_eq!(bell(&root, &mut known), (first, 0));

        write(&root, INDEX, "export { Bell } from './icons/bell.js';");
        write(
            &root,
            "node_modules/icons/icons/bell.js",
            "export const Bell = 2;",
        );
        let moved = Some("node_modules/icons/icons/bell.js".to_owned());
        assert_eq!(bell(&root, &mut known), (moved.clone(), 2));
        assert_eq!(bell(&root, &mut known), (moved, 0));

        fs::remove_file(root.join("node_modules/icons/icons/bell.js")).expect("removed");
        assert_eq!(bell(&root, &mut known), (None, 1));
        write(
            &root,
            "node_modules/icons/icons/bell.js",
            "export const Bell = 3;",
        );
        let again = Some("node_modules/icons/icons/bell.js".to_owned());
        assert_eq!(bell(&root, &mut known), (again, 2));
    }
}
