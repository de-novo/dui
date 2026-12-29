//! Explicit verification only. Never invoked by the viewer or mapping paths.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
#[path = "../../../../adapters/render-gpui/tools/real-apps/src/chrome.rs"]
pub mod chrome;
mod selectors;
mod text;
use chrome::Chrome;
use serde_json::{Value, json};
use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;
const USAGE: &str = "usage: cargo run --locked -p dui-check --example chrome-measure -- text|shaping|selectors --cases cases.json --out reference.json";

fn arguments(mut args: impl Iterator<Item = String>) -> Option<(String, PathBuf, PathBuf)> {
    let mode = args.next()?;
    if !matches!(mode.as_str(), "text" | "shaping" | "selectors") {
        return None;
    }
    let (mut cases, mut out) = (None, None);
    while let Some(flag) = args.next() {
        let value = args
            .next()
            .filter(|s| !s.is_empty() && !s.starts_with("--"))?;
        match flag.as_str() {
            "--cases" => cases = Some(value.into()),
            "--out" => out = Some(value.into()),
            _ => return None,
        }
    }
    Some((mode, cases?, out?))
}

fn browser() -> Result<String> {
    env::var("DUI_CHROMIUM")
        .into_iter()
        .chain(
            [
                "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
                "/usr/bin/google-chrome",
                "/usr/bin/chromium",
                "/usr/bin/chromium-browser",
            ]
            .into_iter()
            .map(String::from),
        )
        .find(|s| Path::new(s).is_file())
        .ok_or_else(|| "Chrome/Chromium binary not found; set DUI_CHROMIUM".into())
}

struct Page {
    chrome: Chrome,
    tab: String,
}

impl Page {
    fn open(binary: &str) -> Result<Self> {
        let mut chrome = Chrome::start(
            binary,
            &["--disable-gpu", "--disable-dev-shm-usage", "--no-sandbox"],
        )?;
        let target = chrome.call(None, "Target.createTarget", json!({"url":"about:blank"}))?;
        let attached = chrome.call(
            None,
            "Target.attachToTarget",
            json!({"targetId":target["targetId"],"flatten":true}),
        )?;
        let tab = attached["sessionId"]
            .as_str()
            .ok_or("missing tab session")?
            .to_owned();
        Ok(Self { chrome, tab })
    }

    fn read(&mut self, expression: &str) -> Result<Value> {
        Ok(self.chrome.evaluate(&self.tab, expression)?)
    }

    fn browser(&mut self) -> Result<String> {
        let version = self.chrome.call(None, "Browser.getVersion", json!({}))?;
        let product = version["product"].as_str().ok_or("no version of Chrome")?;
        let (os, cpu) = (env::consts::OS, env::consts::ARCH);
        Ok(format!("{} on {os} {cpu}", product.replace('/', " ")))
    }
}

fn run(mode: &str, cases: &Path, out: &Path) -> Result {
    if mode == "selectors" {
        return selectors::measure(&mut Page::open(&browser()?)?, cases, out);
    }
    let inputs: Value = serde_json::from_slice(&fs::read(cases)?)?;
    let plan = text::Plan::new(
        mode,
        &inputs,
        cases.parent().ok_or("missing fixture directory")?,
    )?;
    let binary = browser()?;
    let mut page = Page::open(&binary)?;
    let result = plan.measure(&mut page, &binary)?;
    fs::write(out, format!("{}\n", serde_json::to_string_pretty(&result)?))?;
    Ok(())
}

fn main() -> ExitCode {
    let Some((mode, cases, out)) = arguments(env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match run(&mode, &cases, &out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[test]
fn requires_mode_cases_and_destination() {
    let parse = |s: &str| arguments(s.split_whitespace().map(str::to_owned));
    assert!(parse("text --cases a").is_none());
    assert!(parse("shaping --cases --out b").is_none());
    assert!(parse("other --cases a --out b").is_none());
    assert!(parse("shaping --out b --cases a").is_some());
}
