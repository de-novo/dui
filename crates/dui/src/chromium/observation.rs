//! Owns recording a screen once it has settled.

use super::{Result, connection::Browser, overlay_reads, page_reads, settling::ScreenReader};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::Path,
    time::{Duration, Instant},
};

/// The screen to record: an open tab, what the spec wants of it and where its image goes.
#[derive(Clone, Copy)]
struct Shot<'a> {
    session: &'a str,
    spec: &'a Value,
    width: u32,
    png: &'a Path,
}

/// Where a capture spent its time; `navigateMs` and `totalMs` are added by the visit.
#[derive(Default)]
struct Timing {
    settle: u64,
    settle_polls: u32,
    screenshot: u64,
    overlays: u64,
    keyboard: u64,
    snapshot: u64,
}

impl Timing {
    fn report(&self) -> Value {
        json!({
            "settleMs": self.settle,
            "settlePolls": self.settle_polls,
            "screenshotMs": self.screenshot,
            "overlaysMs": self.overlays,
            "keyboardMs": self.keyboard,
            "snapshotMs": self.snapshot,
        })
    }
}

fn ms(duration: Duration) -> u64 {
    duration.as_millis() as u64
}

impl Browser {
    pub(super) fn observe(
        &mut self,
        session: &str,
        spec: &Value,
        width: u32,
        png: &Path,
    ) -> Result<Value> {
        let started = Instant::now();
        let shot = Shot {
            session,
            spec,
            width,
            png,
        };
        let mut timing = Timing::default();
        let reader = ScreenReader::new(spec)?;
        let mut screen = self.settle_screen(session, spec, &reader, width)?;
        timing.settle = ms(started.elapsed());
        timing.settle_polls = screen.polls;

        let shot_started = Instant::now();
        // A state that set a compiler-found dialog open: record the dialog it shows.
        if spec["forcedOverlay"] == true
            && let Ok(mut open) = self.evaluate(session, "globalThis.__duiRuntime.openDialog()")
            && screen.observation.is_object()
        {
            screen.observation["forcedOverlay"] = overlay_reads::forced_dialog(&mut open);
        }
        screen.describe_changes();
        let settled = screen.settled;
        let mut observation = screen.observation;
        self.drop_own_redirect(spec, &mut observation);
        self.read_document(shot, &mut observation)?;
        self.capture_images(shot, &reader, &mut observation, &mut timing)?;
        timing.screenshot = ms(shot_started.elapsed())
            .saturating_sub(timing.keyboard)
            .saturating_sub(timing.snapshot);
        timing.overlays = self.explore(shot, &mut observation)?;

        if !observation.is_object() {
            observation = json!({"ready":false});
        }
        observation["settled"] = json!(settled);
        self.record_evidence(shot, &mut observation)?;
        observation["timing"] = timing.report();
        Ok(observation)
    }

    /// Only the root route, answered by the app itself, reports where it redirected.
    fn drop_own_redirect(&self, spec: &Value, observation: &mut Value) {
        let Some(fields) = observation.as_object_mut() else {
            return;
        };
        let origin = fields.remove("documentOrigin");
        let is_own = origin.as_ref().and_then(Value::as_str)
            == Some(self.network.rules.allowed_origin.as_str());
        if spec["path"] != "/" || !is_own {
            fields.remove("redirectedTo");
        }
    }

    /// Reads the links, and the semantics and locale audit when the spec asks for them.
    fn read_document(&mut self, shot: Shot<'_>, observation: &mut Value) -> Result<()> {
        let Shot { session, spec, .. } = shot;
        // Always collect same-origin navigation anchors so the 2D screen map renders
        // connecting edges between captured screens even when BFS crawling is off.
        let selector = serde_json::to_string(spec["routeSelector"].as_str().unwrap_or("a[href]"))?;
        if let Ok(links) = self.evaluate(
            session,
            &format!("globalThis.__duiRuntime.links({selector})"),
        ) && links.is_object()
        {
            observation["links"] = json!(page_reads::screen_paths(&links));
        }
        if spec["measureSemantics"] == true {
            observation["semantic"] =
                self.evaluate_async(session, "globalThis.__duiRuntime.semantic()")?;
        }
        if spec["locale"].is_string() {
            let reading = self.evaluate(session, "globalThis.__duiRuntime.readLocale()")?;
            observation["localeAudit"] = page_reads::locale_audit(&reading);
        }
        Ok(())
    }

