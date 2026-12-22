//! Reads what a file imports, re-exports and requires.

use super::{
    File, JsonModule,
    aliases::{Alias, uses_alias},
    children, field, first,
    json_modules::read_json_module_with_compiler,
    module_paths::{installed_javascript_extension, path_in_node_modules, relative},
    package_exports::package_export_target,
    resolution::{ResolveOutcome, resolve_module},
};
use dui_core::source_model::Diagnostic;
use dui_ports::{CompilerFileFacts, CompilerModuleResolution};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};
use tree_sitter::{Node as Ast, Parser};

/// Read the import statements of an already parsed file against the current filesystem. This
/// refreshes added and removed imports without re-parsing the file's source.
pub(crate) struct ImportScan {
    pub(crate) imports: BTreeSet<String>,
    pub(crate) ordered_imports: Vec<String>,
    pub(crate) bindings: BTreeMap<String, (String, String)>,
    pub(crate) binding_resolutions: BTreeMap<String, (String, String)>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) reexports: BTreeMap<String, String>,
    pub(crate) dynamic_imports: BTreeMap<String, String>,
    pub(crate) json_modules: BTreeMap<String, JsonModule>,
    pub(crate) unresolved_json: bool,
    pub(crate) build_time_imports: Vec<crate::css_source::BuildTimeFinding>,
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

