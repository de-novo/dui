//! Owns drawing HTML snapshots in browsers and comparing them with their PNGs.

use super::{Result, connection::Browser, full_page::beyond_viewport, install::executable};
use base64::{Engine, engine::general_purpose::STANDARD};
use dui_ports::RenderBackJob;
use serde_json::json;
use std::{
    fs,
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

const LOAD_TIMEOUT: Duration = Duration::from_secs(10);

/// The share of pixels that differ, or why it could not be measured.
pub(super) type Mismatch = std::result::Result<f64, String>;

/// Waits until fonts and images are loaded and drawn.
const RESOURCES_DRAWN: &str = "document.fonts.ready.then(() => Promise.all([...document.images].map(i => i.complete ? 0 : new Promise(r => { i.onload = i.onerror = r; })))).then(() => new Promise(r => setTimeout(r, 30)))";

impl Browser {
    /// Open `path` in this browser's render-back tab at `width` × the PNG's height and return the share of pixels that
    /// differ from `png`.
    fn render_back(&mut self, path: &Path, width: u32, png: &[u8]) -> Result<f64> {
        let height = u32::from_be_bytes(png.get(20..24).ok_or("short PNG")?.try_into()?);
        let session = self.render_back_tab()?;
        let drawn = self.draw_file(&session, path, width, height);
        let result = drawn.and_then(|image| Ok(dui_app::diff::png_mismatch(png, &image, 24)?));
        if result.is_err() {
            // A broken tab is replaced on the next capture.
            self.render_back_session = None;
        }
        result
    }

    fn render_back_tab(&mut self) -> Result<String> {
        if let Some(session) = &self.render_back_session {
            return Ok(session.clone());
        }
        let target =
            self.call(None, "Target.createTarget", json!({"url": "about:blank"}))?["targetId"]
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
        Ok(session)
    }

    fn draw_file(
        &mut self,
        session: &str,
        path: &Path,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>> {
        // A hidden tab neither paints nor runs animation frames.
        self.call(Some(session), "Page.bringToFront", json!({}))?;
        self.set_viewport(session, width, height)?;
        let url = format!("file://{}", path.display());
        self.call(Some(session), "Page.navigate", json!({"url": url}))?;
        // The tab is reused: wait until it shows this snapshot, fully loaded.
        let loaded = format!(
            "document.URL === {} && document.readyState === 'complete'",
            serde_json::to_string(&url)?
        );
        let started = Instant::now();
        while !self
            .evaluate(session, &loaded)
            .is_ok_and(|loaded| loaded == true)
        {
            if started.elapsed() > LOAD_TIMEOUT {
                return Err("the snapshot did not load within 10 s".into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        self.call(
            Some(session),
            "Runtime.evaluate",
            json!({"expression": RESOURCES_DRAWN, "awaitPromise": true}),
        )?;
        let shot = self.call(
            Some(session),
            "Page.captureScreenshot",
            beyond_viewport(width, height),
        )?;
        Ok(STANDARD.decode(shot["data"].as_str().ok_or("missing image")?)?)
    }
}

/// Renders HTML snapshots back in `browsers` and compares them with PNGs, `jobs` shared out to
/// one thread per browser. With no browser at hand, up to `concurrency` are launched into `pool`.
pub(crate) fn render_back_in(
    pool: &mut crate::host::BrowserPool,
    single: Option<&mut Browser>,
    concurrency: usize,
    jobs: &[RenderBackJob<'_>],
) -> Vec<Mismatch> {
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
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<Mismatch>>> = Mutex::new(jobs.iter().map(|_| None).collect());
    std::thread::scope(|scope| {
        for browser in browsers.into_iter().take(jobs.len()) {
            let (next, results) = (&next, &results);
            scope.spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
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
