//! Opt-in comparison of `fixtures/document-structure` between the dui CLI and Chrome.
//!
//! Each page isolates one precondition of running a built document. dui maps and executes it, and
//! Chrome opens the same files from a local address. Three things are compared: the elements that
//! the parser built before any script, the document that each script found with its base address,
//! and the document after loading.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
#[path = "../showcase/chrome.rs"]
pub mod chrome;
#[path = "../capture-chrome-reference/server.rs"]
mod server;

use chrome::Page;
use dui_core::html_parser::{HtmlDocument, parse};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

const SIZES: [(u32, u32); 2] = [(390, 844), (1440, 920)];
const UNREADABLE: &str = "cannot parse HTML document completely";
/// Every page, with the reason of dui when it keeps the static preview.
const PAGES: [(&str, Option<&str>); 9] = [
    ("charset-first", None),
    ("tags-left-out", None),
    ("repeated-tags", None),
    ("base-first", None),
    ("base-after-script", None),
    ("script-order", None),
    ("head-only", None),
    ("cut-short", Some(UNREADABLE)),
    ("repeated-src", Some(UNREADABLE)),
];

/// Pages whose document after loading is known to differ from Chrome, with the issue. An entry
/// goes when the difference is gone.
const KNOWN: [(&str, &str); 2] = [
    (
        "base-after-script",
        "https://github.com/de-novo/dui/issues/2812",
    ),
    ("head-only", "https://github.com/de-novo/dui/issues/2812"),
];

/// The elements below `node` with their attributes, as `outline` of the pages writes them.
const OUTLINE: &str = r#"(() => {
  const outline = (node) => {
    const facts = node.getAttributeNames().map((name) => `${name}=${node.getAttribute(name)}`);
    const inside = [...node.children].map(outline);
    return [node.localName, ...facts, ...(inside.length ? [`(${inside.join(", ")})`] : [])].join(" ");
  };
  return outline(document.documentElement);
})()"#;

fn outline(document: &HtmlDocument, index: usize) -> Option<String> {
    let node = &document.nodes[index];
    let mut words = vec![node.tag()?.to_owned()];
    words.extend(node.attrs().iter().map(|one| {
        let value = one.value.as_deref().unwrap_or_default();
        format!("{}={value}", one.qualified_name())
    }));
    let children = node.children.iter();
    let inside: Vec<_> = children
        .filter_map(|child| outline(document, *child))
        .collect();
    if !inside.is_empty() {
        words.push(format!("({})", inside.join(", ")));
    }
    Some(words.join(" "))
}

/// Runs the CLI over `site` with its own home and answers what it printed.
fn dui(home: &Path, words: &[&str]) -> Result<Value> {
    let program = env::var_os("DUI_BIN").map_or_else(|| "target/debug/dui".into(), PathBuf::from);
    let done = Command::new(program)
        .env("HOME", home)
        .arg("--offline")
        .args(words)
        .output()?;
    serde_json::from_slice(&done.stdout)
        .map_err(|_| String::from_utf8_lossy(&done.stderr).into_owned().into())
}

/// The execution of one page: its document after loading, or why it stays static.
fn execute(
    home: &Path,
    model: &str,
    site: &str,
    page: &str,
    (width, height): (u32, u32),
) -> Result<std::result::Result<String, String>> {
    let report = home.join("report.json");
    let out = home.join("out.json");
    let answer = dui(
        home,
        &[
            "expand",
            model,
            "--component",
            &format!("{page}.html#document"),
            "--execute",
            "--execute-root",
            site,
            "--width",
            &width.to_string(),
            "--height",
            &height.to_string(),
            "--out",
            out.to_str().ok_or("path")?,
            "--execution-report",
            report.to_str().ok_or("path")?,
        ],
    )?;
    let execution = &answer["execution"];
    if execution["status"] != "executed" {
        let reason = execution["reason"].as_str().unwrap_or("no reason");
        return Ok(Err(reason.to_owned()));
    }
    let report: Value = serde_json::from_slice(&fs::read(report)?)?;
    let html = report["html"].as_str().ok_or("no document in the report")?;
    Ok(Ok(html.to_owned()))
}

