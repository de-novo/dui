//! Exercise the shipped GPUI viewer and sample the selected card after it paints.
use super::{archive::Archive, browser, list, screens, text};
use crate::{
    Result,
    chrome::{Event, Page},
    pixels,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::BTreeSet,
    env, fs,
    path::PathBuf,
    time::{Duration, Instant},
};
use url::Url;

#[derive(Default)]
pub(super) struct Reads {
    requested: BTreeSet<String>,
    observed: Vec<String>,
    expected: Vec<String>,
}
impl Reads {
    pub(super) fn request(&mut self, path: &str) {
        self.requested.insert(path.into());
        if let Some((key, name)) = path
            .strip_prefix("/demo/archive/")
            .and_then(|s| s.split_once('/'))
            && !key.is_empty()
            && !name.contains('/')
            && (name == "source-model.json"
                || name.starts_with("expanded-model") && name.ends_with(".json"))
        {
            self.observed.push(path.into());
        }
    }
    pub(super) fn painted(&mut self, key: &str, width: u32) -> Result {
        ensure!(matches!(width, 390 | 1440), "Invalid viewport width");
        let name = super::MODELS[usize::from(width == 1440)];
        let file = format!("/demo/archive/{key}/{name}");
        if !self.expected.contains(&file) {
            self.expected.push(file);
        }
        ensure!(
            self.observed == self.expected,
            "{key} unexpected viewport model reads at {width}: {:?}",
            self.observed
        );
        Ok(())
    }
    fn event(&mut self, event: &Event) -> Result {
        let v = &event.params;
        match event.method.as_str() {
            "Network.requestWillBeSent" => {
                let url = Url::parse(text(&v["request"], "url"))?;
                self.request(url.path());
                ensure!(
                    !url.path().to_ascii_lowercase().ends_with(".png"),
                    "Unexpected PNG {url}"
                );
            }
            "Network.responseReceived" => {
                let r = &v["response"];
                ensure!(
                    r["status"].as_f64().is_some_and(|n| n < 400.)
                        && r["mimeType"] != "image/png"
                        && v["type"] != "Image",
                    "Unexpected viewer response {} {}",
                    r["status"],
                    r["url"]
                );
            }
            "Network.loadingFailed" if v["canceled"] != true => {
                return Err(format!("Network failure {}", v["errorText"]).into());
            }
            "Runtime.consoleAPICalled" if v["type"] == "error" => {
                return Err(format!("Console error {v}").into());
            }
            "Log.entryAdded" if v["entry"]["level"] == "error" => {
                return Err(format!("Log error {v}").into());
            }
            "Runtime.exceptionThrown" => return Err(format!("Viewer exception {v}").into()),
            _ => {}
        }
        Ok(())
    }
}

struct Viewer<'a> {
    page: Page<'a>,
    archive: &'a Archive,
    reads: &'a RefCell<Reads>,
    size: [u32; 2],
    remaining: Duration,
    results: Vec<Value>,
    switches: Vec<Value>,
    evidence: Option<PathBuf>,
}

/// How long the viewer may take for a state.
const PATIENCE: Duration = Duration::from_secs(60);

