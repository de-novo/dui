//! Opt-in HTML snapshot checks through the real capture CLI.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const LIMIT: f64 = 0.005;

fn capture(root: &Path, home: &str, extra: Value) -> Result<Value> {
    let site = root.join("site");
    let file = site.join("dui.json");
    let mut settings = json!({"host":"static","path":"/","widths":[800],"readySelector":"h1"});
    settings
        .as_object_mut()
        .ok_or("expected manifest")?
        .extend(extra.as_object().ok_or("expected options")?.clone());
    fs::write(&file, serde_json::to_vec(&settings)?)?;
    let bin = env::var_os("DUI_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target/debug/dui"));
    let out = Command::new(bin)
        .arg("run")
        .arg(site)
        .arg(file)
        .env("HOME", root.join(home))
        .output()?;
    if !out.status.success() {
        return Err(format!(
            "capture {home} failed: {} {}",
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        )
        .into());
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

fn check_markup(html: &str) -> Result {
    for (pattern, expected) in [
        (r"(?i)<script|onclick=", false),
        (r"(?i)<link[^>]+stylesheet", false),
        (r#"value="Ada""#, true),
        (r#"href="/orders\.html\?tab=open#top""#, true),
        (r#"href="https://example\.com/help""#, true),
        (r#"id="agree" checked"#, true),
        (r#"<template shadowrootmode="open"><style>span\{"#, true),
        (r"\.hero \{ background: rgb\(34, 68, 102\)", true),
        (
            r#"alt="logo"[^>]*>|src="data:image/png;base64,[^"]+" alt="logo""#,
            true,
        ),
        (r#"<img src="data:image/png;base64,[^"]+"[^>]*id="c""#, true),
        (r"<dialog[^>]*open", true),
        (
            r#"src: url\("data:[^"]*base64,[^"]+"\) format\("woff2"\)"#,
            true,
        ),
    ] {
        if Regex::new(pattern)?.is_match(html) != expected {
            return Err(format!("expected {expected} for snapshot pattern {pattern}").into());
        }
    }
    Ok(())
}

fn cells(report: &Value) -> Result<&Vec<Value>> {
    report["cells"]
        .as_array()
        .ok_or_else(|| "missing cells".into())
}
fn snapshot(report: &Value) -> Result<&Value> {
    let cell = cells(report)?
        .iter()
        .find(|c| c["width"] == 800)
        .ok_or("missing 800px cell")?;
    cell.pointer("/observation/htmlSnapshot")
        .ok_or_else(|| "missing HTML snapshot".into())
}
fn output(report: &Value) -> Result<&Path> {
    Ok(Path::new(
        report["output"].as_str().ok_or("missing output")?,
    ))
}
fn reflow(report: &Value) -> Result<Vec<f64>> {
    let pairs = report["htmlReflow"]["pairs"]
        .as_array()
        .ok_or("missing pairs")?;
    assert_eq!(pairs.len(), 2);
    pairs
        .iter()
        .map(|p| {
            p["mismatch"]
                .as_f64()
                .ok_or_else(|| "missing mismatch".into())
        })
        .collect()
}

fn main() -> Result {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let site = root.join("site");
    fs::create_dir_all(site.join("fonts"))?;
    // Keep the original 40x40 RGB fixture byte-for-byte. Re-encoding
    // changes the embedded data URL and the reported snapshot length.
    fs::write(site.join("logo.png"), include_bytes!("logo.png"))?;
    fs::write(
        site.join("fonts/brand.woff2"),
        "not a real font, only inlined",
    )?;
    let large: Vec<u8> = (0..24 * 1024).map(|i| ((i * 7919) % 251) as u8).collect();
    fs::write(site.join("fonts/large.woff2"), &large)?;
    let asset = format!("asset-{:x}.woff2", Sha256::digest(&large));
    fs::write(site.join("site.css"), include_str!("site.css").trim_end())?;
    fs::write(
        site.join("index.html"),
        include_str!("index.html").trim_end(),
    )?;
    let options = json!({"widths":[800,600],"htmlReflow":true});
    let first = capture(root, "home", options.clone())?;
    let snap = snapshot(&first)?;
    let name = snap["file"].as_str().ok_or("missing snapshot filename")?;
    assert!(name.ends_with("-800.html"));
    let html = fs::read_to_string(output(&first)?.join(name))?;
    check_markup(&html)?;
    assert!(html.contains(&format!("url(\"{asset}\")")));
    for cell in cells(&first)? {
        assert_eq!(
            cell["observation"]["htmlSnapshot"]["assets"],
            json!([asset])
        );
    }
    assert_eq!(fs::read(output(&first)?.join(&asset))?, large);
    assert!(snap["bytes"].as_u64().ok_or("missing size")? < large.len() as u64);
    let omitted = snap["omitted"].as_array().ok_or("missing omissions")?;
    assert_eq!(omitted.len(), 1);
    assert_eq!(omitted[0]["resource"], "http://cdn.example.com/x.png");
    assert_eq!(omitted[0]["reason"], "cross-origin");
    assert!(snap["fidelity"].as_f64().ok_or("missing fidelity")? <= LIMIT);
    let sections = (0..6)
        .map(|i| format!("<section><p>Section {i} with centered text.</p></section>"))
        .collect::<String>();
    fs::write(
        site.join("tall.html"),
        include_str!("tall.html")
            .trim_end()
            .replace("{sections}", &sections),
    )?;
    let tall = capture(root, "home-tall", json!({"path":"/tall.html"}))?;
    assert!(tall.get("htmlReflow").is_none());
    assert!(
        snapshot(&tall)?["fidelity"]
            .as_f64()
            .ok_or("missing tall fidelity")?
            <= LIMIT
    );
    let css = reflow(&first)?;
    for (pair, (from, to)) in first["htmlReflow"]["pairs"]
        .as_array()
        .ok_or("missing pairs")?
        .iter()
        .zip([(600, 800), (800, 600)])
    {
        assert_eq!(pair["from"], from);
        assert_eq!(pair["to"], to);
    }
    assert!(css.iter().all(|m| *m <= LIMIT), "{css:?}");
    fs::write(
        site.join("script.html"),
        include_str!("script.html").trim_end(),
    )?;
    let script = reflow(&capture(
        root,
        "home-script",
        json!({"path":"/script.html","widths":[800,600],"readySelector":"#rows div","htmlReflow":true}),
    )?)?;
    assert!(script.iter().all(|m| *m > LIMIT), "{script:?}");
    let warm = capture(root, "home", options)?;
    assert_eq!(snapshot(&warm)?["file"], name);
    for file in [name, &asset] {
        assert!(output(&warm)?.join(file).is_file(), "{file}");
    }
    assert_eq!(warm["htmlReflow"]["measured"], 0);
    assert_eq!(warm["htmlReflow"]["reused"], 2);
    assert_eq!(reflow(&warm)?, css);
    let off = capture(root, "home-off", json!({"htmlSnapshots":false}))?;
    assert!(
        cells(&off)?
            .first()
            .and_then(|c| c["observation"].as_object())
            .ok_or("missing observation")?
            .get("htmlSnapshot")
            .is_none()
    );
    println!(
        "{}",
        json!({"ok":true,"bytes":snap["bytes"],"assets":snap["assets"],"fidelity":snap["fidelity"],"omitted":omitted.len(),"reflow":css,"scriptReflow":script})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_active_content_and_external_styles() {
        for bad in ["<sCript>", "OnClick=", "<link rel=stylesheet>"] {
            let error = check_markup(bad).expect_err("unsafe snapshot").to_string();
            assert!(error.contains("expected false"), "{error}");
        }
    }
    #[test]
    fn missing_evidence_is_an_error() {
        assert!(snapshot(&json!({"cells":[{"width":600}]})).is_err());
        assert!(reflow(&json!({"htmlReflow":{"pairs":[{},{}]}})).is_err());
    }
}
