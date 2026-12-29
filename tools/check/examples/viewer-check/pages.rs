//! Verify each staged HTML page through the real capture and design audit commands.
mod driver;

use crate::{Result, stage};
use driver::run;
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn cli() -> Result<PathBuf> {
    let root = env::current_dir()?;
    env::var_os("DUI_BIN")
        .map(PathBuf::from)
        .into_iter()
        .chain([
            PathBuf::from("target/release/dui"),
            PathBuf::from("target/debug/dui"),
        ])
        .map(|path| root.join(path))
        .find(|path| path.is_file())
        .ok_or_else(|| "Build dui before verifying Pages: the self-audit runs it".into())
}

fn describe(value: &Value) -> String {
    value
        .as_str()
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| value.to_string())
}

fn collect(route: &str, report: &Value, failures: &mut Vec<String>) -> Result {
    let before = failures.len();
    for finding in report["findings"]
        .as_array()
        .ok_or("missing design audit findings")?
    {
        let cell = &finding["cell"];
        failures.push(format!(
            "{route} {} @{}: {} {} ({})",
            describe(&cell["path"]),
            cell["width"],
            describe(&finding["rule"]),
            describe(&finding["nodeId"]),
            describe(&finding["measured"])
        ));
    }
    if let Some(reasons) = report.get("unverified") {
        for reason in reasons.as_array().ok_or("invalid design audit reasons")? {
            failures.push(format!("{route}: unverified {}", describe(reason)));
        }
    }
    if failures.len() == before {
        return Err(format!("dui audit failed for {route} without a reason").into());
    }
    Ok(())
}

fn audit_result(
    route: &str,
    code: i32,
    report: &Value,
    attempted: u64,
    failures: &mut Vec<String>,
) -> Result {
    if code == 5 {
        return collect(route, report, failures);
    }
    if report["status"] != "passed"
        || report["auditedCells"].as_u64() != Some(attempted)
        || !report["findings"].as_array().is_some_and(Vec::is_empty)
        || !report["unverified"].as_array().is_some_and(Vec::is_empty)
    {
        return Err(format!("incomplete design audit for {route}").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;

pub(super) fn verify(site: &Path, port: u16) -> Result<Value> {
    verify_with(site, port, &cli()?)
}

fn verify_with(site: &Path, port: u16, binary: &Path) -> Result<Value> {
    let home = tempfile::tempdir()?;
    let project = tempfile::tempdir()?;
    let manifest = stage(home.path().join("audit").as_path())?;
    fs::write(project.path().join("dui.json"), br#"{"maxRoutes":1}"#)?;
    let mut routes = Vec::new();
    for file in fs::read_dir(site)? {
        let name = file?.file_name();
        if let Some(file) = name.to_str().filter(|s| s.ends_with(".html")) {
            routes.push(format!("/{file}"));
        }
    }
    if routes.is_empty() {
        return Err("No staged HTML pages to audit".into());
    }
    routes.sort();
    let command = || {
        let mut cmd = Command::new(binary);
        cmd.env("HOME", home.path())
            .env("DUI_KEYBOARD_EVIDENCE", "1");
        cmd
    };
    let mut failures = Vec::new();
    let mut cells = 0u64;
    for route in &routes {
        let url = format!("http://127.0.0.1:{port}{route}");
        let (map_code, mapped) = run(
            command()
                .arg("map")
                .arg(project.path())
                .args(["--url", &url, "--capture"]),
            "map",
            route,
        )?;
        let coverage = &mapped["coverage"];
        let count = coverage["attempted"]
            .as_u64()
            .ok_or("missing attempted cell count")?;
        let verified = coverage["verified"]
            .as_u64()
            .ok_or("missing verified cell count")?;
        cells = cells.checked_add(count).ok_or("invalid cell count")?;
        if map_code != 0 || count < 2 || verified != count {
            failures.push(format!(
                "{route}: {verified}/{count} cells verified (map exit {map_code})"
            ));
        }
        let output = mapped["output"].as_str().ok_or("missing capture path")?;
        let (code, audit) = run(
            command().args(["audit", output, "--design"]).arg(&manifest),
            "audit",
            route,
        )?;
        audit_result(route, code, &audit["designAudit"], count, &mut failures)?;
    }
    if !failures.is_empty() {
        failures.truncate(40);
        return Err(format!("dui self-audit:\n{}", failures.join("\n")).into());
    }
    Ok(json!({"pages":routes.len(),"cells":cells}))
}
