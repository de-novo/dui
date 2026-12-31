//! Owns opening the overlays of a screen and recording each one.

use super::{
    Result,
    connection::Browser,
    keyboard::Key,
    overlay_reads::{self, Trigger},
    render_tree::render_tree,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::Path};

const MAX_OVERLAYS: usize = 4;

/// The overlays found on one screen so far.
struct OverlayScan<'a> {
    session: &'a str,
    width: u32,
    out_dir: &'a Path,
    overlays: Vec<Value>,
    slugs: BTreeSet<String>,
}

/// The overlay that a trigger opened.
struct Overlay {
    slug: String,
    title: String,
    render_tree: Value,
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
            .evaluate(session, "globalThis.__duiRuntime.overlayTriggers()")
            .ok()?;
        let mut scan = OverlayScan {
            session,
            width,
            out_dir,
            overlays: Vec::new(),
            slugs: BTreeSet::new(),
        };
        for trigger in &overlay_reads::triggers(&listed)? {
            if scan.overlays.len() >= MAX_OVERLAYS {
                break;
            }
            self.probe_overlay_trigger(&mut scan, trigger);
        }
        Some(scan.overlays)
    }

    fn probe_overlay_trigger(&mut self, scan: &mut OverlayScan<'_>, trigger: &Trigger) {
        // A header trigger (same label and rectangle) opens the same overlay on every
        // screen, so it is probed once per width and later screens reuse the result.
        let probe_key = trigger
            .is_in_header
            .then(|| format!("{}|{}|{:?}", scan.width, trigger.label, trigger.rect));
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
            &format!("globalThis.__duiRuntime.openOverlay({})", trigger.index),
        ) else {
            return;
        };
        if opened["opened"] != true {
            if let Some(key) = probe_key {
                self.overlay_probes.insert(key, None);
            }
            return;
        }
        let is_preview = overlay_reads::is_image_preview(&opened["preview"]);
        let overlay = if is_preview {
            None
        } else {
            self.read_overlay(session, trigger)
        };
        let captured = overlay
            .as_ref()
            .and_then(|overlay| self.capture_overlay(scan, trigger, overlay));
        let is_new = captured.is_some();
        scan.overlays.extend(captured);
        let dismissal = self.dismiss_overlay(session);
        if let (Some(dismissal), Some(overlay), Some(last)) =
            (dismissal, overlay, scan.overlays.last_mut())
            && last["slug"] == *overlay.slug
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
            } else if is_preview {
                self.overlay_probes.insert(key, None);
            }
        }
    }

    /// Reads the open overlay once its entrance and its lazy content have finished.
    fn read_overlay(&mut self, session: &str, trigger: &Trigger) -> Option<Overlay> {
        let reading = self
            .evaluate_async(session, "globalThis.__duiRuntime.readOverlay()")
            .ok()
            .filter(Value::is_object)?;
        let (title, slug) = overlay_reads::dialog_name(&reading["name"], &trigger.label);
        Some(Overlay {
            title,
            slug: if slug.is_empty() {
                format!("dialog-{}", trigger.place)
            } else {
                slug
            },
            render_tree: render_tree(&reading).into(),
        })
    }

    /// Saves an image of the open overlay, unless this screen already showed it.
    fn capture_overlay(
        &mut self,
        scan: &mut OverlayScan<'_>,
        trigger: &Trigger,
        overlay: &Overlay,
    ) -> Option<Value> {
        let slug = &overlay.slug;
        if !scan.slugs.insert(slug.clone()) {
            return None;
        }
        let image = self.screenshot_without_caret(scan.session).ok()?;
        let digest = format!("{:x}", Sha256::digest(&image));
        let file_name = format!("{}-overlay-{}-{slug}.png", &digest[..16], scan.width);
        fs::write(scan.out_dir.join(&file_name), &image).ok()?;
        Some(json!({
            "slug": slug,
            "title": overlay.title,
            "triggerLabel": trigger.label,
            "scope": trigger.scope(),
            "image": file_name,
            "width": scan.width,
            "renderTree": overlay.render_tree,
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
