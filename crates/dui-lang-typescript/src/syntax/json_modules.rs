//! Reads JSON objects that a file imports or requires.

use super::{File, JsonModule, aliases::aliased_paths, resolution::Importer};
use crate::workspace_package::WorkspacePackages;
use dui_ports::{CompilerFileFacts, CompilerModuleResolution};
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

const JSON_MODULE_LIMIT: u64 = 1_048_576;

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

pub(super) fn read_json_module(
    importer: Importer<'_>,
    request: &str,
    packages: &mut WorkspacePackages,
    compiler_facts: Option<&CompilerFileFacts>,
) -> Option<JsonModule> {
    if let Some(facts) = compiler_facts.filter(|facts| facts.in_program)
        && let Some(CompilerModuleResolution::File { path, .. }) = facts.resolutions.get(request)
        && let Ok(Some(module)) = json_module_at(importer, path, packages)
    {
        return Some(module);
    }
    read_declared_json_module(importer, request, packages)
}

/// A static `.json` module inside the project. Dynamic specifiers and files outside the root are absent.
fn read_declared_json_module(
    importer: Importer<'_>,
    request: &str,
    packages: &mut WorkspacePackages,
) -> Option<JsonModule> {
    if !request.ends_with(".json") || request.contains("${") || request.contains('\0') {
        return None;
    }
    let paths = if request.starts_with('.') {
        let directory = Path::new(importer.path).parent()?;
        vec![importer.root.join(directory).join(request)]
    } else {
        aliased_paths(request, importer.aliases)
    };
    for path in paths {
        if let Some(module) = json_module_at(importer, &path, packages).ok()? {
            return Some(module);
        }
    }
    None
}

/// The object in a JSON file, or `None` for a file that is not a usable module of the project.
fn json_module_at(
    importer: Importer<'_>,
    path: &Path,
    packages: &mut WorkspacePackages,
) -> io::Result<Option<JsonModule>> {
    if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
        return Ok(None);
    }
    let root = importer.root.canonicalize()?;
    let absolute = path.canonicalize()?;
    let Ok(inside) = absolute.strip_prefix(&root) else {
        return Ok(None);
    };
    if !packages.allows_local(importer.root, importer.path, &absolute) {
        return Ok(None);
    }
    let meta = fs::metadata(&absolute)?;
    if !meta.is_file() || meta.len() > JSON_MODULE_LIMIT {
        return Ok(None);
    }
    let bytes = fs::read(&absolute)?;
    let value: serde_json::Value = serde_json::from_slice(&bytes)?;
    if !value.is_object() {
        return Ok(None);
    }
    let path = inside
        .to_str()
        .ok_or(io::ErrorKind::InvalidData)?
        .replace(std::path::MAIN_SEPARATOR, "/");
    Ok(Some(JsonModule {
        path,
        sha256: format!("{:x}", Sha256::digest(&bytes)),
        value,
    }))
}
