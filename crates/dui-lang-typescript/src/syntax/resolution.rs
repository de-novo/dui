//! Resolves a module request with the compiler's answer, or by the same rules without it.

use super::{
    aliases::{Alias, alias_match, importer_aliases, uses_alias},
    installed_packages::{
        installed_relative_javascript, installed_script, is_framework_host_binding,
    },
    module_paths::{
        installed_javascript_extension, module_candidates_for, path_in_node_modules, relative,
    },
};
use dui_ports::{CompilerFileFacts, CompilerModuleResolution};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

/// Recheck a message namespace against the same authored source the mapper
/// would select. A bare request must also be an explicit first-party export.
pub(crate) fn message_import(
    root: &Path,
    from: &str,
    request: &str,
    packages: &mut crate::workspace_package::WorkspacePackages,
) -> Option<String> {
    if request.starts_with("./") || request.starts_with("../") {
        return resolve(root, from, request, &[], packages);
    }
    let target = packages.resolve(root, from, request)?;
    let aliases = importer_aliases(root, from, &mut BTreeMap::new());
    if uses_alias(request, &aliases) || resolve(root, from, request, &aliases, packages)? != target
    {
        return None;
    }
    Some(target)
}

pub(super) fn resolve(
    root: &Path,
    from: &str,
    request: &str,
    aliases: &[Alias],
    packages: &mut crate::workspace_package::WorkspacePackages,
) -> Option<String> {
    let installed_javascript = from.contains("node_modules/");
    let mut bases = Vec::new();
    if request.starts_with('.') {
        if installed_javascript {
            return installed_relative_javascript(root, from, request);
        }
        let path = root.join(Path::new(from).parent()?).join(request);
        if path.extension().is_some_and(|ext| ext == "js") {
            // Explicit emitted names only select a same-stem authored implementation.
            // Declarations have no render tree, and dotted names keep their other suffixes.
            return ["ts", "tsx"]
                .map(|ext| path.with_extension(ext))
                .into_iter()
                .filter(|candidate| !candidate.to_string_lossy().ends_with(".d.ts"))
                .find_map(|candidate| relative(root, &candidate))
                .filter(|p| packages.allows_local(root, from, &root.join(p)));
        }
        bases.push(path);
    } else {
        for alias in aliases {
            let Some(matched) = alias_match(&alias.pattern, request) else {
                continue;
            };
            bases.extend(alias.replacements.iter().map(|target| {
                let text = target.to_string_lossy();
                if text.contains('*') {
                    PathBuf::from(text.replacen('*', matched, 1))
                } else {
                    target.clone()
                }
            }));
        }
        bases.push(root.join(request));
    }
    bases
        .into_iter()
        .flat_map(|path| module_candidates_for(path, installed_javascript))
        .filter(|p| {
            matches!(
                p.extension().and_then(|x| x.to_str()),
                Some("tsx" | "ts" | "css")
            ) || installed_javascript_extension(p)
        })
        .filter_map(|p| relative(root, &p))
        .find(|p| packages.allows_local(root, from, &root.join(p)))
        .or_else(|| {
            packages
                .resolve(root, from, request)
                .filter(|p| packages.allows_local(root, from, &root.join(p)))
        })
        .or_else(|| {
            (!from.ends_with(".css") && !request.starts_with('.'))
                .then(|| installed_script(root, from, request))
                .flatten()
        })
}

pub(super) enum ResolveOutcome {
    Resolved(String),
    ExternalConfirmed,
    Unresolved,
    FallbackUnhandled,
}

