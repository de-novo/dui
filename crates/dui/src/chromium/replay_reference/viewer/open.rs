//! Opt-in check of a Workspace map served by the local CLI.
pub(super) mod progress;
pub(super) mod surface;
use super::{
    super::{Browser, Engine, Reference, Result, STANDARD, Value, executable, fs, json},
    state,
};
use crate::{chromium::open_trace::OpenTrace, loopback, served_page::server_at};
use std::{
    env,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};
use url::Url;

fn local(raw: &str) -> Result<Url> {
    let url = Url::parse(raw)?;
    if url.scheme() != "http"
        || url.host_str() != Some("127.0.0.1")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port_or_known_default().is_none_or(|p| p == 0)
    {
        return Err("expected an http://127.0.0.1 viewer URL".into());
    }
    Ok(url)
}

fn latest(body: &[u8]) -> Result<Value> {
    let runs: Vec<Value> = serde_json::from_slice(body)?;
    let first = runs.into_iter().next().ok_or("missing Workspace run")?;
    for key in ["key", "archive"] {
        if first[key].as_str().is_none_or(str::is_empty) {
            return Err(format!("missing run {key}").into());
        }
    }
    for flag in ["builtExecution", "followsServer"] {
        if first.get(flag).is_some_and(|v| !v.is_boolean()) {
            return Err(format!("invalid run {flag} flag").into());
        }
    }
    if first["builtExecution"] == true && first["followsServer"] != true {
        return Err("local build is missing its execution channel".into());
    }
    if let Some(value) = first.get("diffWith")
        && !value.is_null()
        && !value.as_array().is_some_and(|keys| {
            keys.iter()
                .all(|key| key.as_str().is_some_and(|s| !s.is_empty()))
        })
    {
        return Err("invalid comparison keys".into());
    }
    Ok(first)
}

pub(super) fn trace<'a>(page: &'a Reference<'_>) -> Result<&'a OpenTrace> {
    let (id, events) = page
        .browser
        .open_trace
        .as_ref()
        .ok_or("missing session observations")?;
    if id != &page.session {
        return Err("observations belong to another tab".into());
    }
    Ok(events)
}

fn waiting_for(
    page: &mut Reference<'_>,
    run: &Value,
    name: &str,
    done: impl Fn(&Value) -> bool,
) -> Result<Value> {
    let limit = Instant::now() + Duration::from_secs(30);
    loop {
        thread::sleep(Duration::from_millis(80));
        let progress = state(page)?.unwrap_or_default();
        trace(page)?.check()?;
        if !progress["error"].is_null() {
            return Err(format!("{name}: {}", progress["error"]).into());
        }
        if let Some(reason) = progress::unbuilt(&progress, run) {
            return Err(format!("{name}: unbuilt: {reason}").into());
        }
        if progress["ready"] == true && done(&progress) {
            return Ok(progress);
        }
        if Instant::now() >= limit {
            let last = progress::summary(&progress);
            return Err(format!("timed out waiting for {name}: {last}").into());
        }
    }
}

fn frame(page: &mut Reference<'_>, directory: Option<&Path>, width: u32, name: &str) -> Result<()> {
    if let Some(dir) = directory {
        let image = page.call(
            "Page.captureScreenshot",
            json!({"format":"png","captureBeyondViewport":false}),
        )?;
        let bytes = STANDARD.decode(image["data"].as_str().ok_or("missing PNG")?)?;
        fs::write(dir.join(format!("{width}-{name}.png")), bytes)?;
    }
    trace(page)?.check()?;
    Ok(())
}

fn complete(status: &Value) -> bool {
    status["cards"] == 4 && status["painted"] == 4
}

