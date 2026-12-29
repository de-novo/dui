//! Prepare an opted-in project with the same profile on both revisions.
use super::isolated;
use serde_json::Value;
use std::{
    fs::{self, File},
    io::{Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Command,
};

const PROFILES: &str = include_str!("../../../../scripts/pr-capture-profiles.json");

fn run(command: &mut Command, label: &str) -> Result<(), String> {
    let status = command.status().map_err(|e| format!("{label}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{label} failed with {status}"))
    }
}

fn npm(project: &Path, stage: &Path, args: &[&str]) -> Result<(), String> {
    let mut command = isolated("npm", stage);
    command.current_dir(project).args(args);
    #[cfg(test)]
    command.env("npm_config_offline", "true");
    run(&mut command, &format!("npm {}", args.join(" ")))
}

// checkout-index takes paths relative to the project but writes the repository
// prefix under client/. Keep NUL delimiters and the index's contents and modes.
fn checkout(project: &Path, stage: &Path) -> Result<PathBuf, String> {
    let root = stage.join("client");
    let mut inputs = tempfile::tempfile_in(stage).map_err(|e| e.to_string())?;
    run(
        isolated("git", stage)
            .current_dir(project)
            .args(["ls-files", "-z"])
            .stdout(inputs.try_clone().map_err(|e| e.to_string())?),
        "git ls-files",
    )?;
    inputs.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut prefix = std::ffi::OsString::from("--prefix=");
    prefix.push(&root);
    prefix.push(std::path::MAIN_SEPARATOR_STR);
    run(
        isolated("git", stage)
            .current_dir(project)
            .arg("checkout-index")
            .arg(prefix)
            .args(["-z", "--stdin"])
            .stdin(inputs),
        "git checkout-index",
    )?;
    Ok(root)
}

fn selected(project: &Path, stage: &Path) -> Result<Option<PathBuf>, String> {
    let file = project.join("dui.capture.json");
    let profile = file
        .try_exists()
        .map_err(|e| e.to_string())?
        .then_some(file);
    if !project.join("package.json").is_file() {
        return Ok(profile);
    }
    npm(project, stage, &["ci", "--no-audit", "--no-fund"])?;
    let default = project.join("dui.json");
    let manifest = profile.as_ref().unwrap_or(&default);
    if manifest.try_exists().map_err(|e| e.to_string())? {
        let file = File::open(manifest).map_err(|e| e.to_string())?;
        let spec: Value = serde_json::from_reader(file).map_err(|e| e.to_string())?;
        let command = matches!(&spec["command"], Value::Array(_))
            || spec["command"].as_str().is_some_and(|s| !s.is_empty());
        if command && spec["url"].as_str().is_none_or(str::is_empty) {
            npm(project, stage, &["run", "build", "--if-present"])?;
        }
    }
    Ok(profile)
}

pub(super) fn prepare(
    project: &Path,
    app: &str,
    stage: &Path,
    host: &Path,
) -> Result<Option<PathBuf>, String> {
    let mut profiles: Value = serde_json::from_str(PROFILES).map_err(|e| e.to_string())?;
    let Some(spec) = profiles.get_mut(app) else {
        return selected(project, stage);
    };
    let copy = checkout(project, stage)?.join(app);
    npm(&copy, stage, &["ci", "--no-audit", "--no-fund"])?;
    npm(&copy, stage, &["run", "build"])?;
    let command = [host, Path::new("--serve"), &copy].map(|path| path.to_str());
    if command.iter().any(Option::is_none) {
        return Err("The capture command needs UTF-8 paths".into());
    }
    spec["host"] = Value::from("command");
    spec["command"] = serde_json::to_value(command).map_err(|e| e.to_string())?;
    let profile = stage.join("dui.capture.json");
    fs::write(&profile, spec.to_string()).map_err(|e| e.to_string())?;
    Ok(Some(profile))
}
