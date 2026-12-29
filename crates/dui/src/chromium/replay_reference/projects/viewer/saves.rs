//! Follow edits to the compiled catalog served from an isolated copy.
//! Join each update to the numbered model the viewer actually painted.
use super::{
    Browser, Command, Duration, Instant, Path, Reference, Result, Serving, Value, executable, fs,
    json, loopback, server_at, state, thread,
};
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

fn now() -> Result<u64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)?
        .as_millis()
        .try_into()?)
}

fn paint(
    page: &mut Reference<'_>,
    origin: &Url,
    dir: &Path,
    label: &str,
    prior: u64,
    size: [u32; 2],
) -> Result<Value> {
    let limit = Instant::now() + Duration::from_secs(45);
    let mut resized = false;
    let mut switched = false;
    let [w, h] = size;
    loop {
        thread::sleep(Duration::from_millis(65));
        let status = state(page)?.unwrap_or(Value::Null);
        let current = status["live"]
            .as_array()
            .and_then(|entries| entries.iter().find(|entry| entry["screen"] == "route:/"))
            .cloned()
            .unwrap_or(Value::Null);
        if let Some(error) = status["error"].as_str().filter(|s| !s.is_empty()) {
            return Err(error.to_string().into());
        }
        if Instant::now() > limit {
            fs::write(
                dir.join("timeout.json"),
                serde_json::to_vec_pretty(&status)?,
            )?;
            return Err(format!(
                "no {label} paint for {w}x{h}, last condition {} number {} painted {} viewport {}",
                current["condition"], current["number"], current["painted"], status["viewport"]
            )
            .into());
        }
        if status["ready"] != true {
            continue;
        }
        if !resized && status["width"].as_f64() == Some(0.) {
            resized = true;
            for width in [w + 1, w] {
                page.call(
                    "Emulation.setDeviceMetricsOverride",
                    json!({"width":width,"height":h,"deviceScaleFactor":1,"mobile":false}),
                )?;
                thread::sleep(Duration::from_millis(150));
            }
            continue;
        }
        if status["viewport"][0].as_f64() != Some(w.into()) {
            if !switched && status["painted"] == 1 {
                page.click("#viewport", 0)?;
                switched = true;
            }
            continue;
        }
        if status["viewport"][1].as_f64() != Some(h.into())
            || status["painted"] != 1
            || status["blank"] != 0
        {
            continue;
        }
        let Some(number) = current["number"].as_u64().filter(|v| *v > prior) else {
            continue;
        };
        // A new picture may arrive before the server reports completion.
        // Its number alone cannot show whether the save has settled.
        if current["condition"] != "current"
            || !current["reason"].is_null()
            || current["painted"] != number
            || !current["paintedAtMs"].is_number()
        {
            continue;
        }
        let server = server_at(origin).ok_or("missing viewer port")?;
        let response = loopback::get(server, &format!("/api/live/model?number={number}"), "fetch")?;
        if !response
            .body
            .windows(label.len())
            .any(|v| v == label.as_bytes())
        {
            continue;
        }
        fs::write(dir.join(format!("model-{number}.json")), &response.body)?;
        fs::write(
            dir.join(format!("state-{number}.json")),
            serde_json::to_vec_pretty(&status)?,
        )?;
        return Ok(current);
    }
}

fn save_case(root: &Path, cli: &Path, size: [u32; 2]) -> Result<()> {
    let [width, height] = size;
    let dir = root.join(format!("save-{width}"));
    let home = dir.join("home");
    let app = dir.join("catalog");
    fs::create_dir(&dir)?;
    fs::create_dir(&home)?;
    fs::create_dir(&app)?;
    let source = root.join("catalog");
    for member in ["index.html", "client.js", "catalog.built.css"] {
        fs::copy(source.join(member), app.join(member))?;
    }
    let client = app.join("client.js");
    let initial = fs::read_to_string(&client)?;
    if initial.matches("\"Ready\"").count() != 1 {
        return Err("expected the compiled catalog".into());
    }
    if !Command::new("git")
        .args(["init", "--quiet"])
        .arg(&app)
        .status()?
        .success()
    {
        return Err("cannot initialize the isolated catalog".into());
    }
    let output = Command::new(cli)
        .env("HOME", &home)
        .args(["--offline", "map"])
        .arg(&app)
        .output()?;
    if !output.status.success() {
        return Err("catalog map failed".into());
    }
    let mapped: Value = serde_json::from_slice(&output.stdout)?;
    let run = Path::new(mapped["output"].as_str().ok_or("missing archive")?).canonicalize()?;
    if !run.starts_with(&home) {
        return Err("catalog map escaped isolated home".into());
    }
    let local =
        crate::universal_web::start_universal_session(&app, &json!({"host":"static","root":"."}))
            .map_err(|_| "cannot serve the catalog")?;
    let (_service, origin) = Serving::start(cli, &home, &run, Some(local.port()))?;
    let url = origin.join("?reports=all")?;
    let profile = tempfile::tempdir()?;
    let mut browser = Browser::viewer(
        &executable(),
        profile.path(),
        origin.port().ok_or("no local port")?,
    )?;
    let mut page = Reference::attach(&mut browser, width, height)?;
    page.call(
        "Emulation.setFocusEmulationEnabled",
        json!({"enabled":true}),
    )?;
    page.call("Page.setWebLifecycleState", json!({"state":"active"}))?;
    page.call("Page.navigate", json!({"url":url.as_str()}))?;
    page.call("Page.bringToFront", json!({}))?;
    let first = paint(&mut page, &origin, &dir, "Ready", 0, size)?;
    let mut prior = first["number"].as_u64().ok_or("missing first paint")?;
    let mut results = vec![];
    for index in 1..=5 {
        let label = format!("Catalog revision {index}");
        let changed = initial.replace("\"Ready\"", &format!("\"{label}\""));
        let prepared = dir.join("prepared");
        fs::write(&prepared, changed)?;
        let saved = now()?;
        fs::rename(&prepared, &client)?;
        let next = paint(&mut page, &origin, &dir, &label, prior, size)?;
        let number = next["number"].as_u64().ok_or("no update")?;
        let painted = next["paintedAtMs"].as_f64().ok_or("no paint time")? as u64;
        let delay = painted.checked_sub(saved).ok_or("paint preceded save")?;
        eprintln!("{width} {label} model {number} after {delay} ms");
        results.push(json!({"label":label,"savedAtMs":saved,"number":number,"paintedAtMs":painted,"delayMs":delay}));
        prior = number;
    }
    fs::write(
        dir.join("measurements.json"),
        serde_json::to_vec_pretty(&json!({"initial":first,"updates":results,"viewport":size}))?,
    )?;
    Ok(())
}

pub(in crate::chromium) fn record() -> Result<()> {
    let root = super::super::root("DUI_REFERENCE_DIR")?;
    let cli = super::super::root("DUI_REFERENCE_CLI")?;
    for size in [[390, 844], [1440, 920]] {
        save_case(&root, &cli, size)?;
    }
    Ok(())
}
