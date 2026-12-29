//! Keep the CLI, MCP, archive API and rendered comment state in agreement.
use super::{Case, Result, Value, env, json, path, string};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn mcp(c: &Case, run: &str) -> Result<Value> {
    let mut child = Command::new(&c.binary)
        .arg("mcp")
        .env("HOME", c.dir.path().join("home"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let request = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"audit","arguments":{"run":run}}});
    writeln!(child.stdin.take().ok_or("MCP stdin")?, "{request}")?;
    let output = child.wait_with_output()?;
    assert!(output.status.success(), "MCP {}", output.status);
    let reply: Value = serde_json::from_slice(&output.stdout)?;
    let result = &reply["result"];
    assert_eq!(result["isError"], false, "{result}");
    Ok(serde_json::from_str(string(&result["content"][0]["text"]))?)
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
fn open(c: &Case, run: &str) -> Result<(Running, String)> {
    let mut viewer = Running(
        Command::new(&c.binary)
            .args(["open", "--no-open", run])
            .env("HOME", c.dir.path().join("home"))
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let pipe = viewer.0.stdout.take().ok_or("viewer stdout")?;
    let (send, receive) = mpsc::channel();
    let pattern = regex::Regex::new(r"http://127\.0\.0\.1:\d+")?;
    thread::spawn(move || {
        for line in BufReader::new(pipe)
            .lines()
            .map_while(std::result::Result::ok)
        {
            if let Some(found) = pattern.find(&line) {
                let _ = send.send(found.as_str().to_owned());
            }
        }
    });
    let url = receive
        .recv_timeout(Duration::from_secs(30))
        .map_err(|err| format!("dui open: {err} (check DUI_GPUI_WEB_DIR)"))?;
    Ok((viewer, url))
}
fn get(url: &str) -> Result<String> {
    let mut response = ureq::get(url)
        .config()
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .call()?;
    assert_eq!(response.status(), 200);
    Ok(response.body_mut().read_to_string()?)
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
    let (_server, origin) = open(c, dir)?;
    let runs: Value = serde_json::from_str(&get(&format!("{origin}/archive/runs.json"))?)?;
    let run_key = string(&runs[0]["key"]);
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("run", run_key)
        .finish();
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