/// What Chrome builds without scripts, and its document after loading with them.
fn browse(url: &str, (width, height): (u32, u32)) -> Result<(String, String)> {
    let mut chrome = Page::open(&[], Box::new(|_| Ok(None)))?;
    chrome.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":width,"height":height,"mobile":false,"deviceScaleFactor":1}),
    )?;
    let mut read = |disabled: bool, expression: &str| -> Result<String> {
        chrome.call(
            "Emulation.setScriptExecutionDisabled",
            json!({"value":disabled}),
        )?;
        let opened = chrome.call("Page.navigate", json!({"url":url}))?;
        if let Some(error) = opened["errorText"].as_str().filter(|text| !text.is_empty()) {
            return Err(format!("{url}: {error}").into());
        }
        for _ in 0..100 {
            chrome.wait(Duration::from_millis(50))?;
            let ready = chrome.evaluate("document.readyState + ' ' + location.href")?;
            if ready == format!("complete {url}") {
                let text = chrome.evaluate(expression)?;
                return Ok(text.as_str().ok_or("no text")?.to_owned());
            }
        }
        Err(format!("{url} did not finish loading").into())
    };
    let shipped = read(true, OUTLINE)?;
    let loaded = read(false, "document.documentElement.outerHTML")?;
    Ok((shipped, loaded))
}

fn main() -> Result {
    let with_chrome = env::args().skip(1).any(|word| word == "--chrome");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/document-structure");
    let root = root.canonicalize()?;
    let site = root.to_str().ok_or("path")?;
    let home = tempfile::tempdir()?;
    let map = dui(home.path(), &["map", site])?;
    let output = map["output"].as_str().ok_or("no map")?;
    let model = Path::new(output).join("source-model.json");
    let model = model.to_str().ok_or("path")?;
    let mut faults = 0;
    let mut check = |right: bool, what: &str, detail: &dyn Fn() -> String| {
        println!("{} {what}", if right { "ok  " } else { "DIFF" });
        if !right {
            println!("{}", detail());
            faults += 1;
        }
    };
    for (page, reason) in PAGES {
        let file = root.join(format!("{page}.html"));
        let document = parse(&fs::read_to_string(&file)?);
        let html = document.nodes[0].children.iter();
        let shipped = html.filter_map(|child| outline(&document, *child)).next();
        for size in SIZES {
            let name = format!("{page} {}x{}", size.0, size.1);
            let run = execute(home.path(), model, site, page, size)?;
            let expected = match (&run, reason) {
                (Ok(_), None) => true,
                (Err(said), Some(reason)) => said.contains(reason),
                (Ok(_), Some(_)) | (Err(_), None) => false,
            };
            check(expected, &format!("{name}: runs or says why not"), &|| {
                format!("  expected {reason:?}\n  dui {run:?}")
            });
            if !with_chrome {
                continue;
            }
            let (built, loaded) = server::with_html(&file, None, |url| browse(url, size))?;
            // A document that dui cannot read completely proves no structure.
            if reason != Some(UNREADABLE) {
                let same = shipped.as_deref() == Some(&built);
                check(
                    same,
                    &format!("{name}: elements before the scripts"),
                    &|| format!("  dui    {shipped:?}\n  Chrome {built:?}"),
                );
            }
            match &run {
                Ok(html) => {
                    let known = KNOWN.iter().find(|(known, _)| *known == page);
                    let what = known.map_or_else(
                        || format!("{name}: document after loading"),
                        |(_, issue)| {
                            format!("{name}: document after loading still differs ({issue})")
                        },
                    );
                    check((*html == loaded) == known.is_none(), &what, &|| {
                        format!("--- dui\n{html}\n--- Chrome\n{loaded}\n---")
                    });
                }
                Err(said) => println!("gap  {name}: static in dui ({said}). Chrome:\n{loaded}"),
            }
        }
    }
    if faults > 0 {
        return Err(format!("{faults} differences").into());
    }
    Ok(())
}
