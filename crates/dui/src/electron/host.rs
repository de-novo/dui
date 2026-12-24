//! Starts the configured renderer host and captures it through a browser with the IPC mocks installed.

use crate::{
    chromium::Browser,
    ports::Renderer,
    universal_web::{UniversalSession, start_universal_session},
};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub(super) fn electron_binary(project: &Path) -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("DUI_ELECTRON") {
        let path = PathBuf::from(explicit);
        return path.is_file().then_some(path);
    }
    let local_bin = project.join("node_modules/.bin/electron");
    if local_bin.is_file() {
        return Some(local_bin);
    }
    Command::new("electron")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()
        .filter(|s| s.success())
        .map(|_| PathBuf::from("electron"))
}

pub(crate) fn build_electron_preload_script(spec: &Value) -> Option<String> {
    let global_name = spec["preloadGlobal"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("electronAPI");
    let mocks = spec.get("ipcMocks").filter(|v| v.is_object())?;
    let global_json = serde_json::to_string(global_name).ok()?;
    let mocks_json = serde_json::to_string(mocks).ok()?;
    Some(format!(
        "(() => {{\n\
         const mocks = {mocks_json};\n\
         const api = {{}};\n\
         for (const [k, v] of Object.entries(mocks)) {{\n\
           api[k] = (..._args) => Promise.resolve(structuredClone(v));\n\
         }}\n\
         if (!globalThis[{global_json}]) {{\n\
           globalThis[{global_json}] = api;\n\
         }}\n\
         globalThis.__duiElectron = {{ runtime: 'electron', preloadGlobal: {global_json} }};\n\
         }})();"
    ))
}

pub(super) fn renderer_host_spec(spec: &Value) -> Value {
    if let Some(url) = spec["rendererUrl"]
        .as_str()
        .or_else(|| spec["url"].as_str())
    {
        return json!({
            "host": "url",
            "url": url,
        });
    }
    if spec.get("rendererCommand").is_some() || spec.get("command").is_some() {
        let mut mapped = spec.clone();
        mapped["host"] = json!("command");
        if let Some(cmd) = spec.get("rendererCommand") {
            mapped["command"] = cmd.clone();
        }
        return mapped;
    }
    let root = spec["rendererRoot"]
        .as_str()
        .or_else(|| spec["root"].as_str())
        .unwrap_or("out/renderer");
    json!({
        "host": "static",
        "root": root,
        "spaFallback": spec["spaFallback"].as_bool().unwrap_or(true),
    })
}

pub(super) struct LazyElectronBrowser<'a> {
    pub(super) project: &'a Path,
    pub(super) manifest_spec: Value,
    pub(super) exe: PathBuf,
    pub(super) profile: Option<tempfile::TempDir>,
    pub(super) session: Option<UniversalSession>,
    pub(super) browser: Option<Browser>,
}

impl Renderer for LazyElectronBrowser<'_> {
    fn capture(
        &mut self,
        spec: &Value,
        input: &Value,
        width: u32,
        image: &Path,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        if self.browser.is_none() {
            let host_spec = renderer_host_spec(&self.manifest_spec);
            let session = start_universal_session(self.project, &host_spec)
                .map_err(|(_, v)| v.to_string())?;
            let profile = tempfile::tempdir()?;
            let browser = Browser::local(&self.exe, profile.path(), session.port())?;
            self.session = Some(session);
            self.profile = Some(profile);
            self.browser = Some(browser);
        }
        let mut capture_spec = spec.clone();
        if let Some(script) = build_electron_preload_script(&self.manifest_spec) {
            let combined = match capture_spec["initScript"].as_str() {
                Some(existing) if !existing.is_empty() => format!("{script}\n{existing}"),
                _ => script,
            };
            capture_spec["initScript"] = json!(combined);
        }
        let browser = self.browser.as_mut().ok_or("browser unavailable")?;
        browser.capture(&capture_spec, input, width, image)
    }

    fn render_back_batch(
        &mut self,
        jobs: &[dui_ports::RenderBackJob<'_>],
    ) -> Vec<Result<f64, String>> {
        crate::chromium::render_back_in(&mut Vec::new(), self.browser.as_mut(), 1, jobs)
    }
}

#[cfg(test)]
mod tests {
    use super::build_electron_preload_script;
    use serde_json::json;

    #[test]
    fn builds_electron_preload_ipc_mock_script() {
        let spec = json!({
            "host": "electron",
            "preloadGlobal": "desktopBridge",
            "ipcMocks": { "getVersion": "45.0.0" }
        });
        let script = build_electron_preload_script(&spec).expect("preload script");
        assert!(script.contains("\"desktopBridge\""));
        assert!(script.contains("\"getVersion\":\"45.0.0\""));
    }
}
