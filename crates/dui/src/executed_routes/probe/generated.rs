//! Sources that only the build writes, such as a generated route tree that is not in version
//! control. The guard of the build keeps them out of the project, so the static read of the
//! sources had no such file.
use dui_core::source_model as sm;
use std::{
    collections::BTreeSet,
    path::{Component, Path, PathBuf},
};

const FOLDER_LIMIT: usize = 10_000;

/// The place in `directory` for what the build wrote to `project`. `writes.rs` of the route bridge
/// uses the same.
fn redirected(directory: &Path, project: &Path) -> PathBuf {
    let name = project.to_string_lossy().replace(':', "");
    directory
        .join("written")
        .join(name.trim_start_matches(['/', '\\']))
}

fn is_source(path: &Path) -> bool {
    let name = path.to_string_lossy();
    !name.ends_with(".d.ts")
        && [".ts", ".tsx", ".js", ".jsx", ".mts", ".mjs"]
            .iter()
            .any(|end| name.ends_with(end))
}

/// The path without `.` and `..`, as the import in `file` means it. An alias keeps its end only.
fn imported(file: &str, request: &str) -> Option<PathBuf> {
    if !request.starts_with('.') {
        return request.split_once('/').map(|(_, rest)| PathBuf::from(rest));
    }
    let mut path = Path::new(file).parent()?.to_path_buf();
    for part in Path::new(request).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                path.pop();
            }
            Component::Normal(name) => path.push(name),
            Component::Prefix(_) | Component::RootDir => return None,
        }
    }
    Some(path)
}

/// A source that the build wrote and the project lacks.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::executed_routes) struct Generated {
    pub(in crate::executed_routes) path: String,
    /// Whether a source of the project imports it by name.
    pub(in crate::executed_routes) is_imported: bool,
}

pub(super) fn missing(
    directory: &Path,
    project: &Path,
    source_root: &Path,
    model: &sm::SourceModel,
) -> Vec<Generated> {
    let wanted: Vec<_> = (model.diagnostics.iter())
        .filter(|one| one.code == "unresolved-import")
        .filter_map(|one| imported(&one.location.as_ref()?.file, &one.message))
        .collect();
    let written = redirected(directory, project);
    let mut found = BTreeSet::new();
    let mut folders = vec![written.clone()];
    let mut left = FOLDER_LIMIT;
    while let Some(folder) = folders.pop() {
        let Some(rest) = left.checked_sub(1) else {
            break;
        };
        left = rest;
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(path);
                continue;
            }
            let Ok(inside) = path.strip_prefix(&written) else {
                continue;
            };
            let place = project.join(inside);
            let shown = place.strip_prefix(source_root).unwrap_or(inside);
            let is_wanted = |import: &PathBuf| {
                shown.with_extension("").ends_with(import) || shown.ends_with(import)
            };
            if is_source(inside) && !place.exists() {
                found.insert(Generated {
                    path: shown.to_string_lossy().replace('\\', "/"),
                    is_imported: wanted.iter().any(is_wanted),
                });
            }
        }
    }
    found.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_import_names_the_file_that_it_means() {
        for (request, expected) in [
            ("./routeTree.gen", "src/routeTree.gen"),
            ("../gen/routes", "gen/routes"),
            ("@/routeTree.gen", "routeTree.gen"),
        ] {
            let path = imported("src/main.tsx", request);
            assert_eq!(path.as_deref(), Some(Path::new(expected)), "{request}");
        }
    }
}
