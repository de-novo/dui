//! Explicit list-marker reference regeneration. No browser on the product path.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
#[path = "../../../../adapters/render-gpui/tools/real-apps/src/chrome.rs"]
pub mod chrome;
mod geometry;

use chrome::Chrome;
use geometry::rounded;
use serde_json::{Value, json};
use std::{collections::BTreeSet, env, error::Error, fs, path::Path, process::Command};
type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

fn number(v: &Value) -> Result<f64> {
    v.as_f64()
        .ok_or_else(|| format!("missing measurement: {v}").into())
}

fn fonts(cases: &[Value]) -> Result<(BTreeSet<u64>, Vec<&str>)> {
    let mut sizes = BTreeSet::new();
    let mut texts = Vec::new();
    for case in cases {
        for key in ["itemFontSize", "markerFontSize"] {
            sizes.insert(
                case[key]
                    .as_u64()
                    .ok_or("expected integer fixture font size")?,
            );
        }
        for key in ["itemText", "counterText"] {
            if let Some(text) = case[key].as_str().filter(|s| !s.is_empty())
                && !texts.contains(&text)
            {
                texts.push(text);
            }
        }
    }
    Ok((sizes, texts))
}

fn measure(
    chrome: &mut Chrome,
    tab: &str,
    input: &Value,
    html: &str,
    browser: Value,
) -> Result<Value> {
    let cases = input["cases"].as_array().ok_or("expected cases array")?;
    let (sizes, texts) = fonts(cases)?;
    let family = input["fontFamily"].as_str().ok_or("missing font family")?;
    let viewport = &input["viewport"];
    chrome.call(Some(tab),"Emulation.setDeviceMetricsOverride",json!({
        "width":viewport["width"],"height":viewport["height"],"deviceScaleFactor":1,"mobile":false
    }))?;
    let tree = chrome.call(Some(tab), "Page.getFrameTree", json!({}))?;
    chrome.call(
        Some(tab),
        "Page.setDocumentContent",
        json!({"frameId":tree["frameTree"]["frame"]["id"],"html":html}),
    )?;
    chrome.evaluate(tab, "document.fonts.ready.then(()=>undefined)")?;
    chrome.evaluate(
        tab,
        r#"
        globalThis.canvas=document.createElement('canvas').getContext('2d');
        globalThis.lineBox=document.createElement('div');
        lineBox.textContent='alpha';
        globalThis.probeRange=document.createRange();void 0"#,
    )?;
    let mut metrics = Vec::new();
    let mut widths = Vec::new();
    for size in sizes {
        let style = format!(
            "position:absolute;visibility:hidden;margin:0;padding:0;border:0;font-family:{family};font-size:{size}px;line-height:normal"
        );
        let font = json!(format!("{size}px {family}"));
        let measured=chrome.evaluate(tab,&format!(r#"
            canvas.font={font};
            globalThis.metrics=canvas.measureText('alpha');
            lineBox.style.cssText={};
            document.body.appendChild(lineBox);
            [metrics.fontBoundingBoxAscent,metrics.fontBoundingBoxDescent,lineBox.getBoundingClientRect().height]"#,json!(style)))?;
        chrome.evaluate(tab, "lineBox.remove()")?;
        metrics.push(json!({"size":size,"ascent":rounded(number(&measured[0])?),
            "descent":rounded(number(&measured[1])?),"normalLineHeight":rounded(number(&measured[2])?)}));
        for text in &texts {
            let width =
                chrome.evaluate(tab, &format!("canvas.measureText({}).width", json!(text)))?;
            widths.push(json!({"text":text,"size":size,"width":rounded(number(&width)?)}));
        }
    }
    let mut readings = Vec::new();
    for case in cases {
        let id = case["id"].as_str().ok_or("missing case id")?;
        let dom=chrome.evaluate(tab,&format!(r#"
            globalThis.item=document.getElementById({});
            probeRange.selectNodeContents([...item.childNodes].find(n=>n.nodeType===Node.TEXT_NODE && n.textContent.trim()));
            [item.getBoundingClientRect().toJSON(),probeRange.getBoundingClientRect().toJSON(),
             item.querySelector('.probe').getBoundingClientRect().bottom]"#,json!(id)))?;
        readings.push((id, dom));
    }
    let snapshot = chrome.call(
        Some(tab),
        "DOMSnapshot.captureSnapshot",
        json!({"computedStyles":["font-size"],"includeDOMRects":true}),
    )?;
    let rows = geometry::markers(&snapshot)?;
    let results = readings
        .iter()
        .map(|(id, dom)| geometry::case(id, dom, rows.get(*id)))
        .collect::<Result<Vec<_>>>()?;
    Ok(
        json!({"schemaVersion":1,"generatedBy":"cargo run --locked -p dui-check --example marker-oracle",
        "browser":browser,"viewport":viewport,"fontFamily":family,"fontMetrics":metrics,"textWidths":widths,"cases":results}),
    )
}

fn main() -> Result {
    let dir = env::current_dir()?.join("crates/dui-layout/tests/fixtures/list-markers");
    let input: Value = serde_json::from_slice(&fs::read(dir.join("cases.json"))?)?;
    let html = fs::read_to_string(dir.join("list-markers.html"))?;
    let out = dir.join("chrome-reference.json");
    let binary = env::var("DUI_CHROMIUM")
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
        .ok_or("Chrome/Chromium binary not found; set DUI_CHROMIUM")?;
    let version = Command::new(&binary).arg("--version").output()?;
    if !version.status.success() {
        return Err("could not read Chrome version".into());
    }
    let version = String::from_utf8(version.stdout)?;
    let os = match env::consts::OS {
        "macos" => "darwin",
        v => v,
    };
    let arch = match env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "x86" => "ia32",
        v => v,
    };
    let browser = json!({"executableVersion":version.trim(),"platform":format!("{os} {arch}"),"deviceScaleFactor":1});
    let mut chrome = Chrome::start(
        &binary,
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
        .ok_or("missing tab session")?;
    let reference = measure(&mut chrome, tab, &input, &html, browser)?;
    fs::write(
        &out,
        format!("{}\n", serde_json::to_string_pretty(&reference)?),
    )?;
    println!(
        "{}",
        json!({"reference":out,"cases":input["cases"].as_array().ok_or("missing cases")?.len(),"browser":version.trim()})
    );
    Ok(())
}

#[test]
fn numeric_sizes_and_first_occurrence_text_order() -> Result {
    let cases = json!([{"itemFontSize":32,"markerFontSize":16,"itemText":"z","counterText":"a"},
        {"itemFontSize":16,"markerFontSize":16,"itemText":"z","counterText":""}]);
    let (sizes, texts) = fonts(cases.as_array().ok_or("missing cases")?)?;
    assert_eq!(sizes.into_iter().collect::<Vec<_>>(), [16, 32]);
    assert_eq!(texts, ["z", "a"]);
    Ok(())
}
