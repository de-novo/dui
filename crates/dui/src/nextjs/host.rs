//! Starts the Next.js dev server or the configured host and captures through a browser on first use.

use crate::{
    chromium::Browser,
    ports::Renderer,
    universal_web::{UniversalSession, start_universal_session},
};
use dui_core::surface::UnrenderableReason;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn next_binary(project: &Path) -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("DUI_NEXT_BIN") {
        let path = PathBuf::from(explicit);
        return path.is_file().then_some(path);
    }
    let local_bin = project.join("node_modules/.bin/next");
    if local_bin.is_file() {
        return Some(local_bin);
    }
    Command::new("next")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()
        .filter(|s| s.success())
        .map(|_| PathBuf::from("next"))
}

pub(super) fn next_host_spec(project: &Path, spec: &Value) -> Result<Value, UnrenderableReason> {
    if let Some(url) = spec["url"].as_str() {
        return Ok(json!({ "host": "url", "url": url }));
    }
    if let Some(cmd) = spec.get("command") {
        let mut mapped = spec.clone();
        mapped["host"] = json!("command");
        mapped["command"] = cmd.clone();
        return Ok(mapped);
    }
    if let Some(static_root) = spec["staticRoot"].as_str() {
        return Ok(json!({
            "host": "static",
            "root": static_root,
            "spaFallback": spec["spaFallback"].as_bool().unwrap_or(false),
        }));
    }
    let Some(next_bin) = next_binary(project) else {
        return Err(UnrenderableReason::new(
            "no-next-binary",
            "next executable not found (install Next.js 16 or pass `url`/`command`/`staticRoot`)",
        ));
    };
    let mut mapped = spec.clone();
    mapped["host"] = json!("command");
    mapped["command"] = json!([
        next_bin.to_string_lossy().into_owned(),
        "dev",
        "--hostname",
        "127.0.0.1"
    ]);
    Ok(mapped)
}

pub(super) struct LazyNextBrowser<'a> {
    pub(super) project: &'a Path,
    pub(super) host_spec: Value,
    pub(super) exe: PathBuf,
    pub(super) profile: Option<tempfile::TempDir>,
    pub(super) session: Option<UniversalSession>,
    pub(super) browser: Option<Browser>,
}

impl Renderer for LazyNextBrowser<'_> {
    fn capture(
        &mut self,
        spec: &Value,
        input: &Value,
        width: u32,
        image: &Path,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        if self.browser.is_none() {
            let session = start_universal_session(self.project, &self.host_spec)
                .map_err(|(_, v)| v.to_string())?;
            let profile = tempfile::tempdir()?;
            let browser = Browser::local(&self.exe, profile.path(), session.port())?;
            self.session = Some(session);
            self.profile = Some(profile);
            self.browser = Some(browser);
        }
        let browser = self.browser.as_mut().ok_or("browser unavailable")?;
        browser.capture(spec, input, width, image)
    }
}