fn positive(v: &Value) -> bool {
    v.as_u64().is_some_and(|n| n > 0)
}
fn selected(s: &Value, route: &str) -> bool {
    s["selection"]["route"] == route && text(&s["selection"], "error").is_empty()
}
impl Viewer<'_> {
    fn until(
        &mut self,
        timeout: Duration,
        label: &str,
        check: impl Fn(&Value) -> bool,
    ) -> Result<Value> {
        let start = Instant::now();
        loop {
            let s = self
                .page
                .evaluate(r#"JSON.parse(document.documentElement?.dataset?.duiGpui||"{}")"#)?;
            ensure!(
                text(&s, "error").is_empty(),
                "Viewer failed: {}",
                s["error"]
            );
            if s["ready"] == true && s["loading"] != true && check(&s) {
                return Ok(s);
            }
            ensure!(start.elapsed() < timeout, "GPUI state timeout: {label} {s}");
            self.page.wait(Duration::from_millis(80))?;
        }
    }
    fn wait(&mut self, label: &str, check: impl Fn(&Value) -> bool) -> Result<Value> {
        self.until(PATIENCE, label, check)
    }
    fn dispatch(&mut self, kind: &str, value: &str) -> Result {
        self.page.evaluate(&format!(
            "window.__duiGpuiDispatch({},{})",
            json!(kind),
            json!(value)
        ))?;
        Ok(())
    }
    fn key(&mut self, key: &str, code: &str) -> Result {
        self.page.call(
            "Input.dispatchKeyEvent",
            json!({"type":"keyDown","key":key,"code":code,"text":if key.len()==1{key}else{""}}),
        )?;
        self.page.call(
            "Input.dispatchKeyEvent",
            json!({"type":"keyUp","key":key,"code":code}),
        )?;
        Ok(())
    }
    fn click(&mut self, id: &str) -> Result {
        let p=self.page.evaluate(&format!(r#"(()=>{{const e=document.getElementById({}),b=e.getBoundingClientRect(),x=b.left+b.width/2,y=b.top+b.height/2;return {{x,y,hit:document.elementFromPoint(x,y)===e}}}})()"#,json!(id)))?;
        ensure!(p["hit"] == true, "Obscured control {id}");
        for kind in ["mousePressed", "mouseReleased"] {
            self.page.call(
                "Input.dispatchMouseEvent",
                json!({"type":kind,"x":p["x"],"y":p["y"],"button":"left","clickCount":1}),
            )?;
        }
        Ok(())
    }
    fn capture(&mut self, name: &str, verify: bool) -> Result {
        if !verify && self.evidence.is_none() {
            return Ok(());
        }
        self.page.wait(Duration::from_millis(320))?;
        let bytes = self.page.screenshot()?;
        if verify {
            // Use Chrome's own resampling of the composited map below the controls.
            let data=self.page.evaluate(&format!(r#"(async()=>{{
                const bytes=Uint8Array.from(atob("{}"),c=>c.charCodeAt(0));
                const image=await createImageBitmap(new Blob([bytes],{{type:"image/png"}}));
                const ctx=new OffscreenCanvas(200,200).getContext("2d");
                ctx.drawImage(image,0,110,image.width,image.height-185,0,0,200,200);
                image.close();return Array.from(new Uint32Array(ctx.getImageData(0,0,200,200).data.buffer))
            }})()"#,STANDARD.encode(&bytes)))?;
            let colors = data
                .as_array()
                .ok_or("Missing map pixels")?
                .iter()
                .filter_map(Value::as_u64)
                .collect::<BTreeSet<_>>();
            ensure!(
                colors.len() > 40,
                "Blank GPUI map for {name}: {} colors",
                colors.len()
            );
        }
        if let Some(dir) = &self.evidence {
            fs::write(dir.join(format!("{}-{name}.png", self.size[0])), bytes)?;
        }
        Ok(())
    }
    fn inspect(&mut self, key: &str) -> Result {
        let size = self.size;
        let plan = self
            .archive
            .plans
            .get(&(key.to_owned(), size[0]))
            .filter(|p| !p.is_empty())
            .ok_or_else(|| format!("Missing viewport plan for {key}"))?;
        let start = Instant::now();
        for (index, card) in plan.iter().enumerate() {
            let at = Instant::now();
            let label = format!("{key} {} {}", size[0], card.id);
            ensure!(
                start.elapsed() < self.remaining,
                "Screen audit budget exceeded at {label}"
            );
            self.dispatch("select", &format!("+{index}"))?;
            let s = self.until(Duration::from_secs(5), &label, |s| {
                s["activeProject"] == key && s["viewport"] == json!(size) && s["selected"] == index
            })?;
            ensure!(s["cards"] == plan.len(), "{label} card count mismatch");
            let painted = self.until(
                self.remaining.saturating_sub(start.elapsed()),
                &label,
                |s| {
                    s["activeProject"] == key
                        && s["selected"] == index
                        && selected(s, &card.route)
                        && s["selection"]["waiting"] == false
                        && s["inView"][0] == card.id
                        && s["inexact"] == 0
                        && positive(&s["painted"])
                },
            )?;
            let ms = at.elapsed().as_millis();
            let clip = screens::clip(&painted, card, index, size)?;
            self.page.evaluate("new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(true))))")?;
            let shot = self.page.call(
                "Page.captureScreenshot",
                json!({"format":"png","clip":clip,"captureBeyondViewport":false}),
            )?;
            let image = pixels::raster(&STANDARD.decode(text(&shot, "data"))?)?;
            ensure!(
                screens::detail(&image.rgba, image.width as usize),
                "Blank selected screen body: {label}"
            );
            self.results.push(json!({"project":key,"id":card.id,"route":card.route,"kind":card.kind,"provenance":card.provenance,"heldBytes":painted["memory"],"elapsedMs":ms}));
        }
        self.remaining = self.remaining.saturating_sub(start.elapsed());
        Ok(())
    }
    fn switch(&mut self, key: &str, loaded: &Value, route: Option<&str>) -> Result {
        ensure!(
            loaded["viewport"] == json!(self.size),
            "Incorrect viewport {key}"
        );
        self.reads.borrow_mut().painted(key, self.size[0])?;
        let identity = route
            .map(Value::from)
            .unwrap_or_else(|| loaded["selection"]["route"].clone());
        let other = if self.size[0] == 390 {
            [1440, 920]
        } else {
            [390, 844]
        };
        for size in [other, self.size] {
            let at = Instant::now();
            self.click("viewport")?;
            let s = self.wait(key, |s| {
                s["activeProject"] == key && s["viewport"] == json!(size) && positive(&s["painted"])
            })?;
            self.switches
                .push(json!({"project":key,"width":size[0],"elapsedMs":at.elapsed().as_millis()}));
            self.reads.borrow_mut().painted(key, size[0])?;
            ensure!(
                text(&s["selection"], "error").is_empty()
                    && s["selected"] == loaded["selected"]
                    && s["selection"]["route"] == identity
                    && s["cards"] == loaded["cards"],
                "Selection changed for {key}"
            );
            if size[0] == 1440 && self.archive.oss.contains(key) {
                self.capture(&format!("{key}-wide"), false)?
            }
            if size == self.size {
                self.inspect(key)?;
                if let Some(route) = route {
                    self.dispatch("select", route)?;
                    self.wait(route, |s| selected(s, route))?;
                }
            }
            self.reads.borrow_mut().painted(key, size[0])?;
        }
        Ok(())
    }
    fn workspace(&mut self) -> Result {
        self.capture("map", true)?;
        self.click("find")?;
        self.page
            .call("Input.insertText", json!({"text":"overview"}))?;
        self.wait("search", |s| s["filter"] == "overview" && s["visible"] == 1)?;
        self.capture("search", false)?;
        self.key("Escape", "Escape")?;
        self.wait("clear", |s| {
            text(s, "filter").is_empty() && s["visible"] == 4
        })?;
        self.key("ArrowRight", "ArrowRight")?;
        let focused = self.wait("orders", |s| selected(s, "/orders"))?;
        let [width, height] = self.size;
        for (kind, offset, buttons, count) in [
            ("mousePressed", 0, 1, 1),
            ("mouseMoved", 64, 1, 0),
            ("mouseReleased", 64, 0, 1),
        ] {
            self.page.call("Input.dispatchMouseEvent",json!({"type":kind,"x":width/2,"y":height/2-offset,"buttons":buttons,"button":"left","clickCount":count}))?;
        }
        self.wait("pan", |s| {
            s["selection"]["route"] == "/orders"
                && s["pan"][1]
                    .as_f64()
                    .zip(focused["pan"][1].as_f64())
                    .is_some_and(|(a, b)| a < b)
        })?;
        self.switch("workspace", &focused, Some("/orders"))?;
        self.capture("inspect", false)?;
        for (digit, tab) in [("2", "diff"), ("3", "comments"), ("1", "inspect")] {
            self.key(digit, &format!("Digit{digit}"))?;
            self.wait(tab, |s| s["tab"] == tab)?;
            if tab != "inspect" {
                self.capture(tab, false)?;
            }
        }
        Ok(())
    }
}

pub(super) fn verify(base: &str, size: [u32; 2], cards: u64, archive: &Archive) -> Result<Value> {
    let [width, height] = size;
    let reads = RefCell::new(Reads::default());
    let window = format!("--window-size={width},{height}");
    let mut options = vec![
        window.as_str(),
        "--force-device-scale-factor=1",
        "--hide-scrollbars",
    ];
    if cfg!(target_os = "linux") {
        options.extend(["--enable-unsafe-swiftshader", "--use-angle=swiftshader"]);
    }
    let mut page = Page::launch(
        &options,
        Box::new(|event| {
            reads.borrow_mut().event(event)?;
            Ok(None)
        }),
        true,
    )?;
    // Software drawing of a large project can block the page longer than a usual answer takes.
    page.answer = PATIENCE;
    for method in ["Network.enable", "Runtime.enable", "Log.enable"] {
        page.call(method, json!({}))?;
    }
    page.call("Page.addScriptToEvaluateOnNewDocument",json!({"source":"addEventListener('TrunkApplicationStarted',e=>{window.memories=Object.values(e.detail.wasm).filter(v=>v instanceof WebAssembly.Memory)},{once:true})"}))?;
    browser::navigate(&mut page, &format!("{base}/demo/"), size)?;
    let mut viewer = Viewer {
        page,
        reads: &reads,
        size,
        archive,
        remaining: Duration::from_secs(180),
        results: vec![],
        switches: vec![],
        evidence: env::var_os("DUI_DEMO_FRAMES")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from),
    };
    let initial = viewer.wait("workspace", |s| positive(&s["painted"]))?;
    ensure!(
        initial["renderer"] == "gpui"
            && initial["activeProject"] == "workspace"
            && initial["cards"] == 4
            && initial["painted"] == 4
            && initial["hasDiff"] == true
            && positive(&initial["commentCount"])
            && initial["viewport"] == json!(size),
        "Invalid workspace {initial}"
    );
    let mut projects = vec![];
    for r in &archive.runs {
        let key = text(r, "key");
        if r["captureOnly"] == true || r["comparisonOnly"] == true {
            ensure!(
                !reads
                    .borrow()
                    .requested
                    .contains(&format!("/demo/archive/{key}/graph.json")),
                "Unexpected graph read {key}"
            );
        } else {
            projects.push(key);
        }
    }
    ensure!(
        list(&initial, "projects")
            .iter()
            .map(|p| text(p, "key"))
            .eq(projects.iter().copied())
            && ["workspace", "dispatch", "dui-site"]
                .iter()
                .all(|key| projects.contains(key)),
        "Unexpected viewer projects"
    );
    ensure!(
        reads.borrow().requested.contains("/demo/archive/runs.json"),
        "Missing runs request"
    );
    reads.borrow_mut().painted("workspace", width)?;
    let mut metrics=viewer.page.evaluate(r##"(()=>{
        const c=document.querySelector("canvas");
        return {canvas:[c.width,c.height],memory:memories.length,tools:Array.from(document.querySelectorAll("#tools > *"),e=>e.getBoundingClientRect().toJSON()),
        visibility:document.visibilityState,crossOriginIsolated,sharedMemories:memories.filter(m=>!(m.buffer instanceof ArrayBuffer)).length,
        overflow:document.documentElement.scrollWidth-innerWidth,width:innerWidth,height:innerHeight}
    })()"##)?;
    ensure!(
        positive(&metrics["canvas"][0])
            && positive(&metrics["canvas"][1])
            && positive(&metrics["memory"]),
        "Missing WASM canvas or memory"
    );
    for b in list(&metrics, "tools") {
        ensure!(
            b["width"].as_f64().is_some_and(|n| n > 0.)
                && b["left"].as_f64().is_some_and(|n| n >= 0.)
                && b["right"].as_f64().is_some_and(|n| n <= width as f64)
                && b["bottom"].as_f64().is_some_and(|n| n <= height as f64),
            "Clipped toolbar control"
        );
    }
    metrics
        .as_object_mut()
        .ok_or("Missing metrics")?
        .retain(|k, _| !matches!(k.as_str(), "canvas" | "memory" | "tools"));
    ensure!(
        metrics
            == json!({"visibility":"visible","crossOriginIsolated":false,"sharedMemories":0,"overflow":0,"width":width,"height":height}),
        "Invalid viewer metrics {metrics}"
    );
    viewer.workspace()?;
    viewer.key("p", "KeyP")?;
    for (key, n, name) in [("dispatch", 3, "dispatch"), ("dui-site", cards, "site")] {
        if key == "dui-site" {
            viewer.dispatch("project", key)?;
        }
        let s = viewer.wait(key, |s| {
            s["activeProject"] == key && s["cards"] == n && s["painted"] == n
        })?;
        ensure!(s["viewport"] == json!(size), "Wrong viewport {key}");
        reads.borrow_mut().painted(key, width)?;
        viewer.capture(name, false)?;
    }
    let mut states = json!({"workspace":{"cards":4,"painted":4}});
    let mut checked = false;
    for &key in projects.iter().filter(|k| **k != "workspace") {
        viewer.dispatch("project", key)?;
        let loaded = viewer.wait(key, |s| {
            s["activeProject"] == key && positive(&s["cards"]) && positive(&s["painted"])
        })?;
        viewer.switch(key, &loaded, None)?;
        states[key] = json!({"cards":loaded["cards"],"painted":loaded["painted"]});
        if archive.oss.contains(key) && (!checked || viewer.evidence.is_some()) {
            viewer.capture(key, !checked)?;
            checked = true;
        }
    }
    let other = if width == 390 { 1440 } else { 390 };
    viewer.click("viewport")?;
    viewer.wait("override", |s| {
        s["viewport"][0] == other && positive(&s["painted"])
    })?;
    viewer.dispatch("project", "workspace")?;
    let revisited = viewer.wait("revisit", |s| {
        s["activeProject"] == "workspace" && positive(&s["painted"])
    })?;
    ensure!(revisited["viewport"][0] == other, "Lost viewport override");
    reads.borrow_mut().painted("workspace", other)?;
    viewer.click("theme")?;
    viewer.wait("theme", |s| s["theme"] != initial["theme"])?;
    Ok(
        json!({"width":width,"height":height,"metrics":metrics,"projects":projects.len(),"painted":initial["painted"],"projectStates":states,"screenResults":viewer.results,"switchPaints":viewer.switches,"errors":[]}),
    )
}