pub(super) fn resolve_module(
    root: &Path,
    from: &str,
    request: &str,
    aliases: &[Alias],
    packages: &mut crate::workspace_package::WorkspacePackages,
    compiler_facts: Option<&CompilerFileFacts>,
) -> ResolveOutcome {
    if from.ends_with(".css") {
        return match resolve(root, from, request, aliases, packages) {
            Some(target) => ResolveOutcome::Resolved(target),
            None if request.starts_with('.') || uses_alias(request, aliases) => {
                ResolveOutcome::Unresolved
            }
            None => ResolveOutcome::ExternalConfirmed,
        };
    }
    if request.ends_with(".css") {
        if let Some(target) = resolve(root, from, request, aliases, packages) {
            return ResolveOutcome::Resolved(target);
        }
        if let Some(facts) = compiler_facts.filter(|facts| facts.in_program)
            && matches!(
                facts.resolutions.get(request),
                Some(CompilerModuleResolution::Ambient | CompilerModuleResolution::File { .. })
            )
            && !request.starts_with('.')
            && !uses_alias(request, aliases)
        {
            return ResolveOutcome::ExternalConfirmed;
        }
        return if request.starts_with('.') || uses_alias(request, aliases) {
            ResolveOutcome::Unresolved
        } else if compiler_facts.is_some_and(|facts| facts.in_program)
            || from.contains("node_modules/")
        {
            ResolveOutcome::ExternalConfirmed
        } else {
            ResolveOutcome::FallbackUnhandled
        };
    }

    if let Some(facts) = compiler_facts.filter(|facts| facts.in_program)
        && let Some(entry) = facts.resolutions.get(request)
    {
        return match entry {
            CompilerModuleResolution::File {
                path,
                is_declaration,
                is_external_library: _,
            } => {
                // Canonical path distinguishes third-party node_modules packages from
                // first-party workspace packages symlinked through node_modules.
                let rel = relative(root, path);
                let is_node_module = rel.as_deref().is_none_or(path_in_node_modules);
                if !is_node_module {
                    let Some(rel) = rel else {
                        return ResolveOutcome::Unresolved;
                    };
                    if *is_declaration
                        && !request.starts_with('.')
                        && let Some(ws_source) = packages
                            .resolve(root, from, request)
                            .filter(|p| packages.allows_local(root, from, &root.join(p)))
                    {
                        return ResolveOutcome::Resolved(ws_source);
                    }
                    if packages.allows_local(root, from, &root.join(&rel)) {
                        ResolveOutcome::Resolved(rel)
                    } else {
                        ResolveOutcome::Unresolved
                    }
                } else if from.contains("node_modules/") && request.starts_with('.') {
                    if let Some(js_rel) = installed_relative_javascript(root, from, request) {
                        ResolveOutcome::Resolved(js_rel)
                    } else {
                        ResolveOutcome::ExternalConfirmed
                    }
                } else if is_framework_host_binding(request) {
                    ResolveOutcome::ExternalConfirmed
                } else if !request.starts_with('.')
                    && let Some(js_rel) = installed_script(root, from, request)
                {
                    ResolveOutcome::Resolved(js_rel)
                } else {
                    ResolveOutcome::ExternalConfirmed
                }
            }
            CompilerModuleResolution::Ambient => ResolveOutcome::ExternalConfirmed,
            CompilerModuleResolution::Unresolved { matches_paths } => {
                if from.contains("node_modules/") && request.starts_with('.') {
                    if let Some(js_rel) = installed_relative_javascript(root, from, request) {
                        return ResolveOutcome::Resolved(js_rel);
                    }
                    return ResolveOutcome::Unresolved;
                }
                if request.starts_with('.') || *matches_paths || uses_alias(request, aliases) {
                    return ResolveOutcome::Unresolved;
                }
                if is_framework_host_binding(request) || from.contains("node_modules/") {
                    return ResolveOutcome::ExternalConfirmed;
                }
                if let Some(js_rel) = installed_script(root, from, request) {
                    return ResolveOutcome::Resolved(js_rel);
                }
                ResolveOutcome::ExternalConfirmed
            }
        };
    }

    match resolve(root, from, request, aliases, packages) {
        Some(target) => ResolveOutcome::Resolved(target),
        None if request.starts_with('.') || uses_alias(request, aliases) => {
            ResolveOutcome::Unresolved
        }
        None if is_framework_host_binding(request) || from.contains("node_modules/") => {
            ResolveOutcome::ExternalConfirmed
        }
        None => ResolveOutcome::FallbackUnhandled,
    }
}
