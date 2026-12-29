//! Opt-in capture of deterministic Chrome references for the offline audit.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
#[path = "../showcase/chrome.rs"]
pub mod chrome;
mod dom;
mod options;
#[path = "../showcase/page_script.rs"]
mod page_script;
#[cfg(test)]
mod parity;
mod server;

use chrome::Page;
use options::Options;
use page_script::inputs;
use serde_json::{Value, json};
use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
    time::Duration,
};
type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

fn capture(opts: &Options, url: &str) -> Result<Value> {
    let language = opts.language.as_ref().map(|s| format!("--lang={s}"));
    let flags = language.as_deref().into_iter().collect::<Vec<_>>();
    let mut chrome = Page::open(&flags, Box::new(|_| Ok(None)))?;
    let version = chrome.call("Browser.getVersion", json!({}))?;
    let baseline = options::baseline()?;
    eprintln!(
        "capture browser={} UA baseline={} (v{})",
        version["product"], baseline["implementation"], baseline["version"]
    );
    chrome.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":opts.width,"height":opts.height,"mobile":false,"deviceScaleFactor":1}),
    )?;
    chrome.call(
        "Emulation.setEmulatedMedia",
        json!({"features":[
            {"name":"prefers-color-scheme","value":opts.scheme},
            {"name":"prefers-reduced-motion","value":"reduce"}
        ]}),
    )?;
    let mut record = opts.determinism.clone();
    let ui = if let Some(tag) = &opts.language {
        Some(tag.clone())
    } else {
        chrome.call(
            "Runtime.evaluate",
            json!({"expression":"navigator.language","returnByValue":true}),
        )?["result"]["value"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    if let Some(ui) = ui {
        if record.get("fontMinimums").is_none()
            && let Some(sizes) = options::minimums(env::consts::OS, &ui)?
        {
            record["fontMinimums"] = sizes;
        }
        record["uiLanguage"] = json!(ui);
    }
    page_script::apply(&mut chrome, &record)?;
    let nav = chrome.call("Page.navigate", json!({"url":url}))?;
    if let Some(error) = nav["errorText"].as_str().filter(|e| !e.is_empty()) {
        return Err(format!("Chrome navigation failed: {error}").into());
    }
    let mut state = dom::Stability::default();
    let mut snapshot = json!({"href":url,"elements":[]});
    let mut settled = false;
    let read = dom::expression();
    for _ in 0..25 {
        chrome.wait(Duration::from_millis((opts.settle / 2).max(50) as u64))?;
        let ready = chrome
            .evaluate("Promise.resolve(document.fonts?.ready).then(()=>document.readyState)")?;
        if ready != "complete" {
            continue;
        }
        let raw = chrome.evaluate(&read)?;
        if raw.is_null() {
            continue;
        }
        snapshot = dom::convert(raw)?;
        if state.observe(&snapshot)? {
            settled = true;
            break;
        }
    }
    Ok(
        json!({"url":snapshot["href"],"viewport":{"width":opts.width,"height":opts.height},
        "colorScheme":opts.scheme,"settle":{"settled":settled,"quietMs":opts.settle},
        "determinism":record,"elements":snapshot["elements"]}),
    )
}

fn run(opts: Options) -> Result {
    let dump = if let Some(url) = &opts.url {
        capture(&opts, url)?
    } else {
        let html = opts.html.as_deref().ok_or(options::USAGE)?;
        server::with_html(
            Path::new(html),
            opts.root.as_deref().map(Path::new),
            |url| capture(&opts, url),
        )?
    };
    let out = std::path::absolute(&opts.out)?;
    if let Some(dir) = out.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(&out, format!("{}\n", serde_json::to_string_pretty(&dump)?))?;
    let env = &dump["determinism"];
    println!(
        "captured {} elements ({}, fixedNow={}, seed={}) -> {}",
        dump["elements"].as_array().ok_or("missing elements")?.len(),
        env["locale"].as_str().ok_or("missing locale")?,
        env["fixedNow"],
        env["seed"],
        out.display()
    );
    Ok(())
}

fn main() -> ExitCode {
    match Options::parse(env::args().skip(1)).and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            if e.to_string() == options::USAGE {
                ExitCode::from(2)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}
