//! The picture and the facts of a page that is at rest in Chrome.

use crate::chrome::Chrome;
use base64::Engine;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs, thread,
    time::{Duration, Instant},
};

const SETTLE_TIME: Duration = Duration::from_secs(25);
const QUIET: Duration = Duration::from_millis(800);
/// The timers of a page start only once its scripts have arrived.
const LOADING: Duration = Duration::from_millis(1500);

/// One line of the list: what to open, how large, and where the results go.
pub struct Target {
    pub url: String,
    pub out: String,
    pub width: u32,
    pub height: u32,
    /// What the app finds in its local storage, as an object.
    pub storage: Value,
    /// The moment to show, in the time of the page; earlier quiet does not count.
    pub moment: Duration,
}

/// What the network did while the page came to rest.
#[derive(Default)]
struct Network {
    open: BTreeSet<String>,
    failed: Vec<String>,
    status: Option<u64>,
}

impl Network {
    fn take(&mut self, events: Vec<Value>) {
        for event in events {
            let params = &event["params"];
            let id = params["requestId"].as_str().unwrap_or_default().to_owned();
            match event["method"].as_str().unwrap_or_default() {
                "Network.requestWillBeSent" => {
                    self.open.insert(id);
                }
                "Network.loadingFinished" => {
                    self.open.remove(&id);
                }
                "Network.loadingFailed" => {
                    self.open.remove(&id);
                    self.failed
                        .push(format!("{} {}", params["type"], params["errorText"]));
                }
                "Network.responseReceived" => self.answer(params),
                "Runtime.exceptionThrown" => {
                    let details = &params["exceptionDetails"];
                    let text = details["exception"]["description"]
                        .as_str()
                        .unwrap_or("thrown");
                    self.failed.push(format!(
                        "exception {}",
                        text.lines().next().unwrap_or_default()
                    ));
                }
                _ => {}
            }
        }
    }

    fn answer(&mut self, params: &Value) {
        let status = params["response"]["status"].as_u64().unwrap_or_default();
        if params["type"] == "Document" && self.status.is_none() {
            self.status = Some(status);
        }
        if status >= 400 {
            self.failed.push(format!(
                "{status} {}",
                params["response"]["url"].as_str().unwrap_or_default()
            ));
        }
    }
}

/// Waits until `moment` has passed and the page and its network are quiet, and returns the last
/// state with `settled`.
fn settle(
    chrome: &mut Chrome,
    tab: &str,
    network: &mut Network,
    moment: Duration,
) -> Result<Value, String> {
    let start = Instant::now();
    let (mut form, mut since, mut scrolled) = (Value::Null, Instant::now(), false);
    loop {
        thread::sleep(Duration::from_millis(100));
        network.take(chrome.take_events());
        let mut state = chrome.evaluate(tab, include_str!("settle.js"))?;
        let late = start.elapsed() > SETTLE_TIME;
        let pending = state["pending"].as_u64() != Some(0);
        let busy = pending
            || !network.open.is_empty()
            || state["ready"] != true
            || state["fonts"] != "loaded"
            || state["moving"].as_u64() != Some(0);
        // A page may keep one request open for good; its form is what counts then.
        let early = start.elapsed() < Duration::from_secs(8);
        if state["form"] != form || pending || (busy && early) {
            since = Instant::now();
        }
        form = state["form"].clone();
        if pending && !scrolled && start.elapsed() > Duration::from_secs(3) {
            scrolled = true;
            chrome.evaluate(tab, include_str!("scroll.js"))?;
            since = Instant::now();
            continue;
        }
        let shown = moment.is_zero() || start.elapsed() > moment + LOADING;
        if late || (shown && since.elapsed() > QUIET) {
            state["settled"] = json!(!late);
            state["open"] = json!(network.open.len());
            state["scrolled"] = json!(scrolled);
            state["waitedMs"] = json!(start.elapsed().as_millis() as u64);
            return Ok(state);
        }
    }
}

