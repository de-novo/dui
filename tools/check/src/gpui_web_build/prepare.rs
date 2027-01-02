//! Toolchain preparation requested by the source installer only.
use super::{Result, TRUNK, invoke};
use std::{fs, path::Path, process::Command};

fn wasm_target(root: &Path) -> bool {
    let libs = invoke(
        root,
        "rustc",
        &[
            "--print",
            "target-libdir",
            "--target",
            "wasm32-unknown-unknown",
        ],
    );
    libs.status == 0
        && fs::read_dir(libs.stdout.trim()).is_ok_and(|entries| {
            entries.flatten().any(|entry| {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                name.starts_with("libstd-") && name.ends_with(".rlib")
            })
        })
}

pub(super) fn tools(root: &Path, temporary: &Path) -> Result {
    if !wasm_target(root) {
        eprintln!("dui: adding wasm32-unknown-unknown to the active Rust toolchain");
        let target = Command::new("rustup")
            .args(["target", "add", "wasm32-unknown-unknown"])
            .current_dir(root)
            .status();
        if !target.is_ok_and(|s| s.success()) || !wasm_target(root) {
            return Err("install the wasm32-unknown-unknown Rust target or set DUI_GPUI_WEB_DIR to a built GPUI viewer".into());
        }
    }
    let trunk = invoke(root, "trunk", &["--version"]);
    if trunk.status != 0 || trunk.stdout.split_whitespace().last() != Some(TRUNK) {
        eprintln!("dui: installing temporary Trunk {TRUNK} for the GPUI viewer");
        let status = Command::new("cargo")
            .current_dir(root)
            .args([
                "install",
                "trunk",
                "--version",
                &format!("={TRUNK}"),
                "--locked",
                "--root",
            ])
            .arg(temporary)
            .status()?;
        if !status.success() {
            return Err(format!(
                "install Trunk {TRUNK} or set DUI_GPUI_WEB_DIR to a built GPUI viewer"
            )
            .into());
        }
    }
    Ok(())
}
