//! Drive the reference browser independently of the model and painter.
use super::{Page, Result, Run};
use base64::{Engine, engine::general_purpose::STANDARD};
use dui_chromium::Chrome;
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

struct Tab<'a> {
    chrome: &'a mut Chrome,
    session: String,
    animations: Vec<Value>,
}

impl Tab<'_> {
    fn send(&mut self, method: &str, params: Value) -> Result<Value> {
        Ok(self.chrome.call(Some(&self.session), method, params)?)
    }
    fn evaluate(&mut self, expr: &str) -> Result {
        self.chrome.evaluate(&self.session, expr)?;
        Ok(())
    }
    fn events(&mut self, method: &str) -> bool {
        let mut seen = false;
        for event in self.chrome.take_events() {
            if event["sessionId"] != self.session {
                continue;
            }
            if event["method"] == "Animation.animationStarted" {
                self.animations.push(event["params"]["animation"].clone());
            }
            seen |= event["method"] == method;
        }
        seen
    }
    fn wait(&mut self, method: &str) -> Result {
        let start = Instant::now();
        while !self.events(method) {
            if start.elapsed() > Duration::from_secs(40) {
                return Err(format!("timeout waiting for {method}").into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    }
    fn screenshot(&mut self) -> Result<Vec<u8>> {
        let reply = self.send(
            "Page.captureScreenshot",
            json!({"format":"png","fromSurface":true,"captureBeyondViewport":false}),
        )?;
        Ok(STANDARD.decode(reply["data"].as_str().ok_or("no screenshot")?)?)
    }
    fn stop_at(&mut self, ms: u64) -> Result {
        self.screenshot()?;
        self.events("");
        if !self.animations.is_empty() {
            return self.marquee(ms as f64);
        }
        // Restart indeterminate progress under virtual time, advancing one paint interval per frame.
        self.send("Emulation.setVirtualTimePolicy", json!({"policy":"pause"}))?;
        self.evaluate("{ document.body.innerHTML = document.body.innerHTML }")?;
        self.screenshot()?;
        for elapsed in (0..ms).step_by(125) {
            self.send(
                "Emulation.setVirtualTimePolicy",
                json!({"policy":"advance","budget":(ms-elapsed).min(125)}),
            )?;
            self.wait("Emulation.virtualTimeBudgetExpired")?;
            self.screenshot()?;
        }
        Ok(())
    }

    fn marquee(&mut self, mut left: f64) -> Result {
        // Chrome starts a separate animation for each round of a marquee.
        for round in 0.. {
            let animation = &self.animations[round];
            let ids = json!([animation["id"]]);
            let duration = animation["source"]["duration"]
                .as_f64()
                .ok_or("missing duration")?;
            let pause = json!({"animations":ids,"paused":true});
            self.send("Animation.setPaused", pause.clone())?;
            self.screenshot()?;
            if left > duration {
                self.send(
                    "Animation.seekAnimations",
                    json!({"animations":ids,"currentTime":duration}),
                )?;
                self.send(
                    "Animation.setPaused",
                    json!({"animations":ids,"paused":false}),
                )?;
                for _ in 0..10 {
                    self.events("");
                    if self.animations.len() > round + 1 {
                        break;
                    }
                    self.screenshot()?;
                }
                self.events("");
                if self.animations.len() > round + 1 {
                    left -= duration;
                    continue;
                }
            }
            self.send(
                "Animation.seekAnimations",
                json!({"animations":ids,"currentTime":left}),
            )?;
            self.send("Animation.setPaused", pause)?;
            return Ok(());
        }
        unreachable!()
    }
}

impl Run {
    pub(super) fn capture(&self, dir: &Path, pages: &[Page]) -> Result {
        let mut options = vec![
            "--hide-scrollbars",
            "--disable-component-update",
            "--disable-translate",
        ];
        if cfg!(target_os = "linux") {
            options.extend(["--no-sandbox", "--disable-dev-shm-usage"]);
        }
        let executable = std::env::var("DUI_CHROME").or_else(|_| dui_chromium::installed())?;
        let mut chrome = Chrome::start(&executable, &options)?;
        for page in pages {
            let session = chrome.open_tab()?;
            let mut tab = Tab {
                chrome: &mut chrome,
                session,
                animations: vec![],
            };
            let target =
                tab.send("Target.getTargetInfo", json!({}))?["targetInfo"]["targetId"].clone();
            tab.send("Page.enable", json!({}))?;
            tab.send("Runtime.enable", json!({}))?;
            tab.send(
                "Emulation.setEmulatedMedia",
                json!({"features":[{"name":"prefers-color-scheme","value":"light"}]}),
            )?;
            tab.send("Emulation.setDeviceMetricsOverride",json!({"width":self.width,"height":self.height,"screenWidth":self.width,"screenHeight":self.height,"deviceScaleFactor":1,"mobile":false}))?;
            let file = page.file(dir);
            if page.time.is_some() {
                tab.send("Animation.enable", json!({}))?;
            }
            let url = url::Url::from_file_path(file).map_err(|_| "invalid page path")?;
            tab.events("");
            tab.send("Page.navigate", json!({"url":url.as_str()}))?;
            tab.wait("Page.loadEventFired")?;
            let name = &page.name;
            tab.evaluate(r#"for (const box of document.querySelectorAll("[data-dui-control-indeterminate]")) box.indeterminate = true"#)?;
            if let Some(ms) = page.time {
                tab.stop_at(ms)?;
            }
            fs::write(dir.join(format!("chrome/{name}.png")), tab.screenshot()?)?;
            chrome.call(None, "Target.closeTarget", json!({"targetId":target}))?;
        }
        Ok(())
    }
}
