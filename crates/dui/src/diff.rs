//! Owns finding the runs to compare, by directory or by branch, and comparing them.

use crate::{archive, sqlite_store::SqliteStore};
use dui_ports::{Reply, failure};
use std::path::Path;

pub use dui_app::diff::changed_since_summary;

pub use dui_app::diff::Mode;
pub fn mode(regressions_only: bool, overlay_dir: Option<&Path>) -> Mode<'_> {
    if regressions_only {
        Mode::RegressionsOnly
    } else {
        Mode::Visual {
            overlay_dir,
            include_pixels: true,
        }
    }
}

pub fn compare(before: &Path, after: &Path, mode: Mode<'_>) -> Reply {
    let store = archive::home_dir()
        .ok()
        .and_then(|home| SqliteStore::open(&home).ok().map(|(s, _)| s));
    dui_app::diff::compare_archives(store.as_ref(), before, after, mode)
}

pub fn compare_with_options(
    before: &Path,
    after: &Path,
    overlay_dir: Option<&Path>,
    include_pixels: bool,
) -> Reply {
    compare(
        before,
        after,
        Mode::Visual {
            overlay_dir,
            include_pixels,
        },
    )
}

pub fn compare_branches(
    project: &Path,
    base_branch: &str,
    head_branch: Option<&str>,
    mode: Mode,
) -> Reply {
    let prov = archive::provenance(project)?;
    let project_id_str = prov["projectId"]
        .as_str()
        .ok_or_else(|| failure(2, "could not resolve project identity"))?;
    let resolved_head = head_branch
        .map(str::to_owned)
        .or_else(|| prov["branch"].as_str().map(str::to_owned))
        .ok_or_else(|| {
            failure(
                2,
                "could not determine current git branch; pass --head BRANCH",
            )
        })?;
    let home = archive::home_dir()?;
    let (store, _) = SqliteStore::open(&home).map_err(|e| failure(3, &e.to_string()))?;
    dui_app::diff::compare_branch_runs(
        &store,
        &home,
        project_id_str,
        (base_branch, &resolved_head),
        prov["app"].as_str(),
        mode,
    )
}