    /// Takes the PNG, the HTML snapshot and the keyboard evidence of the same layout.
    fn capture_images(
        &mut self,
        shot: Shot<'_>,
        reader: &ScreenReader,
        observation: &mut Value,
        timing: &mut Timing,
    ) -> Result<()> {
        let Shot {
            session,
            spec,
            width,
            png,
        } = shot;
        // Hidden before geometry is measured, so the render tree and the image agree.
        let _ = self.hide_caret(session, true);
        let page = self.open_full_page(session, width, &reader.now, observation)?;
        let screenshot = self.full_page_screenshot(session, width, &page);
        // The same moment as the PNG, as HTML (docs/en/web-viewer.md#html-cards): taken before
        // the scrollbar gutter, caret and viewport set for the screenshot are restored, so the
        // snapshot lays out exactly as the PNG did.
        let snapshot_started = Instant::now();
        if spec["htmlSnapshots"] != false
            && let Some(out_dir) = png.parent()
            && screenshot.is_ok()
        {
            observation["htmlSnapshot"] = self.html_snapshot(session, width, out_dir);
        }
        timing.snapshot = ms(snapshot_started.elapsed());
        let _ = self.hide_caret(session, false);
        // Keyboard evidence in the render tree's layout: trusted Tab presses walk the focus order.
        // It costs a CDP round trip per focus stop, so it runs only when an audit asks for it.
        let keyboard_started = Instant::now();
        if (spec["keyboardEvidence"] == true
            || std::env::var("DUI_KEYBOARD_EVIDENCE").is_ok_and(|v| v == "1"))
            && let Some(keyboard) = self.keyboard_walk(session)
        {
            observation["keyboard"] = keyboard;
            timing.keyboard = ms(keyboard_started.elapsed());
        }
        self.close_full_page(session, width, &page)?;
        let image = STANDARD.decode(screenshot?["data"].as_str().ok_or("missing image")?)?;
        fs::write(png, image)?;
        Ok(())
    }

    /// Opens what the captured image does not show: collapsed navigation and overlays. Returns
    /// how long the overlays took.
    fn explore(&mut self, shot: Shot<'_>, observation: &mut Value) -> Result<u64> {
        let Shot { session, spec, .. } = shot;
        // Safely expand collapsed WAI-ARIA nav disclosures to discover hidden submenu links.
        if let Some(selector) = spec["routeSelector"].as_str() {
            let selector = serde_json::to_string(selector)?;
            if let Some(links) = self.navigation_links(session, &selector) {
                observation["links"] = json!(links);
            }
        }
        let started = Instant::now();
        if spec["discoverOverlays"] == true
            && let Some(out_dir) = shot.png.parent()
            && let Some(overlays) = self.discover_overlays(session, shot.width, out_dir)
        {
            if !overlays.is_empty() {
                observation["overlays"] = json!(overlays);
            }
            return Ok(ms(started.elapsed()));
        }
        Ok(0)
    }

    /// The links of the page and of its closed navigation menus. `None` when it cannot be read.
    fn navigation_links(&mut self, session: &str, selector: &str) -> Option<BTreeSet<String>> {
        let reading = self
            .evaluate(
                session,
                &format!("globalThis.__duiRuntime.navigation({selector})"),
            )
            .ok()
            .filter(Value::is_object)?;
        let mut links = BTreeSet::from_iter(page_reads::screen_paths(&reading));
        let chosen = page_reads::safe_disclosures(&reading);
        if !chosen.is_empty() {
            let opened = self
                .evaluate_async(
                    session,
                    &format!("globalThis.__duiRuntime.openNavigation({selector},{chosen:?})"),
                )
                .ok()?;
            links.extend(page_reads::screen_paths(&opened));
        }
        Some(links)
    }

    /// Adds what proves the screen: assertions, script coverage and API traffic.
    fn record_evidence(&mut self, shot: Shot<'_>, observation: &mut Value) -> Result<()> {
        let Shot { session, spec, .. } = shot;
        let assertions = spec.get("assertions").cloned().unwrap_or(json!([]));
        observation["assertions"] = self.evaluate(
            session,
            &format!("globalThis.__duiRuntime.assertions({assertions})"),
        )?;
        observation["responseChecks"] = json!(self.check_responses(session, spec));
        observation["v8Scripts"] = self.script_coverage(session)?;
        self.network.drain_proxy();
        self.network
            .traffic
            .report(observation, &self.network.rules);
        let api_responses = self.collect_api_responses(session, spec);
        if !api_responses.is_empty() {
            observation["apiResponses"] = json!(api_responses);
        }
        observation["screenEvidence"] = dui_core::verification::screen_evidence(spec, observation);
        Ok(())
    }

    /// How many code ranges of each of the app's own scripts ran.
    fn script_coverage(&mut self, session: &str) -> Result<Value> {
        let coverage = self.call(Some(session), "Profiler.takePreciseCoverage", json!({}))?;
        let origin = self.network.rules.allowed_origin.as_str();
        let scripts = coverage["result"].as_array().into_iter().flatten();
        Ok(scripts
            .filter_map(|script| {
                let path = script["url"]
                    .as_str()?
                    .strip_prefix(origin)
                    .filter(|path| path.starts_with('/'))?;
                let ranges: Vec<_> = script["functions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .flat_map(|function| function["ranges"].as_array().into_iter().flatten())
                    .collect();
                let executed = ranges
                    .iter()
                    .filter(|range| range["count"].as_u64().unwrap_or(0) > 0)
                    .count();
                Some(json!({"url": path, "ranges": ranges.len(), "executed": executed}))
            })
            .collect())
    }
}