fn push_fallback_diagnostic(
    diagnostics: &mut Vec<Diagnostic>,
    file: &File,
    request: &str,
    node: Ast<'_>,
) {
    diagnostics.push(Diagnostic {
        code: "compiler-fallback-import".into(),
        message: format!(
            "Import `{request}` could not be resolved without an official TypeScript compiler"
        ),
        location: Some(file.loc(node)),
    });
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn scan_imports(
    root: &Path,
    file: &File,
    aliases: &[Alias],
    packages: &mut crate::workspace_package::WorkspacePackages,
    package_files: &mut BTreeMap<String, Option<Arc<File>>>,
    parser: &mut Parser,
    compiler_facts: Option<&CompilerFileFacts>,
    declared_workspace: &mut Option<BTreeMap<String, Option<PathBuf>>>,
    has_built_css: bool,
    is_built: bool,
    built_css: &[String],
) -> ImportScan {
    let mut imports = BTreeSet::new();
    let mut ordered_imports = Vec::new();
    let mut bindings = BTreeMap::new();
    let mut binding_resolutions = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let mut reexports = BTreeMap::new();
    let mut dynamic_imports = BTreeMap::new();
    let mut json_modules = BTreeMap::new();
    let mut unresolved_json = false;
    let mut build_time_imports = Vec::new();

    if file.path.ends_with(".css") {
        if !is_built {
            for stmt in children(file.tree.root_node())
                .into_iter()
                .filter(|n| n.kind() == "import_statement")
            {
                let Some((request, node)) = crate::css_source::import_request(file, stmt) else {
                    continue;
                };
                match crate::css_source::resolve_css_import(
                    root,
                    &file.path,
                    &request,
                    declared_workspace,
                ) {
                    crate::css_source::CssImportResolution::Css(resolved) => {
                        if resolved != file.path {
                            imports.insert(resolved.clone());
                            ordered_imports.push(resolved);
                        }
                    }
                    crate::css_source::CssImportResolution::NonCss(target) => {
                        build_time_imports.push(crate::css_source::BuildTimeFinding {
                            summary: format!("non-CSS stylesheet import {request} -> {target}"),
                            location: file.loc(node),
                        });
                    }
                    crate::css_source::CssImportResolution::UnresolvedBarePackage => {
                        build_time_imports.push(crate::css_source::BuildTimeFinding {
                            summary: format!("unresolved package stylesheet import {request}"),
                            location: file.loc(node),
                        });
                    }
                    crate::css_source::CssImportResolution::MissingLocal => {
                        if request.starts_with('.') {
                            diagnostics.push(Diagnostic {
                                code: "unresolved-import".into(),
                                message: request,
                                location: Some(file.loc(node)),
                            });
                        }
                    }
                    crate::css_source::CssImportResolution::Remote => {}
                }
            }
        }
        return ImportScan {
            imports,
            ordered_imports,
            bindings,
            binding_resolutions,
            diagnostics,
            reexports,
            dynamic_imports,
            json_modules,
            unresolved_json,
            build_time_imports,
        };
    }

    for stmt in children(file.tree.root_node())
        .into_iter()
        .filter(|n| n.kind() == "import_statement")
    {
        let Some(source) = field(stmt, "source").or_else(|| {
            children(stmt)
                .into_iter()
                .find(|node| matches!(node.kind(), "string" | "string_value"))
        }) else {
            continue;
        };
        let raw = file.text(source);
        let Some(request) = raw.get(1..raw.len().saturating_sub(1)) else {
            continue;
        };
        if has_built_css && is_non_module_css(request) {
            continue;
        }
        if request.ends_with(".json") {
            let loaded = read_json_module_with_compiler(
                root,
                &file.path,
                request,
                aliases,
                packages,
                compiler_facts,
            );
            unresolved_json |= loaded.is_none();
            let mut imported = Vec::new();
            for clause in children(stmt)
                .into_iter()
                .filter(|n| n.kind() == "import_clause")
                .flat_map(children)
            {
                match clause.kind() {
                    "identifier" => {
                        imported.push((file.text(clause).to_owned(), "default".to_owned()))
                    }
                    "namespace_import" => {
                        if let Some(alias) = first(clause) {
                            imported.push((file.text(alias).into(), "*".into()));
                        }
                    }
                    "named_imports" => {
                        for spec in children(clause) {
                            if let Some(name) = file.name(spec, "name") {
                                imported.push((
                                    file.name(spec, "alias").unwrap_or(name).to_owned(),
                                    name.to_owned(),
                                ));
                            }
                        }
                    }
                    _ => {}
                }
            }
            if let Some(module) = loaded {
                for (alias, name) in imported {
                    if name == "default" {
                        bindings.insert(alias.clone(), (module.path.clone(), name));
                        json_modules.insert(alias, module.clone());
                    }
                }
            } else if request.starts_with('.') || uses_alias(request, aliases) {
                diagnostics.push(Diagnostic {
                    code: "unresolved-import".into(),
                    message: request.into(),
                    location: Some(file.loc(source)),
                });
            } else if compiler_facts.is_none_or(|facts| !facts.in_program)
                && !file.path.contains("node_modules/")
            {
                push_fallback_diagnostic(&mut diagnostics, file, request, source);
            }
            continue;
        }
        let mut module = request.to_owned();
        match resolve_module(root, &file.path, request, aliases, packages, compiler_facts) {
            ResolveOutcome::Resolved(resolved) => {
                if has_built_css
                    && is_non_module_css(&resolved)
                    && !built_css.iter().any(|built| built == &resolved)
                {
                    continue;
                }
                module = resolved;
                if module != file.path {
                    imports.insert(module.clone());
                    ordered_imports.push(module.clone());
                }
            }
            ResolveOutcome::ExternalConfirmed => {}
            ResolveOutcome::Unresolved => {
                diagnostics.push(Diagnostic {
                    code: "unresolved-import".into(),
                    message: request.into(),
                    location: Some(file.loc(source)),
                });
            }
            ResolveOutcome::FallbackUnhandled => {
                push_fallback_diagnostic(&mut diagnostics, file, request, source);
            }
        }
        let mut imported = Vec::new();
        for clause in children(stmt)
            .into_iter()
            .filter(|n| n.kind() == "import_clause")
            .flat_map(children)
        {
            match clause.kind() {
                "identifier" => imported.push((file.text(clause).to_owned(), "default".to_owned())),
                "namespace_import" => {
                    if let Some(alias) = first(clause) {
                        imported.push((file.text(alias).into(), "*".into()));
                    }
                }
                "named_imports" => {
                    for spec in children(clause) {
                        if let Some(name) = file.name(spec, "name") {
                            imported.push((
                                file.name(spec, "alias").unwrap_or(name).to_owned(),
                                name.to_owned(),
                            ))
                        }
                    }
                }
                _ => {}
            }
        }
        for (alias, name) in imported {
            let installed_javascript = installed_javascript_extension(Path::new(&module));
            let binding = if installed_javascript && name != "*" {
                package_export_target(
                    root,
                    &module,
                    &name,
                    aliases,
                    packages,
                    package_files,
                    parser,
                    0,
                    &mut BTreeSet::new(),
                )
                .unwrap_or((module.clone(), name.clone()))
            } else {
                (module.clone(), name.clone())
            };
            if binding.0 != module && binding.0 != file.path {
                imports.insert(binding.0.clone());
                ordered_imports.push(binding.0.clone());
            }
            if installed_javascript && !request.starts_with('.') {
                bindings.insert(alias.clone(), (request.to_owned(), name));
                binding_resolutions.insert(alias, binding);
            } else {
                bindings.insert(alias, binding);
            }
        }
    }
    for stmt in children(file.tree.root_node())
        .into_iter()
        .filter(|n| n.kind() == "export_statement")
    {
        let Some(source) = field(stmt, "source") else {
            continue;
        };
        let raw = file.text(source);
        let Some(request) = raw.get(1..raw.len().saturating_sub(1)) else {
            continue;
        };
        match resolve_module(root, &file.path, request, aliases, packages, compiler_facts) {
            ResolveOutcome::Resolved(resolved) => {
                if resolved != file.path {
                    reexports.insert(request.to_owned(), resolved.clone());
                    if !installed_javascript_extension(Path::new(&file.path)) {
                        imports.insert(resolved.clone());
                        ordered_imports.push(resolved);
                    }
                }
            }
            ResolveOutcome::ExternalConfirmed => {}
            ResolveOutcome::Unresolved => {
                diagnostics.push(Diagnostic {
                    code: "unresolved-import".into(),
                    message: request.into(),
                    location: Some(file.loc(source)),
                });
            }
            ResolveOutcome::FallbackUnhandled => {
                push_fallback_diagnostic(&mut diagnostics, file, request, source);
            }
        }
    }
    let mut pending_nodes = if may_contain_dynamic_import(&file.src) {
        vec![file.tree.root_node()]
    } else {
        Vec::new()
    };
    while let Some(node) = pending_nodes.pop() {
        if node.kind() == "call_expression"
            && field(node, "function").is_some_and(|f| f.kind() == "import")
            && let Some(argument) = field(node, "arguments").and_then(first)
            && argument.kind() == "string"
        {
            let raw = file.text(argument);
            if let Some(request) = raw.get(1..raw.len().saturating_sub(1)) {
                match resolve_module(root, &file.path, request, aliases, packages, compiler_facts) {
                    ResolveOutcome::Resolved(resolved) => {
                        dynamic_imports.insert(request.to_owned(), resolved.clone());
                        if resolved != file.path {
                            imports.insert(resolved);
                        }
                    }
                    ResolveOutcome::ExternalConfirmed => {}
                    ResolveOutcome::Unresolved => {
                        diagnostics.push(Diagnostic {
                            code: "unresolved-import".into(),
                            message: request.into(),
                            location: Some(file.loc(argument)),
                        });
                    }
                    ResolveOutcome::FallbackUnhandled => {
                        push_fallback_diagnostic(&mut diagnostics, file, request, argument);
                    }
                }
            }
        }
        pending_nodes.extend(children(node));
    }
    if let Some(facts) = compiler_facts.filter(|facts| facts.in_program)
        && !file.path.ends_with(".css")
        && !installed_javascript_extension(Path::new(&file.path))
    {
        for (request, entry) in &facts.resolutions {
            if request.ends_with(".css") || request.ends_with(".json") {
                continue;
            }
            if let CompilerModuleResolution::File {
                path,
                is_declaration: _,
                is_external_library: _,
            } = entry
                && let Some(rel) = relative(root, path)
                && !path_in_node_modules(&rel)
                && rel != file.path
                && packages.allows_local(root, &file.path, &root.join(&rel))
                && imports.insert(rel.clone())
            {
                ordered_imports.push(rel);
            }
        }
    }
    if file.src.contains("require(") {
        let mut pending = vec![file.tree.root_node()];
        while let Some(node) = pending.pop() {
            if node.kind() == "call_expression"
                && field(node, "function").is_some_and(|function| {
                    function.kind() == "identifier" && file.text(function) == "require"
                })
                && let Some(argument) = field(node, "arguments").and_then(first)
                && argument.kind() == "string"
            {
                let raw = file.text(argument);
                if let Some(request) = raw.get(1..raw.len().saturating_sub(1))
                    && request.ends_with(".json")
                {
                    if let Some(module) = read_json_module_with_compiler(
                        root,
                        &file.path,
                        request,
                        aliases,
                        packages,
                        compiler_facts,
                    ) {
                        json_modules.insert(format!("require:{request}"), module);
                    } else {
                        unresolved_json = true;
                    }
                }
            }
            pending.extend(children(node));
        }
    }
    ImportScan {
        imports,
        ordered_imports,
        bindings,
        binding_resolutions,
        diagnostics,
        reexports,
        dynamic_imports,
        unresolved_json,
        json_modules,
        build_time_imports,
    }
}
