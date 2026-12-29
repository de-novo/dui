//! Keep the CLI, MCP, archive API and rendered comment state in agreement.
use super::{
    Case, Result, Value, env, json, path, string,
    viewer::{self, Running, get},
};
use std::{
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

fn mcp(c: &Case, run: &str) -> Result<Value> {
    super::hosts::mcp(c, "audit", json!({ "run": run }))
}
fn comments(report: &Value) {
    assert_eq!(report["goalPercent"].as_f64(), Some(99.0));
    assert_eq!(report["summary"]["openComments"], 1);
    assert_eq!(report["summary"]["resolvedComments"], 1);
    let screen = &report["screens"][0];
    assert_eq!(screen["openComments"], 1);
    assert_eq!(
        screen["unresolvedComments"][0]["body"],
        "Audit open feedback"
    );
}
fn browser() -> Result<std::path::PathBuf> {
    env::var_os("DUI_CHROMIUM")
        .map(std::path::PathBuf::from)
        .into_iter()
        .chain(
            [
                "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
                "/usr/bin/chromium",
                "/usr/bin/google-chrome",
                "/usr/bin/chromium-browser",
            ]
            .map(Into::into),
        )
        .chain(
            ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"]
                .into_iter()
                .filter_map(env::var_os)
                .map(|dir| {
                    std::path::PathBuf::from(dir).join("Google/Chrome/Application/chrome.exe")
                }),
        )
        .find(|p| p.is_file())
        .ok_or_else(|| "Chrome/Chromium executable not found".into())
}
fn canvas(url: &str) -> Result<()> {
    let profile = tempfile::tempdir()?;
    let mut chrome = Running(
        Command::new(browser()?)
            .args([
                "--headless=new",
                "--disable-gpu",
                "--use-mock-keychain",
                "--password-store=basic",
                "--no-sandbox",
                "--virtual-time-budget=6000",
                "--dump-dom",
            ])
            .arg(format!("--user-data-dir={}", profile.path().display()))
            .arg(url)
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut pipe = chrome.0.stdout.take().ok_or("Chrome stdout")?;
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let _ = send.send(std::io::read_to_string(&mut pipe));
    });
    let dom = receive.recv_timeout(Duration::from_secs(30))??;
    assert!(chrome.0.wait()?.success());
    assert!(dom.contains("audit-comments-pill") && dom.contains("1 unresolved"));
    assert!(!dom.contains("captured renderable"));
    assert!(
        !regex::Regex::new(r"Coverage [0-9.]+% / [0-9.]+% goal|Coverage not measurable")?
            .is_match(&dom)
    );
    Ok(())
}

mod gpui;
pub(super) fn check(c: &Case) -> Result<Value> {
    c.toggle()?;
    let run = c.run(&["run", path(&c.site), path(&c.site.join("dui.json"))])?;
    let dir = string(&run["output"]);
    for status in ["open", "resolved"] {
        let input = json!({"run":dir,"target":{"kind":"screen","path":"/"},"author":"reviewer","body":format!("Audit {status} feedback")});
        let comment = c.run(&["comment", "add", &input.to_string()])?;
        if status == "resolved" {
            c.run(&["comment", "resolve", string(&comment["comment"]["id"])])?;
        }
    }
    let report = c.run(&["audit", dir])?;
    assert_eq!(report, mcp(c, dir)?);
    comments(&report);
    let summary = &report["summary"];
    assert!(summary["totalCells"].as_u64().is_some_and(|n| n >= 2));
    for key in ["plannedCells", "capturedCells"] {
        assert_eq!(summary[key], summary["totalCells"])
    }
    assert_eq!(
        summary["capturedRenderableCells"],
        summary["renderableCells"]
    );
    assert_eq!(summary["notCapturedCells"], 0);
    let (_server, origin) = viewer::start(
        &mut c.command(&[], &["open", "--no-open", dir]),
        Duration::from_secs(30),
    )?;
    let runs: Value = serde_json::from_str(&get(&format!("{origin}/archive/runs.json"))?)?;
    let run_key = string(&runs[0]["key"]);
    let query = viewer::query(&[("run", run_key)]);
    comments(&serde_json::from_str(&get(&format!(
        "{origin}/api/audit?{query}"
    ))?)?);
    let html = get(&format!("{origin}/"))?;
    let page = format!("{origin}/?{query}&uiLang=en");
    let mut result = json!({"ok":true,"goalPercent":report["goalPercent"],"meetsGoal":report["meetsGoal"],"summary":summary,"cliMcpParity":true,"viewerAuditVerified":true});
    if html.contains("dui-render-gpui-web") || html.contains(r#"id="tools""#) {
        gpui::verify(&origin, &page)?;
        result["viewer"] = json!("gpui-wasm");
    } else {
        canvas(&page)?
    }
    Ok(result)
}
