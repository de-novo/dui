//! Owns saving a screen as a script-free HTML file.

use super::connection::Browser;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

impl Browser {
    /// Save the page as a script-free HTML snapshot next to the PNG. Its fidelity is measured
    /// after capture, with the other snapshots of the run (`snapshot_render_back`). Failures are
    /// recorded, never fatal: the PNG is the evidence.
    pub(super) fn html_snapshot(&mut self, session: &str, width: u32, out_dir: &Path) -> Value {
        self.network.in_html_snapshot = true;
        let taken = self.evaluate_async(
            session,
            &format!("globalThis.__duiRuntime.htmlSnapshot({width})"),
        );
        self.network.in_html_snapshot = false;
        let snapshot = match taken {
            Ok(value) if value["html"].is_string() => value,
            Ok(value) => {
                return json!({"error": value["error"].as_str().unwrap_or("not serializable")});
            }
            Err(e) => return json!({"error": e.to_string()}),
        };
        let inline = snapshot["html"].as_str().unwrap_or_default();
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
}
