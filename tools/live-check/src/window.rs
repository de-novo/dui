//! Drive the real web viewer. DevTools sends every change of the report attribute, including
//! two paints between reads. Polling just the last value would miss a single blank frame.

#[path = "../../../adapters/render-gpui/tools/real-apps/src/chrome.rs"]
mod chrome;

use crate::plan::Plan;
use chrome::Chrome;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    env,
    error::Error,
    thread,
    time::{Duration, Instant},
};

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Only the sequential stages of picture preparation. The nested worker steps and
/// the viewer's own layout are not additional work before the model was ready.
#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Times {
    at_ms: Option<f64>,
    load_ms: Option<f64>,
    convert_ms: Option<f64>,
    expand_ms: Option<f64>,
    file_ms: Option<f64>,
}

impl Times {
    pub fn began(&self) -> Option<f64> {
        Some(self.at_ms? - self.load_ms.or(self.convert_ms)? - self.expand_ms? - self.file_ms?)
    }
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub screen: String,
    pub condition: String,
    pub reason: Option<String>,
    #[serde(default)]
    pub times: Option<Times>,
    pub number: Option<u64>,
    pub painted: Option<u64>,
    pub painted_at_ms: Option<f64>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub at_ms: f64,
    pub blank: usize,
    pub waiting: usize,
    pub inexact: usize,
    pub in_view: Vec<String>,
    pub live: Vec<Card>,
    pub pan: [f64; 2],
    pub zoom: f64,
    pub selection: Value,
    pub state: Option<String>,
}

impl Frame {
    pub fn card(&self, screen: &str) -> Option<&Card> {
        self.live.iter().find(|card| card.screen == screen)
    }

    pub fn exact(&self, screen: &str) -> Option<&Card> {
        self.complete(screen).filter(|c| c.condition == "current")
    }

    pub fn complete(&self, screen: &str) -> Option<&Card> {
        let card = self.card(screen)?;
        (self.blank == 0
            && self.inexact == 0
            && self.waiting == 0
            && self.in_view.iter().any(|name| name == screen)
            && card.number.is_some()
            && card.number == card.painted
            && card.painted_at_ms.is_some())
        .then_some(card)
    }
}

pub struct Window {
    chrome: Chrome,
    tab: String,
    pub frame: Frame,
    requests: std::collections::BTreeMap<u64, String>,
}

impl Window {
    pub fn open(plan: &Plan) -> Result<Self> {
        // Match the graphics backend used by scripts/verify-gpui-viewer.mts.
        let graphics: &[&str] = if cfg!(target_os = "macos") {
            &[
                "--use-angle=metal",
                "--ignore-gpu-blocklist",
                "--enable-gpu",
            ]
        } else if cfg!(target_os = "linux") {
            &["--enable-unsafe-swiftshader", "--use-angle=swiftshader"]
        } else {
            &[]
        };
        let mut chrome = Chrome::start(&env::var("DUI_CHROMIUM")?, graphics)?;
        let page = chrome.call(None, "Target.createTarget", json!({"url":"about:blank"}))?;
        let session = chrome.call(
            None,
            "Target.attachToTarget",
            json!({"targetId":page["targetId"],"flatten":true}),
        )?;
        let tab = session["sessionId"]
            .as_str()
            .ok_or("no Chrome tab")?
            .to_owned();
        chrome.call(
            Some(&tab),
            "Emulation.setDeviceMetricsOverride",
            json!({"width":1440,"height":920,"mobile":false,"deviceScaleFactor":1}),
        )?;
        chrome.call(Some(&tab), "Page.navigate", json!({"url":plan.viewer}))?;
        let ready = |chrome: &mut Chrome, tab: &str| {
            chrome.evaluate(
                tab,
                "JSON.parse(document.documentElement?.dataset.duiGpui || '{}')",
            )
        };
        let start = Instant::now();
        let route = plan.shown.strip_prefix("route:").unwrap_or(&plan.shown);
        loop {
            let status = ready(&mut chrome, &tab)?;
            if status["ready"] == true {
                if status["viewport"] != json!([plan.width, plan.height]) {
                    return Err(format!("viewer viewport {}", status["viewport"]).into());
                }
                break;
            }
            if start.elapsed() > Duration::from_secs(90) {
                return Err(format!("viewer did not open: {}", status["error"]).into());
            }
            thread::sleep(Duration::from_millis(100));
        }
        // Source inventory and discovery must work on the initial map without input.
        if plan.cold.as_ref().and_then(|cold| cold.started).is_none() {
            // Filter to the family of cards, choose the requested one and fit them together.
            chrome.evaluate(&tab,&format!("(()=>{{const f=document.querySelector('#find'); f.value={}; f.dispatchEvent(new Event('input'))}})()",json!(route)))?;
            let mut last = Value::Null;
            let mut moved = false;
            loop {
                let status = ready(&mut chrome, &tab)?;
                if status["selection"]["route"] == route {
                    break;
                }
                if start.elapsed() > Duration::from_secs(120) {
                    return Err(
                        format!("could not select {route}, got {}", status["selection"]).into(),
                    );
                }
                if status["filter"] == route && (!moved || status["selected"] != last) {
                    last = status["selected"].clone();
                    if !moved {
                        key(&mut chrome, &tab, "Enter", "Enter", 13)?;
                        chrome.evaluate(&tab, "document.querySelector('textarea').focus()")?;
                    }
                    key(&mut chrome, &tab, "ArrowRight", "ArrowRight", 39)?;
                    moved = true;
                }
                thread::sleep(Duration::from_millis(50));
            }
            key(&mut chrome, &tab, "m", "KeyM", 77)?;
        }
        chrome.call(Some(&tab), "DOM.enable", json!({}))?;
        chrome.call(Some(&tab), "DOM.getDocument", json!({"depth":1}))?;
        let status = ready(&mut chrome, &tab)?;
        let frame = serde_json::from_value(status)?;
        chrome.take_events();
        Ok(Self {
            chrome,
            tab,
            frame,
            requests: Default::default(),
        })
    }

