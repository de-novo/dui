//! Prepare a build for the project's own Vite and read what it answers.
//! `adapters/vite/host.mts` receives the finished request and hands it over.
use crate::{Reply, failure, universal_web::Site};
use serde_json::{Map, Value, json};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};
use url::Url;

/// Directories that a build creates or that the staged copy links instead.
const NOT_STAGED: [&str; 9] = [
    "node_modules",
    ".git",
    ".output",
    ".nitro",
    ".tanstack",
    ".turbo",
    ".wrangler",
    "dist",
    "target",
];

fn io(error: impl std::fmt::Display) -> (u8, Value) {
    failure(3, &error.to_string())
}

/// The request for the host. `sources` are the probed sources by project path.
pub(super) fn request(project: &Path, manifest: &Path, work: &Path, sources: Value) -> Reply {
    let spec: Value = serde_json::from_slice(&fs::read(manifest).map_err(io)?).map_err(io)?;
    let app = resolve(project, spec["appRoot"].as_str().unwrap_or("."));
    if !app.starts_with(project) {
        return Err(failure(3, "appRoot must be inside project"));
    }
    let nitro = match spec["host"].as_str() {
        None | Some("" | "vite") => false,
        Some("nitro") => true,
        Some(host) => return Err(failure(3, &format!("unsupported host: {host}"))),
    };
    let Value::Object(sources) = sources else {
        return Err(failure(3, "invalid probed sources"));
    };
    let mut files: Map<String, Value> = Map::new();
    let cache = work.join("vite-cache");
    let mut request = json!({
        "vite": crate::vite_package::find(&app)
            .and_then(crate::vite_package::Vite::supported)
            .map_err(|error| failure(3, &error))?
            .manifest,
        "offlineFonts": spec["offlineFonts"],
        "result": work.join("result.json"),
    });
    if nitro {
        let stage = stage(project, &app, &work.join("workspace"), &spec).map_err(io)?;
        for (file, source) in &sources {
            if let Ok(inside) = resolve(project, file).strip_prefix(&app) {
                files.insert(text(&stage.join(inside)), source.clone());
            }
        }
        request["config"] = json!({
            "root": stage,
            "nitro": {"inlineDynamicImports": true},
            "cacheDir": cache,
            "logLevel": "warn",
        });
        let preload = spec["mockPreload"].as_str().filter(|path| !path.is_empty());
        let beside = manifest.parent().unwrap_or(project);
        request["nitro"] = json!({
            "directory": stage,
            "environment": spec["hostEnv"],
            "preload": preload.map(|path| resolve(beside, path)),
            "server": stage.join(".output/server/index.mjs"),
        });
    } else {
        request["config"] = json!({
            "root": app,
            "cacheDir": cache,
            "build": {"outDir": work.join("dist"), "emptyOutDir": true},
        });
    }
    for (file, source) in sources {
        files.insert(text(&resolve(project, &file)), source);
    }
    request["sources"] = files.into();
    Ok(request)
}

/// The built site, once the host reports the base path of the project's configuration.
pub(super) fn site(work: &Path) -> Result<Site, (u8, Value)> {
    let result: Value =
        serde_json::from_slice(&fs::read(work.join("result.json")).map_err(io)?).map_err(io)?;
    let base = Url::parse("http://localhost/")
        .and_then(|origin| origin.join(result["base"].as_str().unwrap_or("/")))
        .map_err(io)?;
    Ok(Site::Built {
        root: work.join("dist"),
        base: base.path().to_owned(),
    })
}

/// Copy the app, because a framework build may regenerate routes and server assets beside it.
/// Packages and workspace files are linked at every level up to the project.
fn stage(project: &Path, app: &Path, tree: &Path, spec: &Value) -> std::io::Result<PathBuf> {
    let place = |dir: &Path| tree.join(dir.strip_prefix(project).unwrap_or(Path::new("")));
    let stage = place(app);
    copy(app, &stage)?;
    for dir in app.ancestors() {
        let staged = place(dir);
        fs::create_dir_all(&staged)?;
        let extra = spec["workspaceLinks"].as_array().filter(|_| dir == project);
        let extra = extra.into_iter().flatten().filter_map(Value::as_str);
        for name in ["package.json", "node_modules"].into_iter().chain(extra) {
            let (from, to) = (dir.join(name), staged.join(name));
            if from.exists() && !to.exists() {
                link(&from, &to)?;
            }
        }
        if dir == project {
            break;
        }
    }
    Ok(stage)
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let shown = name.to_string_lossy();
        if NOT_STAGED.contains(&shown.as_ref()) || shown.starts_with(".env") {
            continue;
        }
        let (source, target) = (entry.path(), to.join(&name));
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy(&source, &target)?;
        } else if kind.is_symlink() {
            let points_to = fs::read_link(&source)?;
            link(&normalize(&from.join(points_to)), &target)?;
        } else {
            fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(from, to)
}

#[cfg(windows)]
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::os::windows::fs::symlink_dir(from, to)
    } else {
        std::os::windows::fs::symlink_file(from, to)
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn resolve(root: &Path, path: &str) -> PathBuf {
    normalize(&root.join(path))
}

/// Remove `.` and `..` without touching the file system.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => out.push(part),
        }
    }
    out
}

#[cfg(test)]
mod tests;
