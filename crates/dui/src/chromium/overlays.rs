//! Owns opening the overlays of a screen and recording each one.

use super::{Result, connection::Browser, keyboard::Key};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::Path};

const MAX_TRIGGERS: usize = 12;
const MAX_OVERLAYS: usize = 4;

/// The overlays found on one screen so far.
struct OverlayScan<'a> {
    session: &'a str,
    width: u32,
    out_dir: &'a Path,
    overlays: Vec<Value>,
    slugs: BTreeSet<String>,
}

impl OverlayScan<'_> {
    fn reuse(&mut self, known: Option<&Value>) {
        if let Some(overlay) = known
            && let Some(slug) = overlay["slug"].as_str()
            && self.slugs.insert(slug.to_owned())
        {
            let mut overlay = overlay.clone();
            overlay["probe"] = json!("reused");
            self.overlays.push(overlay);
        }
    }
}

impl Browser {
    /// Opens the screen's overlay triggers one by one. `None` when they cannot be listed.
    pub(super) fn discover_overlays(
        &mut self,
        session: &str,
        width: u32,
        out_dir: &Path,
    ) -> Option<Vec<Value>> {
        let listed = self
            .evaluate(session, "globalThis.__duiRuntime.listOverlayTriggers()")
            .ok()?;
        let mut scan = OverlayScan {
            session,
            width,
            out_dir,
            overlays: Vec::new(),
            slugs: BTreeSet::new(),
        };
        for trigger in listed.as_array()?.iter().take(MAX_TRIGGERS) {
            if scan.overlays.len() >= MAX_OVERLAYS {
                break;
            }
            self.probe_overlay_trigger(&mut scan, trigger);
        }
        Some(scan.overlays)
    }

    fn probe_overlay_trigger(&mut self, scan: &mut OverlayScan<'_>, trigger: &Value) {
        let Some(index) = trigger["index"].as_u64() else {
            return;
        };
        // A header trigger (same label and rectangle) opens the same overlay on every
        // screen, so it is probed once per width and later screens reuse the result.
        let probe_key = (trigger["scope"] == "header")
            .then(|| format!("{}|{}|{}", scan.width, trigger["label"], trigger["rect"]));
        if let Some(known) = probe_key
            .as_ref()
            .and_then(|key| self.overlay_probes.get(key))
        {
            scan.reuse(known.as_ref());
            return;
        }
        let session = scan.session;
        let Ok(opened) = self.evaluate_async(
            session,
            &format!("globalThis.__duiRuntime.openOverlayTrigger({index})"),
        ) else {
            return;
        };
        if opened["opened"] != true {
            if let Some(key) = probe_key {
                self.overlay_probes.insert(key, None);
            }
            return;
        }
        let captured = self.capture_overlay(scan, &opened);
        let is_new = captured.is_some();
        scan.overlays.extend(captured);
        let dismissal = self.dismiss_overlay(session);
        if let (Some(dismissal), Some(last)) = (dismissal, scan.overlays.last_mut())
            && last["slug"] == opened["slug"]
        {
            last["dismissal"] = dismissal;
        }
        let _ = self.evaluate_async(session, "globalThis.__duiRuntime.closeOverlay()");
        // Remember a captured overlay or an image preview. A repeated slug on this
        // screen says nothing about the trigger, so it is probed again next time.
        if let Some(key) = probe_key {
            if is_new {
                self.overlay_probes
                    .insert(key, scan.overlays.last().cloned());
            } else if opened["imagePreview"] == true {
                self.overlay_probes.insert(key, None);
            }
        }
    }

    /// Saves an image of the open overlay, unless it is an image preview or was seen before.
    fn capture_overlay(&mut self, scan: &mut OverlayScan<'_>, opened: &Value) -> Option<Value> {
        let slug = opened["slug"].as_str()?;
        if opened["imagePreview"] == true || !scan.slugs.insert(slug.to_owned()) {
            return None;
        }
        let image = self.screenshot_without_caret(scan.session).ok()?;
        let digest = format!("{:x}", Sha256::digest(&image));
        let file_name = format!("{}-overlay-{}-{slug}.png", &digest[..16], scan.width);
        fs::write(scan.out_dir.join(&file_name), &image).ok()?;
        Some(json!({
            "slug": slug,
            "title": opened["title"],
            "triggerLabel": opened["triggerLabel"],
            "scope": opened["scope"],
            "image": file_name,
            "width": scan.width,
            "renderTree": opened["renderTree"],
        }))
    }

    fn screenshot_without_caret(&mut self, session: &str) -> Result<Vec<u8>> {
        self.hide_caret(session, true)?;
        let shot = self.call(
            Some(session),
            "Page.captureScreenshot",
            json!({"format": "png"}),
        )?;
        self.hide_caret(session, false)?;
        Ok(STANDARD.decode(shot["data"].as_str().ok_or("missing image")?)?)
    }

    /// Did a trusted Escape close the overlay and return focus to its trigger?
    fn dismiss_overlay(&mut self, session: &str) -> Option<Value> {
        let _ = self.press_key(session, Key::Escape);
        self.evaluate_async(session, "globalThis.__duiRuntime.overlayDismissal()")
            .ok()
            .filter(Value::is_object)
    }
}
