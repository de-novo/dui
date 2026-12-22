//! Owns HTML snapshots and measuring how faithfully they draw.

use super::{Result, connection::Browser, install::executable};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path, time::Duration};

impl Browser {
    /// Save the page as a script-free HTML snapshot next to the PNG. Its fidelity is measured
    /// after capture, with the other snapshots of the run (`snapshot_render_back`). Failures are
    /// recorded, never fatal: the PNG is the evidence.
    pub(super) fn html_snapshot(&mut self, s: Option<&str>, width: u32, out_dir: &Path) -> Value {
        self.in_html_snapshot = true;
        let taken = self
            .call(
                s,
                "Runtime.evaluate",
                json!({
                    "expression": format!("globalThis.__duiRuntime.htmlSnapshot({width})"),
                    "awaitPromise": true,
                    "returnByValue": true
                }),
            )
            .map(|r| r["result"]["value"].clone());
        self.in_html_snapshot = false;
        let snapshot = match taken {
            Ok(value) if value["html"].is_string() => value,
            Ok(value) => {
                return json!({"error": value["error"].as_str().unwrap_or("not serializable")});
            }
            Err(e) => return json!({"error": e.to_string()}),
        };
        let inline = snapshot["html"].as_str().unwrap_or_default();
        use sha2::{Digest, Sha256};
        let (html, assets) = match crate::snapshot_assets::externalize(inline, out_dir) {
            Ok(split) => split,
            Err(e) => return json!({"error": e.to_string()}),
        };
        let file = format!("{:x}-{width}.html", Sha256::digest(html.as_bytes()));
        if let Err(e) = fs::write(out_dir.join(&file), &html) {
            return json!({"error": e.to_string()});
        }
        let mut record = json!({
            "file": file,
            "bytes": html.len(),
            "omitted": snapshot["omitted"],
        });
        if !assets.is_empty() {
            record["assets"] = json!(assets);
        }
        record
    }