fn visit(url: &Url, run: &Value, frames: Option<&Path>, width: u32, height: u32) -> Result<()> {
    let chromium = executable();
    if !chromium.is_file() {
        return Err(crate::chromium::missing_detail().into());
    }
    let profile = tempfile::tempdir()?;
    let mut browser = Browser::viewer(
        &chromium,
        profile.path(),
        url.port_or_known_default().ok_or("no port")?,
    )?;
    let mut page = Reference::attach(&mut browser, width, height)?;
    page.browser.open_trace = Some((page.session.clone(), OpenTrace::default()));
    for domain in [
        "Page.enable",
        "Network.enable",
        "Runtime.enable",
        "Log.enable",
    ] {
        page.call(domain, json!({}))?;
    }
    page.call(
        "Emulation.setFocusEmulationEnabled",
        json!({"enabled":true}),
    )?;
    page.call("Page.navigate", json!({"url":url.as_str()}))?;
    page.call("Page.bringToFront", json!({}))?;
    let with_diff = run["diffWith"].as_array().is_some_and(|v| !v.is_empty());
    let first = waiting_for(&mut page, run, "four painted cards", |s| {
        complete(s) && s["hasDiff"] == with_diff && progress::painted(s, run, "/orders", None)
    })?;
    let live = run["builtExecution"] == true;
    println!(
        "{width}×{height} painted {} cards, local execution {live}",
        first["painted"]
    );
    let shot = |page: &mut Reference<'_>, name: &str| {
        surface::bounds(page, width, height)?;
        frame(page, frames, width, name)
    };
    shot(&mut page, "map")?;
    trace(&page)?.verify(run)?;
    let focus = page.node("textarea")?;
    page.call("DOM.focus", json!({"nodeId":focus}))?;
    page.key("ArrowRight", "ArrowRight", 39, "", 0)?;
    let focused = waiting_for(&mut page, run, "Orders inspection", |s| {
        s["selection"]["route"] == "/orders"
            && s["tab"] == "inspect"
            && s["state"].is_string()
            && progress::painted(s, run, "/orders", None)
    })?;
    shot(&mut page, "inspect")?;
    let before = progress::revision(&focused, "/orders").and_then(|r| r["number"].as_u64());
    page.key("s", "KeyS", 83, "s", 0)?;
    let changed = waiting_for(&mut page, run, "a different state", |s| {
        s["state"].as_str().is_some_and(|label| !label.is_empty())
            && s["state"] != focused["state"]
            && s["selection"]["route"] == "/orders"
            && progress::painted(s, run, "/orders", before)
    })?;
    shot(&mut page, "state")?;
    page.key("ArrowRight", "ArrowRight", 39, "", 0)?;
    let second = waiting_for(&mut page, run, "the next route", |s| {
        s["selection"]["route"] == "/orders/detail"
            && progress::painted(s, run, "/orders/detail", None)
    })?;
    shot(&mut page, "next")?;
    for (digit, tab) in [("2", "diff"), ("3", "comments"), ("1", "inspect")] {
        page.key(
            digit,
            &format!("Digit{digit}"),
            digit.as_bytes()[0].into(),
            digit,
            0,
        )?;
        waiting_for(&mut page, run, tab, |s| {
            progress::tab_open(s, tab)
                && s["selection"]["route"] == "/orders/detail"
                && progress::painted(s, run, "/orders/detail", None)
        })?;
        shot(&mut page, &format!("{tab}-tab"))?;
    }
    page.key("t", "KeyT", 84, "t", 0)?;
    waiting_for(&mut page, run, "theme switch", |s| {
        s["theme"].is_string()
            && s["theme"] != first["theme"]
            && progress::tab_open(s, "inspect")
            && s["selection"]["route"] == "/orders/detail"
            && progress::painted(s, run, "/orders/detail", None)
    })?;
    shot(&mut page, "theme")?;
    surface::memories(&mut page)?;
    trace(&page)?.verify(run)?;
    let revision =
        |s: &Value, route: &str| progress::revision(s, route).and_then(|r| r["painted"].as_u64());
    let report = json!({
        "width":width, "height":height, "overflow":0, "sharedMemories":0,
        "painted":first["painted"], "hasDiff":first["hasDiff"], "errors":[], "pngRequests":0,
        "states":[focused["state"],changed["state"]],
        "routes":[focused["selection"]["route"],second["selection"]["route"]],
        "builtExecution":live,
        "revisions":[revision(&first,"/orders"),revision(&focused,"/orders"),
            revision(&changed,"/orders"),revision(&second,"/orders/detail")]
    });
    println!("{report}");
    Ok(())
}

#[test]
#[ignore = "requires a local dui open URL with the Workspace fixture and an explicit browser"]
fn workspace() -> Result<()> {
    let url = local(&env::var("DUI_OPEN_URL")?)?;
    let server = server_at(&url).ok_or("missing local server")?;
    let reply = loopback::get(server, "/archive/runs.json", "fetch")?;
    let run = latest(&reply.body)?;
    let frames = env::var_os("DUI_OPEN_FRAMES")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    if let Some(dir) = &frames {
        fs::create_dir_all(dir)?;
    }
    for [width, height] in [[1440, 920], [390, 844]] {
        visit(&url, &run, frames.as_deref(), width, height)?;
    }
    Ok(())
}

#[test]
fn check_only_the_supplied_loopback_run() {
    for raw in [
        "",
        "https://127.0.0.1:3456/",
        "http://localhost/",
        "http://[::1]/",
        "http://127.0.0.1:0/",
        "http://name@127.0.0.1/",
        "http://example.invalid/",
    ] {
        assert!(local(raw).is_err(), "{raw}");
    }
    assert_eq!(
        local("http://127.0.0.1:8080/?x=1").expect("viewer").query(),
        Some("x=1")
    );
    for runs in [
        "[]",
        "{}",
        r#"[{"key":""}]"#,
        r#"[{"key":"r","archive":"a","diffWith":true}]"#,
        r#"[{"key":"r","archive":"a","builtExecution":"yes"}]"#,
        r#"[{"key":"r","archive":"a","builtExecution":true}]"#,
    ] {
        assert!(latest(runs.as_bytes()).is_err());
    }
    let run =
        latest(br#"[{"key":"a","archive":"one","diffWith":["b"]},{"key":"b","archive":"two"}]"#)
            .expect("pair");
    assert_eq!(run["key"], "a");
}

#[test]
fn the_first_painted_card_is_not_the_finished_map() {
    for count in 0..4 {
        assert!(!complete(&json!({"cards":4, "painted":count})));
    }
    assert!(complete(&json!({"cards":4, "painted":4})));
    assert!(!complete(&json!({"cards":1, "painted":1})));
}
