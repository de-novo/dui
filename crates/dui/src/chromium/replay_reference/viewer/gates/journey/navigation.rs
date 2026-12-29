//! Static-host checks for real IME updates, keyboard navigation and copying.
use super::super::super::open::progress::tab_open;
use super::{Duration, Result, Url, Value, Visit, controls, json, surface, thread};
use std::time::Instant;

impl Visit<'_, '_> {
    pub(super) fn city(&mut self, origin: &Url, report: &mut Value) -> Result<()> {
        let start = Instant::now();
        self.go(&origin.join("?manifest=gates/city.json")?)?;
        let city = self.wait("City Guide", |s| s["cards"] == 40 && s["painted"] == 40)?;
        // A compositor read after the complete map ties the measurement to
        // this navigation without executing any code in the page.
        self.page.call(
            "Page.captureScreenshot",
            json!({"format":"png","clip":{"x":0,"y":0,"width":1,"height":1,"scale":1}}),
        )?;
        let at = start.elapsed().as_millis();
        let tree = self.page.call("Page.getFrameTree", json!({}))?;
        let isolated = match tree["frameTree"]["frame"]["crossOriginIsolatedContextType"].as_str() {
            Some("NotIsolated" | "NotIsolatedFeatureDisabled") => false,
            Some("Isolated") => return Err("static viewer requires cross-origin isolation".into()),
            _ => return Err("no frame isolation observation".into()),
        };
        let (memories, bytes) = surface::memories(self.page)?;
        let usage = self.page.call("Runtime.getHeapUsage", json!({}))?;
        report["cityGuide"] = json!({"cards":city["cards"],"painted":city["painted"],"firstFrameMs":at,
            "memories":memories,"wasmBytes":bytes,"sharedMemories":0,"crossOriginIsolated":isolated,"jsHeapUsed":usage["usedSize"]});

        controls::focus(self.page, "textarea")?;
        self.key("/")?;
        if controls::active(self.page)? != "find" {
            return Err("slash did not focus search".into());
        }
        self.compose("find", &["ㅅ", "서", "서우", "서울"])?;
        let mid = self.wait("Korean filter during composition", |s| {
            s["filter"] == "서울" && s["visible"] == 5
        })?;
        if controls::active(self.page)? != "find"
            || controls::value(self.page, "#find", "value")? != "서울"
        {
            return Err("filter lost focus or the uncommitted text".into());
        }
        self.composition("find", false)?;
        self.frame("ime-composing")?;
        self.page.call("Input.insertText", json!({"text":"서울"}))?;
        let done = self.wait("committed filter", |s| {
            s["filter"] == "서울" && s["visible"] == 5
        })?;
        let events = self.composition("find", true)?;
        if controls::value(self.page, "#find", "value")? != "서울" {
            return Err("committed search text was lost".into());
        }
        report["ime"] = json!({"search":"서울","midCompositionVisible":mid["visible"],"visible":done["visible"],"cards":done["cards"],"events":events});
        self.key("Escape")?;
        self.wait("reset filter", |s| s["filter"] == "" && s["visible"] == 40)?;
        if controls::active(self.page)? != "TEXTAREA" {
            return Err("Escape did not restore map focus".into());
        }
        Ok(())
    }

