//! Reads JSON objects that a file imports or requires.

use super::{
    File, JsonModule,
    aliases::{Alias, alias_match},
};
use dui_ports::{CompilerFileFacts, CompilerModuleResolution};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

const JSON_MODULE_LIMIT: u64 = 1_048_576;

/// A static `.json` module inside the project. Dynamic specifiers and files outside the root are absent.
fn read_json_module(
    root: &Path,
    from: &str,
    request: &str,
    aliases: &[Alias],
    packages: &mut crate::workspace_package::WorkspacePackages,
) -> Option<JsonModule> {
    if !request.ends_with(".json")
        || request.contains("${")
        || request.contains('\0')
        || request.is_empty()
    {
        return None;
    }
    let mut bases = Vec::new();
    if request.starts_with('.') {
        bases.push(root.join(Path::new(from).parent()?).join(request));
    } else {
        let mut aliased = false;
        for alias in aliases {
            let Some(matched) = alias_match(&alias.pattern, request) else {
                continue;
            };
            aliased = true;
            bases.extend(alias.replacements.iter().map(|target| {
                let text = target.to_string_lossy();
                if text.contains('*') {
                    PathBuf::from(text.replacen('*', matched, 1))
                } else {
                    target.clone()
                }
            }));
        }
        if !aliased {
            return None;
        }
    }
    let root_canon = root.canonicalize().ok()?;
    for base in bases {
        if base.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let absolute = base.canonicalize().ok()?;
        if !absolute.starts_with(&root_canon) || !packages.allows_local(root, from, &absolute) {
            continue;
        }
        let meta = fs::metadata(&absolute).ok()?;
        if !meta.is_file() || meta.len() > JSON_MODULE_LIMIT {
            continue;
        }
        let bytes = fs::read(&absolute).ok()?;
        let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        if !value.is_object() {
            continue;
        }
        let path = absolute
            .strip_prefix(&root_canon)
            .ok()?
            .to_str()?
            .replace(std::path::MAIN_SEPARATOR, "/");
        return Some(JsonModule {
            path,
            sha256: format!("{:x}", Sha256::digest(&bytes)),
            value,
        });
    }
    None
}

pub(crate) fn json_modules_current(root: &Path, file: &File) -> bool {
    !file.unresolved_json
        && file.json_modules.values().all(|module| {
            let path = root.join(&module.path);
            if !path.canonicalize().is_ok_and(|p| p.starts_with(root))
                || !fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= JSON_MODULE_LIMIT)
            {
                return false;
            }
            fs::read(path)
                .ok()
                .is_some_and(|bytes| format!("{:x}", Sha256::digest(bytes)) == module.sha256)
        })
}

fn read_json_at(
    root: &Path,
    from: &str,
    path: &Path,
    packages: &mut crate::workspace_package::WorkspacePackages,
) -> Option<JsonModule> {
    if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
        return None;
    }
    let root_canon = root.canonicalize().ok()?;
    let absolute = path.canonicalize().ok()?;
    if !absolute.starts_with(&root_canon) || !packages.allows_local(root, from, &absolute) {
        return None;
    }
    let meta = fs::metadata(&absolute).ok()?;
    if !meta.is_file() || meta.len() > JSON_MODULE_LIMIT {
        return None;
    }
    let bytes = fs::read(&absolute).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    if !value.is_object() {
        return None;
    }
    let rel = absolute
        .strip_prefix(&root_canon)
        .ok()?
        .to_str()?
        .replace(std::path::MAIN_SEPARATOR, "/");
    Some(JsonModule {
        path: rel,
        sha256: format!("{:x}", Sha256::digest(&bytes)),
        value,
    })
}

pub(super) fn read_json_module_with_compiler(
    root: &Path,
    from: &str,
    request: &str,
    aliases: &[Alias],
    packages: &mut crate::workspace_package::WorkspacePackages,
    compiler_facts: Option<&CompilerFileFacts>,
) -> Option<JsonModule> {
    if let Some(facts) = compiler_facts.filter(|facts| facts.in_program)
        && let Some(CompilerModuleResolution::File { path, .. }) = facts.resolutions.get(request)
        && let Some(module) = read_json_at(root, from, path, packages)
    {
        return Some(module);
    }
    read_json_module(root, from, request, aliases, packages)
}