    /// Keep the responses already fetched by this tab. The server discards a previous
    /// model as soon as a newer one is ready, often before any client can ask for it.
    pub fn record_models(&mut self) -> Result<()> {
        self.requests.clear();
        self.chrome.call(
            Some(&self.tab),
            "Network.enable",
            json!({
                "maxTotalBufferSize":128*1024*1024,"maxResourceBufferSize":16*1024*1024
            }),
        )?;
        Ok(())
    }

    pub fn model(&mut self, number: u64) -> Result<Value> {
        let id = self
            .requests
            .get(&number)
            .ok_or_else(|| format!("no request for picture {number}"))?;
        let response = self.chrome.call(
            Some(&self.tab),
            "Network.getResponseBody",
            json!({"requestId":id}),
        )?;
        let text = response["body"].as_str().ok_or("missing model body")?;
        Ok(dui_core::source_model::unshare_styles(
            serde_json::from_str(text)?,
        )?)
    }

    pub fn stop_recording(&mut self) -> Result<()> {
        self.chrome
            .call(Some(&self.tab), "Network.disable", json!({}))?;
        self.requests.clear();
        Ok(())
    }

    /// The command is a barrier. Read the events sent before its reply, in order.
    pub fn drain(&mut self, mut visit: impl FnMut(&Frame)) -> Result<()> {
        self.chrome.evaluate(&self.tab, "0")?;
        for event in self.chrome.take_events() {
            let params = &event["params"];
            match event["method"].as_str() {
                Some("Network.responseReceived") => {
                    if let Some(url) = params["response"]["url"].as_str()
                        && let Some((_, suffix)) = url.split_once("/api/live/model?number=")
                        && let Some(number) = suffix.split('&').next().and_then(|s| s.parse().ok())
                        && let Some(id) = params["requestId"].as_str()
                        && params["response"]["status"].as_f64() == Some(200.)
                    {
                        self.requests.insert(number, id.to_owned());
                    }
                }
                Some("DOM.attributeModified") if params["name"] == "data-dui-gpui" => {
                    let data = params["value"].as_str().ok_or("missing viewer report")?;
                    self.frame = serde_json::from_str(data)?;
                    visit(&self.frame);
                }
                Some("DOM.documentUpdated" | "Inspector.detached") => {
                    return Err("lost the viewer".into());
                }
                _ => {}
            }
        }
        Ok(())
    }
}

fn key(chrome: &mut Chrome, tab: &str, key: &str, code: &str, number: u32) -> Result<()> {
    for kind in ["keyDown", "keyUp"] {
        chrome.call(
            Some(tab),
            "Input.dispatchKeyEvent",
            json!({
                "type":kind,"key":key,"code":code,"windowsVirtualKeyCode":number
            }),
        )?;
    }
    Ok(())
}
