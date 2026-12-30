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
            let file = dir.join("pages").join(&page.name).join("chrome.html");
            let change=page.becomes.as_ref().map(|after|format!(r#"{{const box=document.querySelector(".a");getComputedStyle(box).opacity;box.className={};}}"#,json!(after))).unwrap_or_default();
            fs::write(
                &file,
                page.source().replacen(
                    "</body>",
                    &format!("<script>{change}{STOP}</script></body>"),
                    1,
                ),
            )?;
            let url = url::Url::from_file_path(file).map_err(|_| "invalid page path")?;
            tab.events("");
            tab.send("Page.navigate", json!({"url":url.as_str()}))?;
            tab.wait("Page.loadEventFired")?;
            let name = &page.name;
            for time in &page.times {
                tab.evaluate(&format!(
                    "window.moveTo({time},{})",
                    page.progress.unwrap_or_default()
                ))?;
                fs::write(
                    dir.join(format!("chrome/{name}@{time}.png")),
                    tab.screenshot()?,
                )?;
            }
            chrome.call(None, "Target.closeTarget", json!({"targetId":target}))?;
        }
        Ok(())
    }
}

// Pause before first paint, including independent SVG clocks.
const STOP: &str = r#"window.stopped = document.getAnimations();
for (const animation of window.stopped) animation.pause();
// SMIL is not in getAnimations(): each outermost SVG holds the clock of its own animations.
window.clocks = [...document.querySelectorAll("svg")].filter((svg) => !svg.parentElement.closest("svg"));
for (const svg of window.clocks) svg.pauseAnimations();
const startOfRange = ({ rangeStart }) => Number.parseFloat(rangeStart?.offset ?? rangeStart) || 0;
window.moveTo = (time, progress) => {
  for (const animation of window.stopped) {
    animation.currentTime = animation.timeline instanceof ScrollTimeline
      ? CSS.percent(progress * 100 - startOfRange(animation))
      : time;
  }
  for (const svg of window.clocks) svg.setCurrentTime(time / 1000);
  document.documentElement.getBoundingClientRect();
};
window.moveTo(1, 0);
document.getAnimations().forEach((animation) => getComputedStyle(animation.effect.target).opacity);"#;
