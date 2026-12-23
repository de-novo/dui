//! Finds the Rust toolchain, builds a GPUI fixture with it and reads the versions it used.

use crate::failure;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::Ordering,
};

pub(crate) fn select_toolchain() -> Option<String> {
    if let Ok(tc) = env::var("DUI_RUST_TOOLCHAIN")
        && !tc.trim().is_empty()
    {
        return Some(tc);
    }
    let active = Command::new("rustc").arg("--version").output().ok()?;
    let active_ver = String::from_utf8_lossy(&active.stdout);
    if rustc_minor_at_least(&active_ver, 96) {
        return None;
    }
    let list = Command::new("rustup")
        .args(["toolchain", "list"])
        .output()
        .ok()?;
    if !list.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&list.stdout);
    let mut best: Option<(u32, String)> = None;
    for line in stdout.lines() {
        let name = line.split_whitespace().next().unwrap_or("");
        if let Some(minor) = parse_toolchain_minor(name)
            && minor >= 96
            && best.as_ref().is_none_or(|(m, _)| minor > *m)
        {
            best = Some((minor, name.to_owned()));
        }
    }
    best.map(|(_, name)| name)
}

fn rustc_minor_at_least(version_line: &str, min_minor: u32) -> bool {
    let token = version_line.split_whitespace().nth(1).unwrap_or("");
    let mut parts = token.split('.');
    let major: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    major > 1 || (major == 1 && minor >= min_minor)
}

fn parse_toolchain_minor(name: &str) -> Option<u32> {
    let ver = name.split('-').next()?;
    let mut parts = ver.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    (major == 1).then_some(minor)
}

fn cargo_cmd(toolchain: Option<&str>) -> Command {
    let mut cmd = Command::new("cargo");
    if let Some(tc) = toolchain {
        cmd.env("RUSTUP_TOOLCHAIN", tc);
    }
    cmd
}

pub(crate) fn rustc_version(toolchain: Option<&str>) -> String {
    let mut cmd = Command::new("rustc");
    if let Some(tc) = toolchain {
        cmd.env("RUSTUP_TOOLCHAIN", tc);
    }
    cmd.arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_else(|| "unknown".to_owned())
}

pub(super) fn cargo_version(toolchain: Option<&str>) -> String {
    cargo_cmd(toolchain)
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_else(|| "unknown".to_owned())
}

fn package_name_from_manifest(project: &Path) -> Result<String, (u8, Value)> {
    let raw = fs::read_to_string(project.join("Cargo.toml"))
        .map_err(|e| failure(2, &format!("missing Cargo.toml: {e}")))?;
    let mut in_pkg = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_pkg = trimmed == "[package]";
            continue;
        }
        if in_pkg
            && let Some(rest) = trimmed.strip_prefix("name")
            && let Some(val) = rest.trim().strip_prefix('=')
        {
            let cleaned = val.trim().trim_matches('"');
            if !cleaned.is_empty() {
                return Ok(cleaned.to_owned());
            }
        }
    }
    Err(failure(2, "Cargo.toml missing [package] name"))
}

pub(crate) fn lockfile_versions(project: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(raw) = fs::read_to_string(project.join("Cargo.lock")) else {
        return out;
    };
    let mut name: Option<String> = None;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed == "[[package]]" {
            name = None;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("name = ") {
            name = Some(rest.trim_matches('"').to_owned());
        } else if let Some(rest) = trimmed.strip_prefix("version = ")
            && let Some(pkg) = name.as_deref()
            && matches!(
                pkg,
                "gpui-kit" | "gpui-pre" | "gpui-base" | "gpui-component"
            )
        {
            out.insert(pkg.to_owned(), rest.trim_matches('"').to_owned());
        }
    }
    out
}

pub(crate) fn build_fixture(
    project: &Path,
    toolchain: Option<&str>,
) -> Result<PathBuf, (u8, Value)> {
    crate::host::HOST_BUILDS.fetch_add(1, Ordering::Relaxed);
    let bin_name = package_name_from_manifest(project)?;
    let bin_path = project.join("target").join("debug").join(&bin_name);
    let manifest_path = project.join("Cargo.toml");
    let status = cargo_cmd(toolchain)
        .arg("build")
        .arg("--manifest-path")
        .arg(&manifest_path)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| failure(3, &format!("failed to invoke cargo: {e}")))?;
    if !status.status.success() {
        let stderr = String::from_utf8_lossy(&status.stderr);
        return Err(failure(
            3,
            &format!("gpui fixture build failed: {}", stderr.trim()),
        ));
    }
    if !bin_path.is_file() {
        return Err(failure(
            3,
            &format!("expected gpui binary at {}", bin_path.display()),
        ));
    }
    Ok(bin_path)
}

#[cfg(test)]
mod tests {
    use super::{lockfile_versions, parse_toolchain_minor, rustc_minor_at_least};
    use std::path::Path;

    #[test]
    fn recognizes_toolchain_versions() {
        assert!(rustc_minor_at_least(
            "rustc 1.100.0 (0ef1bc386 2026-11-09)",
            96
        ));
        assert!(!rustc_minor_at_least(
            "rustc 1.93.1 (01f6ddf75 2026-02-11)",
            96
        ));
        assert_eq!(
            parse_toolchain_minor("1.100.0-aarch64-apple-darwin"),
            Some(100)
        );
        assert_eq!(parse_toolchain_minor("stable-aarch64-apple-darwin"), None);
    }

    #[test]
    fn reads_gpui_kit_and_gpui_pre_versions_from_fixture_lockfile() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/gpui-kit");
        let versions = lockfile_versions(&fixture);
        assert_eq!(versions.get("gpui-kit").map(String::as_str), Some("0.10.0"));
        assert!(
            versions
                .get("gpui-pre")
                .is_some_and(|v| v.starts_with("0.3.")),
            "expected gpui-pre 0.3.x in lockfile, got {versions:?}"
        );
    }
}
