//! Throwaway trial for #2903: dui's picture directly against the reference HTML in Chrome.
//! `trial-b CELLS.json DRAW_MODELS CHROME OUT`
#![allow(dead_code)]
#[path = "../../../../adapters/render-gpui/tools/real-apps/src/chrome.rs"]
mod chrome;
mod image;
mod models;

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{collections::BTreeMap, error::Error, fs, path::Path, process::Command, time::Instant};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
const NEUTRAL: &str = ":where(ul, ol, menu, dl, dd, p, h1, h2, h3, h4, h5, h6, pre, blockquote, figure, hr, fieldset),
:where(button, input, textarea, select, legend) { margin: 0; padding: 0 }
:where(button, select, input) { box-sizing: content-box; text-align: inherit }
:where(table) { border-spacing: 0 }
:where(td, th) { padding: 0 }
:where(thead, tbody, tfoot, tr, td, th) { vertical-align: baseline }
:where(th) { font-weight: inherit; text-align: inherit }
:where(:root) { caret-animation: manual }";
const PAGE: &str = "html{font-family:Liberation Sans;line-height:24px}html,body{margin:0;padding:0;background:#fff;width:100%;height:100%}.dui-overlay>*{grid-area:1/1}";

/// `sp` is a font length times the reader's font scale.
fn scale_fonts(value: &mut Value, scale: f64) {
    if value["unit"] == "sp"
        && let Some(size) = value["value"].as_f64()
    {
        value["value"] = json!(size * scale);
        value["unit"] = json!("px");
    }
    match value {
        Value::Array(list) => list.iter_mut().for_each(|v| scale_fonts(v, scale)),
        Value::Object(map) => map.values_mut().for_each(|v| scale_fonts(v, scale)),
        _ => {}
    }
}

/// Puts the model's root in the same stage as the reference.
fn stage(mut model: Value, view: &Value) -> Value {
    scale_fonts(
        &mut model,
        view["input"]["fontScale"].as_f64().unwrap_or(1.0),
    );
    let root = model["components"][0]["root"].take();
    let at = root["location"].clone();
    let px = |n: f64| json!({"kind":"length","value":n,"unit":"px"});
    let word = |w: &str| json!({"kind":"keyword","value":w});
    let style: Vec<Value> = [
        ("position", word("absolute")), ("top", px(0.)), ("left", px(0.)),
        ("width", px(180.)), ("height", px(120.)),
        ("overflowX", word("hidden")), ("overflowY", word("hidden")),
        ("fontFamily", word("Liberation Sans")), ("fontSize", px(16.)), ("lineHeight", px(24.)),
        ("color", json!({"kind":"color","value":"#000000"})),
    ].into_iter().map(|(p, v)| json!({"property":p,"value":v,"from":{"syntax":"inline","text":"stage","location":at}})).collect();
    model["components"][0]["root"] = json!({"kind":"element","id":"trial-stage","tag":"div","location":at,"style":style,"children":[root]});
    if model["documentStyle"].is_null() {
        model["documentStyle"] = json!({});
    }
    if model["documentStyle"]["rootFontSize"].is_null() {
        model["documentStyle"]["rootFontSize"] = json!({"value":16,"unit":"px"});
    }
    if let Some(scheme) = view["input"]["colorScheme"].as_str() {
        model["documentStyle"]["colorScheme"] = json!(scheme);
    }
    model
}

fn page(html: &str) -> String {
    format!(
        "<!doctype html><html><head><meta charset=utf-8><style>{NEUTRAL}</style><style>{PAGE}</style></head><body><div style=\"position:absolute;left:0;top:0;width:180px;height:120px;overflow:hidden;margin:0;padding:0;border:0;font-family:Liberation Sans;font-size:16px;line-height:24px;color:#000\">{html}</div></body></html>"
    )
}

fn shoot(
    chrome: &mut chrome::Chrome,
    tab: &str,
    frame: &str,
    html: &str,
    out: &Path,
) -> Result<()> {
    chrome.call(
        Some(tab),
        "Page.setDocumentContent",
        json!({"frameId":frame,"html":html}),
    )?;
    chrome.evaluate(tab, "(async()=>{await document.fonts.ready;for(const i of document.images)await i.decode().catch(()=>0);for(const a of document.getAnimations()){if(a instanceof CSSTransition||a instanceof CSSAnimation)continue;a.pause();a.currentTime=0}await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));return true})()")?;
    let shot = chrome.call(
        Some(tab),
        "Page.captureScreenshot",
        json!({"format":"png","clip":{"x":0,"y":0,"width":180,"height":120,"scale":1}}),
    )?;
    fs::write(
        out,
        STANDARD.decode(shot["data"].as_str().ok_or("no picture")?)?,
    )?;
    Ok(())
}

fn crop(full: &image::Image) -> Result<image::Image> {
    let mut pixels = Vec::new();
    for y in 0..120 {
        let at = y * full.width * full.channels;
        pixels.extend_from_slice(&full.pixels[at..at + 180 * full.channels]);
    }
    Ok(image::Image {
        width: 180,
        height: 120,
        channels: full.channels,
        pixels,
    })
}

