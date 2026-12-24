//! Resolves a module request with the compiler's answer, or by the same rules without it.

use super::{
    aliases::{Alias, aliased_paths, importer_aliases, uses_alias},
    installed_packages::{
        installed_relative_javascript, installed_script, is_framework_host_binding,
    },
    module_paths::{
        installed_javascript_extension, module_candidates_for, path_in_node_modules, relative,
    },
};
use crate::workspace_package::WorkspacePackages;
use dui_ports::{CompilerFileFacts, CompilerModuleResolution};
use std::{collections::BTreeMap, path::Path};

/// Recheck a message namespace against the same authored source the mapper
/// would select. A bare request must also be an explicit first-party export.
pub(crate) fn message_import(
    root: &Path,
    from: &str,
    request: &str,
    packages: &mut WorkspacePackages,
) -> Option<String> {
    let importer = Importer {
        root,
        path: from,
        aliases: &[],
    };
    if request.starts_with("./") || request.starts_with("../") {
        return importer.resolve(request, packages);
    }
    let target = packages.resolve(root, from, request)?;
    let aliases = importer_aliases(root, from, &mut BTreeMap::new());
    let importer = Importer {
        aliases: &aliases,
        ..importer
    };
    if uses_alias(request, &aliases) || importer.resolve(request, packages)? != target {
        return None;
    }
    Some(target)
}

/// The file whose requests are resolved.
#[derive(Clone, Copy)]
pub(super) struct Importer<'a> {
    pub(super) root: &'a Path,
    pub(super) path: &'a str,
    pub(super) aliases: &'a [Alias],
}

pub(super) enum ResolveOutcome {
    Resolved(String),
    ExternalConfirmed,
    Unresolved,
    FallbackUnhandled,
}

impl Importer<'_> {
    pub(super) fn is_installed(&self) -> bool {
        self.path.contains("node_modules/")
    }

    /// Whether the request can only mean a file of the project.
    pub(super) fn names_project_file(&self, request: &str) -> bool {
        request.starts_with('.') || uses_alias(request, self.aliases)
    }

    pub(super) fn resolve(
        &self,
        request: &str,
        packages: &mut WorkspacePackages,
    ) -> Option<String> {
        let Self {
            root,
            path: from,
            aliases,
        } = *self;
        let bases = if request.starts_with('.') {
            if self.is_installed() {
                return installed_relative_javascript(root, from, request);
            }
            let path = root.join(Path::new(from).parent()?).join(request);
            if path.extension().is_some_and(|ext| ext == "js") {
                return self.authored_script(&path, packages);
            }
            vec![path]
        } else {
            let mut bases = aliased_paths(request, aliases);
            bases.push(root.join(request));
            bases
        };
        bases
            .into_iter()
            .flat_map(|path| module_candidates_for(path, self.is_installed()))
            .filter(|p| {
                matches!(
                    p.extension().and_then(|x| x.to_str()),
                    Some("tsx" | "ts" | "css")
                ) || installed_javascript_extension(p)
            })
            .filter_map(|p| relative(root, &p))
            .find(|p| packages.allows_local(root, from, &root.join(p)))
            .or_else(|| self.workspace_source(request, packages))
            .or_else(|| {
                (!from.ends_with(".css") && !request.starts_with('.'))
                    .then(|| installed_script(root, from, request))
                    .flatten()
            })
    }

    /// Explicit emitted names only select a same-stem authored implementation.
    /// Declarations have no render tree, and dotted names keep their other suffixes.
    fn authored_script(&self, emitted: &Path, packages: &mut WorkspacePackages) -> Option<String> {
        ["ts", "tsx"]
            .map(|ext| emitted.with_extension(ext))
            .into_iter()
            .filter(|candidate| !candidate.to_string_lossy().ends_with(".d.ts"))
            .find_map(|candidate| relative(self.root, &candidate))
            .filter(|p| packages.allows_local(self.root, self.path, &self.root.join(p)))
    }

    fn workspace_source(&self, request: &str, packages: &mut WorkspacePackages) -> Option<String> {
        packages
            .resolve(self.root, self.path, request)
            .filter(|p| packages.allows_local(self.root, self.path, &self.root.join(p)))
    }

    /// Resolve a request and tell a missing project file from a package that has no source here.
    pub(super) fn resolve_module(
        &self,
        request: &str,
        packages: &mut WorkspacePackages,
        compiler_facts: Option<&CompilerFileFacts>,
    ) -> ResolveOutcome {
        let in_program = compiler_facts.filter(|facts| facts.in_program);
        let is_stylesheet = self.path.ends_with(".css") || request.ends_with(".css");
        if !is_stylesheet && let Some(entry) = in_program.and_then(|f| f.resolutions.get(request)) {
            return match entry {
                CompilerModuleResolution::File {
                    path,
                    is_declaration,
                    is_external_library: _,
                } => self.compiler_file(request, path, *is_declaration, packages),
                CompilerModuleResolution::Ambient => ResolveOutcome::ExternalConfirmed,
                CompilerModuleResolution::Unresolved { matches_paths } => {
                    self.missing_for_compiler(request, *matches_paths)
                }
            };
        }
        if let Some(target) = self.resolve(request, packages) {
            return ResolveOutcome::Resolved(target);
        }
        let is_known_external = self.path.ends_with(".css")
            || self.is_installed()
            || if is_stylesheet {
                in_program.is_some()
            } else {
                is_framework_host_binding(request)
            };
        if self.names_project_file(request) {
            ResolveOutcome::Unresolved
        } else if is_known_external {
            ResolveOutcome::ExternalConfirmed
        } else {
            ResolveOutcome::FallbackUnhandled
        }
    }

    /// The file the compiler chose. Its canonical path distinguishes third-party node_modules
    /// packages from first-party workspace packages symlinked through node_modules.
    fn compiler_file(
        &self,
        request: &str,
        path: &Path,
        is_declaration: bool,
        packages: &mut WorkspacePackages,
    ) -> ResolveOutcome {
        let project_file = relative(self.root, path).filter(|rel| !path_in_node_modules(rel));
        if let Some(rel) = project_file {
            if is_declaration
                && !request.starts_with('.')
                && let Some(source) = self.workspace_source(request, packages)
            {
                return ResolveOutcome::Resolved(source);
            }
            return if packages.allows_local(self.root, self.path, &self.root.join(&rel)) {
                ResolveOutcome::Resolved(rel)
            } else {
                ResolveOutcome::Unresolved
            };
        }
        let installed = if request.starts_with('.') {
            installed_relative_javascript(self.root, self.path, request)
        } else if is_framework_host_binding(request) {
            None
        } else {
            installed_script(self.root, self.path, request)
        };
        installed.map_or(ResolveOutcome::ExternalConfirmed, ResolveOutcome::Resolved)
    }

    /// A request the compiler could not resolve may still name installed JavaScript.
    fn missing_for_compiler(&self, request: &str, matches_paths: bool) -> ResolveOutcome {
        if self.is_installed() && request.starts_with('.') {
            return installed_relative_javascript(self.root, self.path, request)
                .map_or(ResolveOutcome::Unresolved, ResolveOutcome::Resolved);
        }
        if matches_paths || self.names_project_file(request) {
            return ResolveOutcome::Unresolved;
        }
        if is_framework_host_binding(request) || self.is_installed() {
            return ResolveOutcome::ExternalConfirmed;
        }
        installed_script(self.root, self.path, request)
            .map_or(ResolveOutcome::ExternalConfirmed, ResolveOutcome::Resolved)
    }
}