    /// Open `path` in this browser's render-back tab at `width` × the PNG's height and return the share of pixels that
    /// differ from `png`.
    pub(crate) fn render_back(&mut self, path: &Path, width: u32, png: &[u8]) -> Result<f64> {
        let height = u32::from_be_bytes(png.get(20..24).ok_or("short PNG")?.try_into()?);
        let session = match self.render_back_session.clone() {
            Some(session) => session,
            None => {
                let target = self.call(
                    None,
                    "Target.createTarget",
                    json!({"url": "about:blank"}),
                )?["targetId"]
                    .as_str()
                    .ok_or("missing target")?
                    .to_owned();
                let session = self.call(
                    None,
                    "Target.attachToTarget",
                    json!({"targetId": target, "flatten": true}),
                )?["sessionId"]
                    .as_str()
                    .ok_or("missing session")?
                    .to_owned();
                self.call(Some(&session), "Page.enable", json!({}))?;
                self.render_back_session = Some(session.clone());
                session
            }
        };
        let result = (|| -> Result<f64> {
            let s = Some(session.as_str());
            // A hidden tab neither paints nor runs animation frames.
            self.call(s, "Page.bringToFront", json!({}))?;
            self.call(
                s,
                "Emulation.setDeviceMetricsOverride",
                json!({"width": width, "height": height, "deviceScaleFactor": 1, "mobile": false}),
            )?;
            let url = format!("file://{}", path.display());
            self.call(s, "Page.navigate", json!({"url": url}))?;
            // The tab is reused: wait until it shows this snapshot, fully loaded.
            let loaded = format!(
                "document.URL === {} && document.readyState === 'complete'",
                serde_json::to_string(&url)?
            );
            let started = std::time::Instant::now();
            while self
                .call(
                    s,
                    "Runtime.evaluate",
                    json!({"expression": loaded, "returnByValue": true}),
                )
                .ok()
                .and_then(|r| r["result"]["value"].as_bool())
                != Some(true)
            {
                if started.elapsed() > Duration::from_secs(10) {
                    return Err("the snapshot did not load within 10 s".into());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            self.call(
                s,
                "Runtime.evaluate",
                json!({
                    "expression": "document.fonts.ready.then(() => Promise.all([...document.images].map(i => i.complete ? 0 : new Promise(r => { i.onload = i.onerror = r; })))).then(() => new Promise(r => setTimeout(r, 30)))",
                    "awaitPromise": true,
                }),
            )?;
            let shot = self.call(
                s,
                "Page.captureScreenshot",
                json!({
                    "format": "png",
                    "captureBeyondViewport": true,
                    "clip": {"x": 0, "y": 0, "width": width, "height": height, "scale": 1}
                }),
            )?;
            let bytes = STANDARD.decode(shot["data"].as_str().ok_or("missing image")?)?;
            Ok(dui_app::diff::png_mismatch(png, &bytes, 24)?)
        })();
        if result.is_err() {
            // A broken tab is replaced on the next capture.
            self.render_back_session = None;
        }
        result
    }
}

/// Renders HTML snapshots back in `browsers` and compares them with PNGs, `jobs` shared out to
/// one thread per browser. With no browser at hand, up to `concurrency` are launched into `pool`.
pub(crate) fn render_back_in(
    pool: &mut crate::host::BrowserPool,
    single: Option<&mut Browser>,
    concurrency: usize,
    jobs: &[dui_ports::RenderBackJob<'_>],
) -> Vec<std::result::Result<f64, String>> {
    if jobs.is_empty() {
        return Vec::new();
    }
    if pool.is_empty() && single.is_none() {
        while pool.len() < concurrency.clamp(1, 4).min(jobs.len()) {
            let launched = tempfile::tempdir()
                .map_err(|e| e.to_string())
                .and_then(|profile| {
                    Browser::local(&executable(), profile.path(), 0)
                        .map(|b| (profile, b))
                        .map_err(|e| e.to_string())
                });
            match launched {
                Ok(entry) => pool.push(entry),
                Err(e) if pool.is_empty() => return jobs.iter().map(|_| Err(e.clone())).collect(),
                Err(_) => break,
            }
        }
    }
    let mut browsers: Vec<&mut Browser> = pool.iter_mut().map(|(_, b)| b).collect();
    browsers.extend(single);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results: std::sync::Mutex<Vec<Option<std::result::Result<f64, String>>>> =
        std::sync::Mutex::new(jobs.iter().map(|_| None).collect());
    std::thread::scope(|scope| {
        for browser in browsers.into_iter().take(jobs.len()) {
            let (next, results) = (&next, &results);
            scope.spawn(move || {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(job) = jobs.get(i) else {
                        break;
                    };
                    let measured = fs::read(job.png)
                        .map_err(|e| e.to_string())
                        .and_then(|png| {
                            browser
                                .render_back(job.html, job.width, &png)
                                .map_err(|e| e.to_string())
                        });
                    if let Ok(mut slots) = results.lock() {
                        slots[i] = Some(measured);
                    }
                }
            });
        }
    });
    results
        .into_inner()
        .unwrap_or_default()
        .into_iter()
        .map(|r| r.unwrap_or_else(|| Err("render-back worker exited without result".into())))
        .collect()
}

/// Renders this run's HTML snapshots back after capture (docs/en/web-viewer.md#html-cards).
/// Each snapshot is rendered at its own width and the share of pixels that differ from its PNG
/// becomes its `fidelity`. With `reflow` (docs/en/web-viewer.md#width-preview), each snapshot is
/// also rendered at every other captured width of the same screen, state, scenario and locale and
/// compared with that width's PNG: agreement means the screen adapts with CSS alone, while layout
/// chosen by scripts shows up as a mismatch. `measure` renders the pairs not measured before.
/// Returns the fidelity summary and, with `reflow`, the reflow pairs.
pub(crate) fn snapshot_render_back(
    cells: &mut [Value],
    out: &Path,
    reflow: bool,
    measure: impl FnOnce(&[dui_ports::RenderBackJob<'_>]) -> Vec<std::result::Result<f64, String>>,
) -> (Value, Option<Value>) {
    let started = std::time::Instant::now();
    // Snapshots whose files are in this run: (cell, identity, width, snapshot, PNG).
    let mut snapshots = Vec::new();
    for (i, cell) in cells.iter().enumerate() {
        let (Some(file), Some(image), Some(width)) = (
            cell["observation"]["htmlSnapshot"]["file"].as_str(),
            cell["image"].as_str(),
            cell["width"].as_u64().and_then(|w| u32::try_from(w).ok()),
        ) else {
            continue;
        };
        if !out.join(file).is_file() || !out.join(image).is_file() {
            continue;
        }
        let identity = json!([
            cell["path"],
            cell["state"],
            cell["scenario"],
            cell["locale"]
        ]);
        snapshots.push((i, identity, width, file.to_owned(), image.to_owned()));
    }
    // One job per snapshot at its own width, then one per ordered pair of a screen's widths:
    // (cell for fidelity, identity, from, snapshot, to, PNG).
    type Job = (Option<usize>, Value, u32, String, u32, String);
    let mut jobs: Vec<Job> = snapshots
        .iter()
        .filter(|(i, ..)| cells[*i]["observation"]["htmlSnapshot"]["fidelity"].is_null())
        .map(|(i, identity, width, file, image)| {
            (
                Some(*i),
                identity.clone(),
                *width,
                file.clone(),
                *width,
                image.clone(),
            )
        })
        .collect();
    if reflow {
        let mut groups: BTreeMap<String, Vec<(u32, String, String)>> = BTreeMap::new();
        for (_, identity, width, file, image) in &snapshots {
            groups.entry(identity.to_string()).or_default().push((
                *width,
                file.clone(),
                image.clone(),
            ));
        }
        for (key, mut widths) in groups {
            widths.sort();
            let identity: Value = serde_json::from_str(&key).unwrap_or(Value::Null);
            for (from, file, _) in &widths {
                for (to, _, image) in &widths {
                    if from != to {
                        jobs.push((
                            None,
                            identity.clone(),
                            *from,
                            file.clone(),
                            *to,
                            image.clone(),
                        ));
                    }
                }
            }
        }
    }
    // Snapshot and PNG names are hashes of their content, so a pair measured before with the same
    // dui and Chromium build has the same result: it is read back instead of rendered again.
    let exe = executable();
    let build = json!([
        crate::update::VERSION,
        exe.to_string_lossy(),
        fs::metadata(&exe)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs()),
    ]);
    let cache = crate::archive::home_dir()
        .ok()
        .map(|home| home.join("reflow"));
    let cache_file = |(_, _, _, file, to, image): &Job| {
        use sha2::{Digest, Sha256};
        let key = json!([build, file, to, image]).to_string();
        cache
            .as_ref()
            .map(|dir| dir.join(format!("{:x}.json", Sha256::digest(key.as_bytes()))))
    };
    let mut results: Vec<Option<std::result::Result<f64, String>>> = jobs
        .iter()
        .map(|job| {
            cache_file(job)
                .and_then(|path| fs::read(path).ok())
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                .and_then(|v| v["mismatch"].as_f64())
                .map(Ok)
        })
        .collect();
    let todo: Vec<usize> = (0..jobs.len()).filter(|i| results[*i].is_none()).collect();
    let paths: Vec<(std::path::PathBuf, std::path::PathBuf)> = todo
        .iter()
        .map(|&i| (out.join(&jobs[i].3), out.join(&jobs[i].5)))
        .collect();
    let batch: Vec<dui_ports::RenderBackJob<'_>> = todo
        .iter()
        .zip(&paths)
        .map(|(&i, (html, png))| dui_ports::RenderBackJob {
            html,
            width: jobs[i].4,
            png,
        })
        .collect();
    let measured = if batch.is_empty() {
        Vec::new()
    } else {
        measure(&batch)
    };
    let mut first_error = None;
    for (&i, outcome) in todo.iter().zip(measured) {
        match &outcome {
            Ok(mismatch) => {
                if let Some(path) = cache_file(&jobs[i])
                    && let Some(dir) = path.parent()
                    && fs::create_dir_all(dir).is_ok()
                {
                    let _ = fs::write(path, json!({"mismatch": mismatch}).to_string());
                }
            }
            Err(e) => {
                first_error.get_or_insert_with(|| e.clone());
            }
        }
        results[i] = Some(outcome);
    }
    let count = |fidelity: bool, set: &[usize]| {
        set.iter()
            .filter(|&&i| jobs[i].0.is_some() == fidelity)
            .count()
    };
    let reused: Vec<usize> = (0..jobs.len()).filter(|i| !todo.contains(i)).collect();
    let mut pairs = Vec::new();
    for (job, result) in jobs.iter().zip(results) {
        let (cell, identity, from, _, to, _) = job;
        let Some(result) = result else {
            continue;
        };
        if let Some(i) = cell {
            let snapshot = &mut cells[*i]["observation"]["htmlSnapshot"];
            match result {
                Ok(m) => snapshot["fidelity"] = json!((m * 1e4).round() / 1e4),
                Err(e) => snapshot["fidelityError"] = json!(e),
            }
            continue;
        }
        let mut pair = json!({"path": identity[0], "from": from, "to": to});
        for (i, name) in [(1, "state"), (2, "scenario"), (3, "locale")] {
            if !identity[i].is_null() {
                pair[name] = identity[i].clone();
            }
        }
        match result {
            Ok(m) => pair["mismatch"] = json!((m * 1e4).round() / 1e4),
            Err(e) => pair["error"] = json!(e),
        }
        pairs.push(pair);
    }
    let ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let mut fidelity = json!({
        "measured": count(true, &todo),
        "reused": count(true, &reused),
        "ms": ms,
    });
    if let Some(e) = &first_error {
        fidelity["error"] = json!(e);
    }
    let reflow = reflow.then(|| {
        json!({
            "pairs": pairs,
            "measured": count(false, &todo),
            "reused": count(false, &reused),
            "ms": ms,
        })
    });
    (fidelity, reflow)
}