fn open_tab(browser: &str) -> Result<(chrome::Chrome, Value, String, String)> {
    let mut options: Vec<String> = [
        "--no-sandbox",
        "--disable-dev-shm-usage",
        "--allow-file-access-from-files",
        "--mute-audio",
    ]
    .map(String::from)
    .to_vec();
    options.extend(
        std::env::var("TRIAL_CHROME")
            .unwrap_or_default()
            .split_whitespace()
            .map(String::from),
    );
    let mut chrome = chrome::Chrome::start(
        browser,
        &options.iter().map(String::as_str).collect::<Vec<_>>(),
    )?;
    let version = chrome.call(None, "Browser.getVersion", json!({}))?;
    let target = chrome.call(None, "Target.createTarget", json!({"url":"about:blank"}))?;
    let session = chrome.call(
        None,
        "Target.attachToTarget",
        json!({"targetId":target["targetId"],"flatten":true}),
    )?;
    let tab = session["sessionId"].as_str().ok_or("session")?.to_owned();
    chrome.call(Some(&tab), "Page.enable", json!({}))?;
    let tree = chrome.call(Some(&tab), "Page.getFrameTree", json!({}))?;
    let frame = tree["frameTree"]["frame"]["id"]
        .as_str()
        .ok_or("frame")?
        .to_owned();
    Ok((chrome, version, tab, frame))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [cells, tool, browser, out] = &args[..] else {
        return Err("CELLS DRAW CHROME OUT".into());
    };
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let out = std::path::absolute(out)?;
    let raw = out.join("cells");
    fs::create_dir_all(&raw)?;
    for dir in ["dui", "reference", "again", "baseline"] {
        fs::create_dir_all(out.join(dir))?;
    }
    // Each entry: name, model, view, referenceHtml, baselineHtml.
    let cells: Vec<Value> = serde_json::from_slice(&fs::read(cells)?)?;
    if std::env::var_os("TRIAL_KEEP").is_none() {
        for cell in &cells {
            fs::write(
                raw.join(format!("{}.json", cell["name"].as_str().ok_or("name")?)),
                stage(cell["model"].clone(), &cell["view"]).to_string(),
            )?;
        }
        models::prepare(&repo, &out, Some(&[raw]), None, None)?;
        let mut list = String::new();
        for cell in &cells {
            let name = cell["name"].as_str().ok_or("name")?;
            list += &format!(
                "{}\t{}\t{}\t{}\n",
                out.join(format!("models/{name}.json")).display(),
                out.join(format!("dui/{name}.png")).display(),
                cell["view"]["width"],
                cell["view"]["height"]
            );
        }
        fs::write(out.join("list.tsv"), list)?;
        let start = Instant::now();
        let drawn = Command::new(tool).arg(out.join("list.tsv")).status()?;
        eprintln!("dui: {drawn} in {:.1} s", start.elapsed().as_secs_f64());
    }
    let start = Instant::now();
    let (mut chrome, version, mut tab, mut frame) = open_tab(browser)?;
    let mut trouble = BTreeMap::new();
    for cell in &cells {
        let name = cell["name"].as_str().ok_or("name")?;
        let view = &cell["view"];
        if chrome.call(None, "Browser.getVersion", json!({})).is_err() {
            eprintln!("Chrome was gone before {name}");
            (chrome, _, tab, frame) = open_tab(browser)?;
        }
        chrome.call(Some(&tab), "Emulation.setDeviceMetricsOverride", json!({"width":view["width"],"height":view["height"],"deviceScaleFactor":1,"mobile":false}))?;
        let scheme = view["input"]["colorScheme"].as_str().unwrap_or("light");
        chrome.call(
            Some(&tab),
            "Emulation.setEmulatedMedia",
            json!({"features":[{"name":"prefers-color-scheme","value":scheme}]}),
        )?;
        let reference = page(cell["view"]["referenceHtml"].as_str().unwrap_or(""));
        let baseline = page(cell["view"]["baselineHtml"].as_str().unwrap_or(""));
        for (dir, html) in [
            ("reference", &reference),
            ("again", &reference),
            ("baseline", &baseline),
        ] {
            if let Err(error) = shoot(
                &mut chrome,
                &tab,
                &frame,
                html,
                &out.join(format!("{dir}/{name}.png")),
            ) {
                trouble.insert(name.to_owned(), error.to_string());
            }
        }
    }
    eprintln!(
        "Chrome: {} in {:.1} s",
        version["product"],
        start.elapsed().as_secs_f64()
    );

    let mut rows = Vec::new();
    for cell in &cells {
        let name = cell["name"].as_str().ok_or("name")?;
        let open = |dir: &str| image::read(&out.join(format!("{dir}/{name}.png")));
        let report: Value = fs::read(out.join(format!("dui/{name}.png.json")))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null);
        let compare = || -> Result<Value> {
            let (ours, theirs) = (crop(&open("dui")?)?, open("reference")?);
            let (pixels, place) = image::difference(&ours, &theirs, 24)?;
            Ok(json!({"pixels":pixels,"place":place,
                "again":image::difference(&open("again")?, &theirs, 24)?.0,
                "shown":image::exact_marks(&theirs, &open("baseline")?, 2)?.iter().map(|&m| usize::from(m)).sum::<usize>(),
                "toBaseline":image::difference(&ours, &open("baseline")?, 24)?.0,
                "exact":image::exact_marks(&ours, &theirs, 24)?.iter().map(|&m| usize::from(m)).sum::<usize>()}))
        };
        let mut row = compare().unwrap_or_else(|error| json!({"error":error.to_string()}));
        row["name"] = json!(name);
        row["pass"] = json!(row["pixels"].as_u64().is_some_and(|n| n <= 8));
        row["duiError"] = report["error"].clone();
        row["unrenderable"] = report["unrenderable"].clone();
        row["chromeError"] = json!(trouble.get(name));
        rows.push(row);
    }
    fs::write(out.join("rows.json"), serde_json::to_vec_pretty(&rows)?)?;
    println!(
        "{} pictures, {} pass",
        rows.len(),
        rows.iter().filter(|r| r["pass"] == true).count()
    );
    Ok(())
}
