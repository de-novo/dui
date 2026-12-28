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
    fn open(browser: &'a mut Browser, client: &str, width: u32, height: u32) -> Result<Self> {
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
        let tree = page.call("Page.getFrameTree", json!({}))?;
        page.call("Page.setDocumentContent",json!({"frameId":tree["frameTree"]["frame"]["id"],"html":"<!doctype html><html lang=en><body><main></main></body></html>"}))?;
        let expression = format!(
            "import('data:text/javascript;base64,{}').then(()=>true)",
            STANDARD.encode(client)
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
        let bounds = self.call("DOM.getBoxModel", json!({"nodeId":node}))?;
        let rect = &bounds["model"]["content"];
        let point = |i: usize| rect[i].as_f64().ok_or("missing control geometry");
        let x = (point(0)? + point(4)?) * 0.5;
        let y = (point(1)? + point(5)?) * 0.5;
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

fn client(name: &str) -> Result<String> {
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
    Ok(fs::read_to_string(build.path().join(format!("{name}.js")))?)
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
