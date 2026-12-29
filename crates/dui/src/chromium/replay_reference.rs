//! Explicit native input comparison. The CLI's replay commands never open
//! this browser. The reference drives the compiled client using actual device
//! events and reads the app's own output, independently of the replay worker.
use super::{Browser, Result, executable};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

struct Reference<'a> {
    browser: &'a mut Browser,
    session: String,
}

impl<'a> Reference<'a> {
    fn attach(browser: &'a mut Browser, width: u32, height: u32) -> Result<Self> {
        let target = browser.call(None, "Target.createTarget", json!({"url":"about:blank"}))?;
        let attached = browser.call(
            None,
            "Target.attachToTarget",
            json!({"targetId":target["targetId"],"flatten":true}),
        )?;
        let session = attached["sessionId"]
            .as_str()
            .ok_or("missing capture session")?
            .to_owned();
        let mut page = Self { browser, session };
        page.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width":width,"height":height,"deviceScaleFactor":1,"mobile":false}),
        )?;
        Ok(page)
    }

    fn open(browser: &'a mut Browser, client: &Client, width: u32, height: u32) -> Result<Self> {
        let mut page = Self::attach(browser, width, height)?;
        let tree = page.call("Page.getFrameTree", json!({}))?;
        page.call(
            "Page.setDocumentContent",
            json!({"frameId":tree["frameTree"]["frame"]["id"],"html":client.html}),
        )?;
        let expression = format!(
            "import('data:text/javascript;base64,{}').then(()=>true)",
            STANDARD.encode(client.script.as_bytes())
        );
        let loaded = page.browser.evaluate_async(&page.session, &expression)?;
        if loaded != true {
            return Err("native client did not mount".into());
        }
        Ok(page)
    }

    fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.browser.call(Some(&self.session), method, params)
    }

    fn node(&mut self, selector: &str) -> Result<u64> {
        let doc = self.call("DOM.getDocument", json!({"depth":0}))?;
        let result = self.call(
            "DOM.querySelector",
            json!({"nodeId":doc["root"]["nodeId"],"selector":selector}),
        )?;
        result["nodeId"]
            .as_u64()
            .filter(|&id| id != 0)
            .ok_or_else(|| format!("missing {selector}").into())
    }

    fn click(&mut self, selector: &str, modifiers: u32) -> Result<()> {
        let node = self.node(selector)?;
        self.call("DOM.scrollIntoViewIfNeeded", json!({"nodeId":node}))?;
        let bounds = self.call("DOM.getBoxModel", json!({"nodeId":node}))?;
        let rect = &bounds["model"]["content"];
        let point = |i: usize| rect[i].as_f64().ok_or("missing control geometry");
        let x = (point(0)? + point(4)?) * 0.5;
        let y = (point(1)? + point(5)?) * 0.5;
        self.press(x, y, modifiers)
    }
    fn press(&mut self, x: f64, y: f64, modifiers: u32) -> Result<()> {
        for event in ["mousePressed", "mouseReleased"] {
            self.call("Input.dispatchMouseEvent",json!({"type":event,"button":"left","clickCount":1,"modifiers":modifiers,"x":x,"y":y}))?;
        }
        Ok(())
    }

    fn text(&mut self, id: &str) -> Result<Value> {
        self.browser.evaluate(
            &self.session,
            &format!("document.getElementById({}).textContent", json!(id)),
        )
    }
}

struct Client {
    html: String,
    script: String,
}

