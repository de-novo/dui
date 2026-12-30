//! The installed Vite host starts our scanner between builds. All three
//! operations belong to the same process tree and share its CPU and wall limits.
use crate::browserless_execution::{node_program, run_bounded};
use dui_render_browserless::node;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

pub(crate) const SCAN: &str = "--dui-route-inputs";
/// The CPU time of both builds together. An application with a compiler among its plugins needs
/// about half of it.
const BUILD_TIME: Duration = Duration::from_secs(90);
const COMPLETED: &[u8] = b"\x1edui:route-probe:completed";

/// Run in the temporary directory. Publish the response only after a full scan.
pub(crate) fn scan() -> Result<(), String> {
    super::scan::run(std::io::stdin().lock())
}

fn scanner_command(command: &mut Command) -> Result<(), String> {
    // On Linux the original binary may have been replaced during a live run.
    #[cfg(target_os = "linux")]
    command.arg(format!("/proc/{}/exe", std::process::id()));
    #[cfg(not(target_os = "linux"))]
    command.arg(std::env::current_exe().map_err(|e| e.to_string())?);
    #[cfg(not(test))]
    command.arg(SCAN);
    // The unit-test executable has libtest's main in place of the CLI entry point.
    #[cfg(test)]
    command.env("DUI_SCAN_CHILD", "1").args([
        "--exact",
        "executed_routes::probe::build::tests::scan_in_worker",
    ]);
    Ok(())
}

pub(super) fn with_registrations(
    project: &Path,
    source_root: &Path,
    directory: &Path,
) -> Result<PathBuf, String> {
    let artifact = directory.join("artifact");
    fs::create_dir(&artifact).map_err(|e| e.to_string())?;
    // The build may depend on the working directory, as `vite build` in the project does. What
    // it writes stays in the temporary directory.
    let guard = directory.join("guard.cjs");
    let guard = guard.to_str().ok_or("route probe path is not UTF-8")?;
    let program = node_program();
    node::check(Path::new(&program)).map_err(|why| format!("route probe build failed: {why}"))?;
    let mut command = Command::new(&program);
    command
        .arg(directory.join("build-probe.mjs"))
        .arg(project)
        .arg(serde_json::to_string(source_root).map_err(|e| e.to_string())?)
        .current_dir(project)
        .env_clear()
        .env(
            "NODE_OPTIONS",
            format!("--require={}", serde_json::json!(guard)),
        )
        .env("DUI_PROJECT", project)
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", directory);
    scanner_command(&mut command)?;
    let output = run_bounded(&mut command, BUILD_TIME, "route probe build")?;
    if !output.status.success() {
        return Err(format!(
            "route probe build failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    check_output(&output.stdout, &artifact)?;
    Ok(artifact)
}

fn check_output(stdout: &[u8], artifact: &Path) -> Result<(), String> {
    let completed = stdout
        .split(|b| *b == b'\n')
        .any(|line| line.trim_ascii_end() == COMPLETED);
    if !completed || !artifact.join("probe-entry.js").is_file() {
        return Err("route probe build failed: the vite build did not emit probe-entry.js".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Stdio;

    #[test]
    fn scan_in_worker() {
        if std::env::var_os("DUI_SCAN_CHILD").is_some() {
            scan().expect("discover modules");
            return;
        }
        let project = tempfile::tempdir().expect("temporary project");
        let root = project.path();
        fs::create_dir(root.join("artifact")).expect("discovery");
        fs::write(root.join("foo.ts"), "").expect("source");
        fs::write(
            root.join("artifact/bundle.js.map"),
            br#"{"sources":["../foo.ts"]}"#,
        )
        .expect("map");
        let mut child = Command::new(std::env::current_exe().expect("current process"))
            .args([
                "--exact",
                "executed_routes::probe::build::tests::scan_in_worker",
            ])
            .env("DUI_SCAN_CHILD", "1")
            .current_dir(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .expect("scan worker");
        serde_json::to_writer(
            child.stdin.take().expect("stdin"),
            &serde_json::json!({"op":"discover","data":root}),
        )
        .expect("source root");
        assert!(child.wait().expect("scan finished").success());
        let reply = fs::read(root.join("registrations.json")).expect("scan response");
        let data: serde_json::Value = serde_json::from_slice(&reply).expect("registration JSON");
        assert_eq!(data[0]["relative"], "foo.ts");
    }

    #[test]
    fn a_first_bundle_and_a_partial_second_build_cannot_publish() {
        let temp = tempfile::tempdir().expect("project");
        let artifact = temp.path().join("artifact");
        fs::create_dir(&artifact).expect("artifact");
        let completed = b"log\n\x1edui:route-probe:completed\nplugin";
        assert!(check_output(completed, &artifact).is_err());
        fs::write(artifact.join("probe-entry.js"), "second pass").expect("bundle");
        assert!(check_output(b"unfinished", &artifact).is_err());
        check_output(completed, &artifact).expect("completed build");
    }
}
