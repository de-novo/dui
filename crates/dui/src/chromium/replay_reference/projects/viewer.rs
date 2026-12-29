//! Opt-in measurements of the real WebAssembly viewer. Keep all of the
//! browser work in the independent reference process.
pub(in crate::chromium) mod saves;
use super::super::viewer::{Serving, archive, state};
use super::{Browser, Duration, Instant, Path, Reference, Result, Value, executable, fs, json};
use crate::{loopback, served_page::server_at};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use std::{path::Component, process::Command, thread};

fn measured(page: &mut Reference<'_>, [width, height]: [u32; 2]) -> Result<Value> {
    let deadline = Instant::now() + Duration::from_secs(45);
    let mut switched = false;
    let mut nudged = false;
    loop {
        thread::sleep(Duration::from_millis(75));
        let current = state(page)?.unwrap_or(Value::Null);
        if let Some(problem) = current["error"].as_str().filter(|s| !s.is_empty()) {
            return Err(format!("viewer error: {problem}").into());
        }
        if Instant::now() > deadline {
            return Err(format!("viewport {width}x{height} not painted (ready={} viewport={} cards={} painted={} blank={})",
             current["ready"],current["viewport"],current["cards"],current["painted"],current["blank"]).into());
        }
        if current["ready"] != true {
            continue;
        }
        if !nudged && current["width"].as_f64() == Some(0.) {
            nudged = true;
            for w in [width + 1, width] {
                page.call(
                    "Emulation.setDeviceMetricsOverride",
                    json!({"width":w,"height":height,"deviceScaleFactor":1,"mobile":false}),
                )?;
                thread::sleep(Duration::from_millis(150));
            }
            continue;
        }
        if current["width"].as_f64() != Some(width.into())
            || current["height"].as_f64() != Some(height.into())
            || current["reported"] != 1
            || current["cards"] != 1
            || current["painted"] != 1
            || current["blank"] != 0
            || !current["pendingCard"].is_null()
        {
            continue;
        }
        if current["viewport"][0].as_f64() == Some(width.into())
            && current["viewport"][1].as_f64() == Some(height.into())
        {
            return Ok(current);
        }
        if !switched {
            page.click("#viewport", 0)?;
            switched = true;
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Job {
    case_id: String,
    pass: String,
    size: [u32; 2],
    project: String,
    run: String,
}

impl Job {
    fn valid(&self) -> bool {
        let part = |s: &str| {
            !s.is_empty()
                && s.len() < 160
                && Path::new(s).components().count() == 1
                && matches!(Path::new(s).components().next(), Some(Component::Normal(_)))
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        };
        self.case_id.starts_with("web.replay.project.")
            && [&self.case_id, &self.project, &self.run]
                .into_iter()
                .all(|s| part(s))
            && matches!(self.pass.as_str(), "replay" | "clean")
            && matches!(self.size, [390, 844] | [1440, 920])
    }

    fn capture(&self, root: &Path, cli: &Path) -> Result<()> {
        if !self.valid() {
            return Err("invalid viewer job".into());
        }
        let folder = root.join(&self.case_id).canonicalize()?;
        let home = folder.join(if self.pass == "clean" { "cold" } else { "home" });
        let run = home
            .join(".dui/projects")
            .join(&self.project)
            .join("runs")
            .join(&self.run)
            .canonicalize()?;
        if !run.starts_with(root) || !run.join("expanded-model.json").is_file() {
            return Err("missing local model".into());
        }
        let (_process, origin) = Serving::start(cli, &home, &run, None)?;
        let (url, key) = archive(&origin, &self.run)?;
        let model = origin.join(&format!("/archive/{key}/expanded-model.json"))?;
        let profile = tempfile::tempdir()?;
        let mut browser =
            Browser::viewer(&executable(), profile.path(), origin.port().ok_or("port")?)?;
        let [width, height] = self.size;
        let mut page = Reference::attach(&mut browser, width, height)?;
        page.call(
            "Emulation.setFocusEmulationEnabled",
            json!({"enabled":true}),
        )?;
        page.call("Page.setWebLifecycleState", json!({"state":"active"}))?;
        // Keep the expanded model long enough to compare the response body.
        // The pinned build can exceed the inspector's default resource cache.
        page.call(
            "Network.enable",
            json!({
                "maxTotalBufferSize":128 * 1024 * 1024,
                "maxResourceBufferSize":64 * 1024 * 1024,
            }),
        )?;
        let began = Instant::now();
        page.call("Page.navigate", json!({"url":url.as_str()}))?;
        page.call("Page.bringToFront", json!({}))?;
        // Initial archive metadata can arrive before the executed model.
        // Check the actual response consumed by this tab before measuring.
        measured(&mut page, self.size)?;
        let request = page
            .browser
            .network
            .traffic
            .response_id(model.as_str())
            .ok_or("viewer did not request the expanded model")?
            .clone();
        let response = page.call("Network.getResponseBody", json!({"requestId":request}))?;
        let bytes = crate::chromium::api_evidence::decode_cdp_response_body(&response)
            .ok_or("no response for expanded model")?;
        if bytes != fs::read(run.join("expanded-model.json"))? {
            return Err("viewer fetched a different model".into());
        }
        let first = measured(&mut page, self.size)?;
        let open_ms = began.elapsed().as_millis();
        let picture = page.call(
            "Page.captureScreenshot",
            json!({"format":"png","fromSurface":true}),
        )?;
        let pixels = STANDARD.decode(picture["data"].as_str().ok_or("no screenshot")?)?;
        let report = measured(&mut page, self.size)?;
        if first["renderer"] != "gpui"
            || report["renderer"] != "gpui"
            || report["inView"] != first["inView"]
        {
            return Err("viewer changed while capturing".into());
        }
        let stem = format!("web-{}", self.pass);
        fs::write(folder.join(format!("{stem}.png")), pixels)?;
        fs::write(
            folder.join(format!("{stem}.json")),
            serde_json::to_vec_pretty(&json!({
                "modelBytes":bytes.len(),"state":report,"openMs":open_ms,"run":self.run,"project":self.project,
            }))?,
        )?;
        eprintln!("{} {} painted in {open_ms} ms", self.case_id, self.pass);
        Ok(())
    }
}

pub(in crate::chromium) fn record() -> Result<()> {
    let root = super::root("DUI_REFERENCE_DIR")?;
    let cli = super::root("DUI_REFERENCE_CLI")?;
    let jobs: Vec<Job> = serde_json::from_slice(&fs::read(root.join("viewer-jobs.json"))?)?;
    if jobs.is_empty() || jobs.len() > 12 {
        return Err("invalid job count".into());
    }
    for job in jobs {
        job.capture(&root, &cli)?;
    }
    Ok(())
}
