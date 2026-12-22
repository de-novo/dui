//! Follows re-exports of an installed package to the module that declares an export.

use super::{
    File, aliases::Alias, children, field, installed_packages::PACKAGE_MODULE_LIMIT,
    module_paths::installed_javascript_extension, parse::parse_file, resolution::resolve,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    sync::Arc,
};
use tree_sitter::Parser;

fn package_module_file(
    root: &Path,
    module: &str,
    cache: &mut BTreeMap<String, Option<Arc<File>>>,
    parser: &mut Parser,
) -> Option<Arc<File>> {
    if let Some(cached) = cache.get(module) {
        return cached.clone();
    }
    let loaded = (|| {
        if !installed_javascript_extension(Path::new(module)) {
            return None;
        }
        let absolute = root.join(module).canonicalize().ok()?;
        let root_canonical = root.canonicalize().ok()?;
        if !absolute.starts_with(&root_canonical)
            || !absolute.strip_prefix(&root_canonical).is_ok_and(|rest| {
                rest.components()
                    .any(|part| part.as_os_str() == "node_modules")
            })
        {
            return None;
        }
        let metadata = fs::metadata(&absolute).ok()?;
        if !metadata.is_file() || metadata.len() > PACKAGE_MODULE_LIMIT {
            return None;
        }
        let src = fs::read_to_string(absolute).ok()?;
        parse_file(module, src, parser).ok().map(Arc::new)
    })();
    cache.insert(module.to_owned(), loaded.clone());
    loaded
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

/// Follow static package re-exports only for the export a consumer actually imports.
/// This keeps package barrels selective: unrelated re-exported modules are never entered.
#[allow(clippy::too_many_arguments)]
pub(super) fn package_export_target(
    root: &Path,
    module: &str,
    requested: &str,
    aliases: &[Alias],
    packages: &mut crate::workspace_package::WorkspacePackages,
    package_files: &mut BTreeMap<String, Option<Arc<File>>>,
    parser: &mut Parser,
    depth: usize,
    visited: &mut BTreeSet<(String, String)>,
) -> Option<(String, String)> {
    if depth >= 8 || !visited.insert((module.to_owned(), requested.to_owned())) {
        return None;
    }
    let file = package_module_file(root, module, package_files, parser)?;
    if direct_package_export(&file, requested) {
        return Some((module.to_owned(), requested.to_owned()));
    }
    for stmt in children(file.tree.root_node())
        .into_iter()
        .filter(|node| node.kind() == "export_statement")
    {
        let Some(source) = field(stmt, "source") else {
            continue;
        };
        let raw = file.text(source);
        let Some(request) = raw.get(1..raw.len().saturating_sub(1)) else {
            continue;
        };
        let mut matched_local = None;
        for spec in children(stmt)
            .into_iter()
            .filter(|node| node.kind() == "export_clause")
            .flat_map(children)
            .filter(|node| node.kind() == "export_specifier")
        {
            let Some(local) = file.name(spec, "name") else {
                continue;
            };
            if file.name(spec, "alias").unwrap_or(local) == requested {
                matched_local = Some(local.to_owned());
                break;
            }
        }
        let star = matched_local.is_none()
            && field(stmt, "declaration").is_none()
            && !children(stmt)
                .iter()
                .any(|node| node.kind() == "export_clause")
            && file.text(stmt).trim_start().starts_with("export *")
            && !file.text(stmt).contains(" as ");
        if star {
            matched_local = Some(requested.to_owned());
        }
        let Some(local) = matched_local else {
            continue;
        };
        // Resolve only the matching re-export. Large package barrels can contain
        // thousands of unrelated file references; touching each one is outside the
        // bounded selective-resolution design even when those files are never parsed.
        let Some(target) = resolve(root, &file.path, request, aliases, packages) else {
            continue;
        };
        if let Some(resolved) = package_export_target(
            root,
            &target,
            &local,
            aliases,
            packages,
            package_files,
            parser,
            depth + 1,
            visited,
        ) {
            return Some(resolved);
        }
    }
    None
}
