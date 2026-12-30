//! Opt-in bounds of an HTML page through the shared Chromium client.
use super::{Bounds, Result};
use dui_chromium::{Chrome, installed};
use serde_json::json;
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

fn measure(page: &Path, width: u32, height: u32, scheme: &str, out: &Path) -> Result<ExitCode> {
    let url = url::Url::from_file_path(page.canonicalize()?).map_err(|()| "invalid HTML path")?;
    let mut chrome = Chrome::start(&installed()?, &[])?;
    let tab = chrome.open_tab()?;
    chrome.call(
        Some(&tab),
        "Emulation.setEmulatedMedia",
        json!({"features":[{"name":"prefers-color-scheme","value":scheme}]}),
    )?;
    chrome.call(Some(&tab), "Emulation.setDeviceMetricsOverride", json!({"width":width,"height":height,"screenWidth":width,"screenHeight":height,"deviceScaleFactor":1,"mobile":false}))?;
    chrome.call(Some(&tab), "Page.enable", json!({}))?;
    let opened = chrome.call(Some(&tab), "Page.navigate", json!({"url":url.as_str()}))?;
    if let Some(error) = opened["errorText"].as_str() {
        return Err(error.to_owned().into());
    }
    let wait = format!(
        "new Promise(done => {{ const ready = () => location.href === {} && document.readyState === 'complete' ? requestAnimationFrame(() => requestAnimationFrame(() => done(true))) : setTimeout(ready, 10); ready(); }})",
        json!(url.as_str())
    );
    chrome.evaluate(&tab, &wait)?;
    let boxes: Vec<Bounds> = serde_json::from_value(chrome.evaluate(
        &tab,
        r#"Array.from(document.querySelectorAll("[data-dui-node]"), element => {
        const {x,y,width,height} = element.getBoundingClientRect();
        return {id:element.getAttribute("data-dui-node"),x,y,width,height};
    })"#,
    )?)?;
    let mut bytes = serde_json::to_vec_pretty(&boxes)?;
    bytes.push(b'\n');
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(out, bytes)?;
    println!("{}", json!({"output":out,"count":boxes.len()}));
    Ok(ExitCode::SUCCESS)
}
pub(super) fn html(args: &[OsString]) -> Result<ExitCode> {
    let option = |key: &str| {
        args.windows(2)
            .find(|pair| pair[0] == key)
            .map(|pair| &pair[1])
    };
    let page = option("--html")
        .filter(|s| !s.is_empty())
        .ok_or("expected --html PAGE.html")?;
    let width = option("--width").map_or(Ok(390), |s| s.to_string_lossy().parse())?;
    let height = option("--height").map_or(Ok(844), |s| s.to_string_lossy().parse())?;
    let scheme = if option("--color-scheme").is_some_and(|s| s == "dark") {
        "dark"
    } else {
        "light"
    };
    let out = option("--out").map_or_else(|| PathBuf::from("web-bounds.json"), PathBuf::from);
    measure(
        Path::new(page),
        width,
        height,
        scheme,
        &std::path::absolute(out)?,
    )
}
