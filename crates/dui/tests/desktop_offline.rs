//! The desktop window is a process of its own. It learns of `--offline` only from its launcher.
#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, process::Command};

/// Regression: `dui --offline desktop` opened a window that downloaded images.
#[test]
fn the_window_is_offline_when_dui_is() {
    let home = tempfile::tempdir().expect("a home");
    let window = home.path().join("window");
    fs::write(
        &window,
        "#!/bin/sh\necho \"{\\\"offline\\\":\\\"$DUI_OFFLINE\\\"}\"\n",
    )
    .expect("a window");
    fs::set_permissions(&window, fs::Permissions::from_mode(0o755)).expect("a program");
    let shown = |options: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .args(options)
            .args(["desktop", "--no-execute"])
            .env("HOME", home.path())
            .env("DUI_DESKTOP_BIN", &window)
            .env_remove("DUI_OFFLINE")
            .output()
            .expect("dui");
        assert!(output.status.success(), "{output:?}");
        let shown: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
        shown["offline"].clone()
    };
    assert_eq!(shown(&["--offline"]), "1");
    assert_eq!(shown(&[]), "");
}