fn client(name: &str) -> Result<Client> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let build = tempfile::tempdir()?;
    let status = Command::new("node")
        .arg(repo.join("node_modules/typescript/bin/tsc"))
        .args([
            "--ignoreConfig",
            "--target",
            "es2022",
            "--module",
            "esnext",
            "--skipLibCheck",
            "--outDir",
        ])
        .arg(build.path())
        .arg(repo.join(format!("fixtures/state-replay/{name}.ts")))
        .status()?;
    if !status.success() {
        return Err("could not build reference client".into());
    }
    let fixture = repo.join("fixtures/state-replay");
    let mut sheet = format!("{name}.built.css");
    if !fixture.join(&sheet).is_file() {
        sheet = "catalog.built.css".to_owned();
    }
    let css = fs::read_to_string(fixture.join(&sheet))?;
    let source = fs::read_to_string(fixture.join(format!("{name}.html")))?;
    let link = [">", " />"]
        .map(|end| format!(r#"<link rel="stylesheet" href="./{sheet}"{end}"#))
        .into_iter()
        .find(|candidate| source.contains(candidate))
        .ok_or("missing compiled stylesheet in reference")?;
    let html = source
        .replace(&link, &format!("<style>{css}</style>"))
        .replace(
            &format!(r#"<script type="module" src="./{name}.js"></script>"#),
            "",
        );
    let script = fs::read_to_string(build.path().join(format!("{name}.js")))?;
    Ok(Client { html, script })
}

#[test]
#[ignore = "requires explicit Chromium verification of native input"]
fn native_choices() -> Result<()> {
    let client = client("choices")?;
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/state-replay/choices-expected.json"
    ))?;
    let profile = tempfile::tempdir()?;
    let mut browser = Browser::local(&executable(), profile.path(), 0)?;
    eprintln!("Chromium reference {}", browser.version()?["product"]);
    for (width, height) in [(390, 844), (1440, 920)] {
        let mut page = Reference::open(&mut browser, &client, width, height)?;
        for selector in ["#accept", "#express", "#express"] {
            page.click(selector, 0)?;
        }
        let id = page.node("#plan")?;
        page.call("DOM.focus", json!({"nodeId":id}))?;
        // End revisits Plus because the following group and option are disabled.
        for (key, code) in [("ArrowDown", 40), ("End", 35)] {
            for event in ["rawKeyDown", "keyUp"] {
                page.call(
                    "Input.dispatchKeyEvent",
                    json!({"type":event,"key":key,"code":key,"windowsVirtualKeyCode":code}),
                )?;
            }
        }
        // Control-click adds and removes separate options in the Linux listbox.
        page.click("#green", 2)?;
        page.click("#red", 2)?;
        page.click("#apply", 0)?;
        let actual = json!({"text":page.text("result")?,"events":page.text("events")?});
        eprintln!("{width}x{height} {actual}");
        assert_eq!(actual, expected);
    }
    Ok(())
}

impl Reference<'_> {
    fn key(
        &mut self,
        key: &str,
        code: &str,
        virtual_key: u32,
        text: &str,
        modifiers: u32,
    ) -> Result<()> {
        let phase = if text.is_empty() {
            "rawKeyDown"
        } else {
            "keyDown"
        };
        self.call("Input.dispatchKeyEvent",json!({"type":phase,"key":key,"code":code,"windowsVirtualKeyCode":virtual_key,"text":text,"modifiers":modifiers}))?;
        self.call("Input.dispatchKeyEvent",json!({"type":"keyUp","key":key,"code":code,"windowsVirtualKeyCode":virtual_key,"modifiers":modifiers}))?;
        Ok(())
    }
}

#[test]
#[ignore = "requires explicit Chromium verification of keyboard defaults"]
fn native_keyboard() -> Result<()> {
    let client = client("keyboard")?;
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/state-replay/keyboard-expected.json"
    ))?;
    let profile = tempfile::tempdir()?;
    let mut browser = Browser::local(&executable(), profile.path(), 0)?;
    eprintln!("Chromium reference {}", browser.version()?["product"]);
    let mut samples = Vec::new();
    for (width, height) in [(390, 844), (1440, 920)] {
        let mut page = Reference::open(&mut browser, &client, width, height)?;
        let mut focus = Vec::new();
        let mut record = |page: &mut Reference<'_>| -> Result<()> {
            focus.push(
                page.browser
                    .evaluate(&page.session, "document.activeElement?.id")?,
            );
            Ok(())
        };
        let name = page.node("#name")?;
        page.call("DOM.focus", json!({"nodeId":name}))?;
        record(&mut page)?;
        page.key("Enter", "Enter", 13, "\r", 0)?;
        record(&mut page)?;
        page.key("k", "KeyK", 75, "", 2)?;
        record(&mut page)?;
        page.call("Input.insertText", json!({"text":"A"}))?;
        record(&mut page)?;
        page.key("Tab", "Tab", 9, "", 0)?;
        record(&mut page)?;
        page.key("Tab", "Tab", 9, "", 8)?;
        record(&mut page)?;
        page.key("Enter", "Enter", 13, "\r", 0)?;
        record(&mut page)?;
        page.key("Tab", "Tab", 9, "", 0)?;
        record(&mut page)?;
        page.key("Tab", "Tab", 9, "", 0)?;
        record(&mut page)?;
        page.key(" ", "Space", 32, " ", 0)?;
        record(&mut page)?;
        page.key("Tab", "Tab", 9, "", 0)?;
        record(&mut page)?;
        page.key(" ", "Space", 32, " ", 0)?;
        record(&mut page)?;
        let enabled = page.browser.evaluate(
            &page.session,
            "Array.from(document.querySelectorAll('button:enabled,input:enabled'), e => e.id)",
        )?;
        let actual = json!({"focus":focus,"enabled":enabled,"text":page.text("result")?,"events":page.text("events")?});
        eprintln!("{width}x{height} {actual}");
        samples.push(actual);
    }
    assert_eq!(samples[0], samples[1]);
    assert_eq!(samples[0], expected);
    Ok(())
}

mod history;
mod pointer;
pub(super) mod projects;
mod schedule;
mod targets;
mod variants;
mod viewer;