fn prepare(chrome: &mut Chrome, tab: &str, target: &Target, script: &str) -> Result<(), String> {
    let mut call = |method: &str, params: Value| chrome.call(Some(tab), method, params);
    for domain in ["Page.enable", "Network.enable", "Runtime.enable"] {
        call(domain, json!({}))?;
    }
    let (width, height) = (target.width, target.height);
    call(
        "Emulation.setDeviceMetricsOverride",
        json!({ "width": width, "height": height, "deviceScaleFactor": 1, "mobile": false }),
    )?;
    call(
        "Emulation.setEmulatedMedia",
        json!({ "features": [{ "name": "prefers-color-scheme", "value": "light" }] }),
    )?;
    // The page a person looks at has the focus, so its focused field shows it.
    call(
        "Emulation.setFocusEmulationEnabled",
        json!({ "enabled": true }),
    )?;
    call("Emulation.setLocaleOverride", json!({ "locale": "en-US" }))?;
    call(
        "Emulation.setTimezoneOverride",
        json!({ "timezoneId": "UTC" }),
    )?;
    call(
        "Network.setExtraHTTPHeaders",
        json!({ "headers": { "Accept-Language": "en" } }),
    )?;
    call(
        "Page.addScriptToEvaluateOnNewDocument",
        json!({ "source": script }),
    )?;
    let storage = format!(
        "try {{ for (const [k, v] of Object.entries({})) localStorage.setItem(k, v); }} catch {{}}",
        target.storage
    );
    call(
        "Page.addScriptToEvaluateOnNewDocument",
        json!({ "source": storage }),
    )?;
    Ok(())
}

/// Takes `OUT.png` and `OUT.json` of a page in a browser context of its own.
pub fn capture(chrome: &mut Chrome, target: &Target, script: &str) -> Result<Value, String> {
    let context = chrome.call(None, "Target.createBrowserContext", json!({}))?;
    let context = context["browserContextId"].clone();
    let made = chrome.call(
        None,
        "Target.createTarget",
        json!({ "url": "about:blank", "browserContextId": context }),
    )?;
    let attached = chrome.call(
        None,
        "Target.attachToTarget",
        json!({ "targetId": made["targetId"], "flatten": true }),
    )?;
    let tab = attached["sessionId"]
        .as_str()
        .ok_or("no session")?
        .to_owned();
    let result = visit(chrome, &tab, target, script);
    chrome.call(
        None,
        "Target.disposeBrowserContext",
        json!({ "browserContextId": context }),
    )?;
    chrome.take_events();
    result
}

fn visit(chrome: &mut Chrome, tab: &str, target: &Target, script: &str) -> Result<Value, String> {
    prepare(chrome, tab, target, script)?;
    let gone = chrome.call(Some(tab), "Page.navigate", json!({ "url": target.url }))?;
    if let Some(error) = gone["errorText"].as_str() {
        return Err(error.to_owned());
    }
    let mut network = Network::default();
    let state = settle(chrome, tab, &mut network, target.moment)?;
    // The caret blinks; the focus stays.
    chrome.evaluate(tab, "document.activeElement instanceof HTMLElement && document.activeElement.style.setProperty('caret-color', 'transparent')")?;
    chrome.evaluate(
        tab,
        "new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(0))))",
    )?;
    let mut facts = chrome.evaluate(tab, include_str!("page.js"))?;
    let shot = chrome.call(
        Some(tab),
        "Page.captureScreenshot",
        json!({ "format": "png" }),
    )?;
    let bytes = shot["data"].as_str().unwrap_or_default();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(bytes)
        .map_err(|error| error.to_string())?;
    fs::write(format!("{}.png", target.out), bytes).map_err(|error| error.to_string())?;
    facts["settle"] = state;
    facts["status"] = json!(network.status);
    facts["failed"] = json!(network.failed);
    fs::write(format!("{}.json", target.out), facts.to_string())
        .map_err(|error| error.to_string())?;
    Ok(facts)
}