    pub(super) fn inspect(&mut self, origin: &Url, report: &mut Value) -> Result<()> {
        self.go(&origin.join("?run=workspace&view=compare")?)?;
        self.wait("static comparison", |s| {
            s["activeProject"] == "workspace"
                && s["selected"] == 0
                && super::comparison_drawn(s)
                && s["tab"] == "diff"
                && s["hasDiff"] == true
                && s["writableComments"] == false
                && s["commentCount"] == 1
                && s["selection"]["route"] == "/orders"
        })?;
        self.frame("static-compare")?;
        report["accessibility"] = controls::check_names(self.page)?;
        controls::focus(self.page, "textarea")?;
        for (digit, tab) in [("1", "inspect"), ("3", "comments"), ("2", "diff")] {
            self.key(digit)?;
            self.wait(tab, |s| tab_open(s, tab))?;
            if controls::attr(self.page, "#composer", "hidden")?.is_none() {
                return Err("static composer became writable".into());
            }
        }
        self.key("ArrowRight")?;
        let second = self.wait("next card", |s| s["selected"] == 1)?;
        self.key("ArrowLeft")?;
        self.wait("previous card", |s| s["selected"] == 0)?;
        // Leave the map's own key handler by pressing the noninteractive
        // edge of the native toolbar. Then traverse its controls in DOM order.
        let tools = self.page.node("#tools")?;
        let group = self.page.call("DOM.getBoxModel", json!({"nodeId":tools}))?;
        let border = &group["model"]["border"];
        let x = border[0].as_f64().ok_or("toolbar left edge")?;
        let right = border[2].as_f64().ok_or("toolbar right edge")?;
        let y = border[1].as_f64().ok_or("toolbar top edge")?;
        self.page.press((x + right) / 2.0, y + 2.0, 0)?;
        let mut order = Vec::new();
        for _ in 0..10 {
            self.key("Tab")?;
            order.push(controls::active(self.page)?);
        }
        let expected = ["find", "viewport", "theme", "field", "value", "copy"];
        if !order.iter().take(expected.len()).eq(expected) {
            return Err(format!("unexpected native Tab order: {order:?}").into());
        }
        report["keyboard"] = json!({"tabOrder":order,"arrows":[0,second["selected"],0],"tabs":["inspect","comments","diff"]});
        // After the three map tabs, the fourth (last) card is selected.
        // Wait for ArrowRight to wrap around before reading its source.
        controls::focus(self.page, "textarea")?;
        self.wait("last card", |s| s["selected"] == 3)?;
        self.key("ArrowRight")?;
        let first = |s: &Value| {
            s["selected"] == 0
                && s["selection"]["route"] == "/orders"
                && s["selection"]["source"].is_string()
        };
        self.wait("first card source", first)?;
        self.key("1")?;
        let selected = self.wait("inspect selection", |s| tab_open(s, "inspect") && first(s))?;
        report["selection"] = self.copy(&selected)?;
        let before = selected["theme"].as_str().ok_or("no theme")?;
        let after = match before {
            "dark" => "light",
            "light" => "dark",
            _ => return Err("unknown theme".into()),
        };
        for target in [after, before] {
            self.page.click("#theme", 0)?;
            self.wait("theme change", |s| s["theme"] == target)?;
            if controls::attr(self.page, "html", "data-theme")?.as_deref() != Some(target) {
                return Err("map theme and native controls disagree".into());
            }
            if target == after {
                self.frame(&format!("theme-{after}"))?;
            }
        }
        report["themes"] = json!([before, after, before]);
        Ok(())
    }

    fn copy(&mut self, selected: &Value) -> Result<Value> {
        let field = controls::value(self.page, "#field", "value")?;
        let name = field
            .as_str()
            .filter(|v| matches!(*v, "text" | "source"))
            .ok_or("invalid selection field")?;
        let value = controls::value(self.page, "#value", "value")?;
        let text = value
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or("empty selection")?;
        if selected["selection"][name] != value {
            return Err("copy field does not match the selected node".into());
        }
        // DOM.getDocument would reset tracked node IDs. Resolve both
        // controls in a single document before observing the live region.
        let document = self.page.call("DOM.getDocument", json!({"depth":0}))?;
        let mut node = |selector: &str| -> Result<u64> {
            self.page.call(
                "DOM.querySelector",
                json!({"nodeId":document["root"]["nodeId"],"selector":selector}),
            )?["nodeId"]
                .as_u64()
                .filter(|&id| id != 0)
                .ok_or_else(|| format!("missing {selector}").into())
        };
        let button = node("#copy")?;
        let status = node("#status")?;
        self.events_mut()?.notices.arm(status);
        self.page
            .call("DOM.requestChildNodes", json!({"nodeId":status,"depth":1}))?;
        let cursor = self.events()?.notices.messages().len();
        let bounds = self
            .page
            .call("DOM.getBoxModel", json!({"nodeId":button}))?;
        let rect = &bounds["model"]["content"];
        let point = |i: usize| rect[i].as_f64().ok_or("missing copy bounds");
        self.page.press(
            (point(0)? + point(4)?) / 2.,
            (point(1)? + point(5)?) / 2.,
            0,
        )?;
        // The next draw can replace the live region before a timed read.
        // Observe its actual changes from the moment the button was pressed.
        let end = Instant::now() + Duration::from_secs(3);
        let status = loop {
            self.page.call("Page.getLayoutMetrics", json!({}))?;
            if let Some(message) = self.events()?.notices.messages()[cursor..]
                .iter()
                .find(|s| s.starts_with("Copied") || s.starts_with("Text selected"))
            {
                break message.clone();
            }
            if Instant::now() >= end {
                return Err("copy did not announce selection".into());
            }
            thread::sleep(Duration::from_millis(40));
        };
        if controls::value(self.page, "#value", "selectionStart")? != 0
            || controls::value(self.page, "#value", "selectionEnd")? != text.encode_utf16().count()
            || controls::value(self.page, "#value", "value")? != value
        {
            return Err("copy did not select the entire field".into());
        }
        Ok(json!({"field":field,"value":value,"selected":true,"status":status}))
    }
}
