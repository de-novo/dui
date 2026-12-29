//! Compare a fixture's native page with the expanded model of its viewer, then save its source
//! ten times and compare every new model. The save times exclude the GPUI repaint.
use super::{
    Case, Duration, Path, Result, Value, array, copy, env, fs, json,
    page::{Page, VIEWPORTS},
    path, read, string, tree,
    viewer::{self, Running},
};
use std::time::Instant;

mod attributes;
mod factory;
mod fields;
mod icon;
mod locals;
pub(super) use {
    attributes::Attributes, factory::Factory, fields::Fields, icon::Icon, locals::Locals,
};

/// A mapped project behind `dui serve`.
pub(super) struct Served {
    _running: Running,
    pub url: String,
    pub archive: String,
}
impl Served {
    /// Neither the map nor the viewer server may start a browser.
    pub(super) fn start(c: &Case) -> Result<Self> {
        let env = [("DUI_CHROMIUM", "/absent")];
        let mapped = c.expect(&env, &["map", path(&c.site)], 0)?.json()?;
        let archive = string(&mapped["output"]).to_owned();
        let mut command = c.command(&env, &["serve", &archive]);
        let (running, url) = viewer::start(&mut command, Duration::from_secs(20))?;
        Ok(Self {
            _running: running,
            url,
            archive,
        })
    }
    pub(super) fn model(&self) -> Result<Value> {
        read(Path::new(&self.archive).join("source-model.json"))
    }
}

pub(super) struct Picture {
    pub model: Value,
    pub root: Value,
    pub execution: Value,
}

/// One screen in the GPUI viewer. The viewer paints an archive once, so saves are read from the
/// model API that the viewer uses.
pub(super) struct Screen {
    api: String,
    name: String,
    size: (u32, u32),
    revision: i64,
}
impl Screen {
    pub(super) fn open(page: &mut Page, url: &str, name: &str, size: (u32, u32)) -> Result<Self> {
        let (width, height) = (size.0.to_string(), size.1.to_string());
        let query = viewer::query(&[("screen", name), ("width", &width), ("height", &height)]);
        page.resize(size.0, size.1)?;
        page.navigate(&format!("{url}/?{query}"))?;
        let deadline = Instant::now() + Duration::from_secs(30);
        let project = loop {
            let state =
                page.evaluate(r#"JSON.parse(document.documentElement?.dataset.duiGpui || "{}")"#)?;
            let error = state["error"].as_str().unwrap_or_default();
            ensure!(error.is_empty(), "{error}");
            let painted = state["painted"].as_f64() > Some(0.0);
            let shown = state["inView"]
                .as_array()
                .is_some_and(|screens| screens.contains(&json!(name)));
            if state["ready"] == true && state["renderer"] == "gpui" && painted && shown {
                let project = state["activeProject"].as_str();
                let project = project.filter(|project| !project.is_empty());
                break project.ok_or("the viewer names no project")?.to_owned();
            }
            ensure!(
                Instant::now() < deadline,
                "GPUI did not paint {name}: {state}"
            );
            page.wait(Duration::from_millis(50))?;
        };
        Ok(Self {
            api: format!(
                "{url}/api/source-model?{}",
                viewer::query(&[("run", &project)])
            ),
            name: name.to_owned(),
            size,
            revision: -1,
        })
    }
    /// Wait for a newer model whose screen contains a text node with this text.
    pub(super) fn read(
        &mut self,
        page: &mut Page,
        marker: &str,
        limit: Duration,
    ) -> Result<Picture> {
        let deadline = Instant::now() + limit;
        loop {
            if let Some(picture) = self.next()? {
                let shown = tree::nodes(&picture.root, None)
                    .into_iter()
                    .any(|node| node["kind"] == "text" && tree::text(node).trim() == marker);
                if shown {
                    return Ok(picture);
                }
            }
            ensure!(
                Instant::now() < deadline,
                "missing {marker} in {} after revision {}",
                self.name,
                self.revision
            );
            page.wait(Duration::from_millis(30))?;
        }
    }
    /// The executed screen of a model that was not read before.
    fn next(&mut self) -> Result<Option<Picture>> {
        let get = |url: &str| -> Result<Value> { Ok(serde_json::from_str(&viewer::get(url)?)?) };
        let snapshot = get(&self.api)?;
        let revision = snapshot["revision"].as_i64().ok_or("missing revision")?;
        let screen = super::find(&snapshot["model"]["screens"], "id", self.name.as_str());
        if snapshot["watch"]["status"] != "ready" || revision <= self.revision {
            return Ok(None);
        }
        let component = string(&screen["component"]);
        let (width, height) = (self.size.0.to_string(), self.size.1.to_string());
        let number = revision.to_string();
        let mut fields = vec![
            ("execute", "1"),
            ("component", component),
            ("width", &width),
            ("height", &height),
            ("revision", &number),
        ];
        if let Some(route) = screen["route"].as_str().filter(|route| !route.is_empty()) {
            fields.push(("route", route));
        }
        let mut reply = get(&format!("{}&{}", self.api, viewer::query(&fields)))?;
        let execution = reply["execution"].take();
        if ["pending", "stale"]
            .map(Value::from)
            .contains(&execution["status"])
        {
            return Ok(None);
        }
        assert_eq!(execution["modelRevision"], revision, "{execution}");
        let model = reply["model"].take();
        let components = model["components"].as_array().into_iter().flatten();
        let root = components
            .filter(|item| item["id"] == component)
            .map(|item| item["root"].clone())
            .find(|root| !root.is_null())
            .ok_or_else(|| format!("no expanded {component}: {execution}"))?;
        self.revision = revision;
        Ok(Some(Picture {
            model,
            root,
            execution,
        }))
    }
}

/// What the viewer shows before the first save.
pub(super) struct Mounted<'a> {
    c: &'a Case,
    page: &'a mut Page,
    url: &'a str,
    picture: &'a Picture,
    native: &'a Value,
    size: (u32, u32),
}

/// A fixture and what must hold for it.
pub(super) trait Fixture {
    const NAME: &'static str;
    const SOURCE: &'static str = "src/App.tsx";
    const NATIVE: &'static str = "native.html";
    /// Text that the unchanged source shows.
    const TEXT: &'static str;
    const SAVE_LIMIT: Duration = Duration::from_secs(6);
    /// Reads from the native page what `view` reads from the model.
    const EXPRESSION: &'static str;
    fn archived(&self, model: &Value) -> Result;
    fn native(&self, view: &Value) -> Result;
    fn view(&self, root: &Value) -> Value;
    fn shows(&self, view: &Value, native: &Value, text: &str);
    fn edit(&self, source: &str, text: &str, index: u32) -> String;
    /// The last save may change more than the text.
    fn last(&self, view: &Value, native: &Value, text: &str) {
        self.shows(view, native, text);
    }
    /// Checks of the viewer page before and after the saves.
    fn page(&self, _page: &mut Page) -> Result {
        Ok(())
    }
    fn mounted(&self, _mounted: Mounted) -> Result<Value> {
        Ok(Value::Null)
    }
}

pub(super) fn check<F: Fixture>(c: &Case, fixture: &F) -> Result<Value> {
    copy(&env::current_dir()?.join("fixtures").join(F::NAME), &c.site)?;
    let source = c.site.join(F::SOURCE);
    let original = fs::read_to_string(&source)?;
    let native_url = url::Url::from_file_path(c.site.join(F::NATIVE))
        .map_err(|()| "expected an absolute fixture path")?;
    let served = Served::start(c)?;
    let model = served.model()?;
    fixture.archived(&model)?;
    let screen = string(&model["screens"][0]["id"]);
    let mut page = Page::open()?;
    let mut runs = Vec::new();
    for (width, height, name) in VIEWPORTS {
        fs::write(&source, &original)?;
        page.resize(width, height)?;
        page.visit(native_url.as_str())?;
        let native = page.evaluate(F::EXPRESSION)?;
        ensure!(
            !native.is_null(),
            "{name}: nothing to compare on the native page"
        );
        fixture.native(&native)?;
        let size = super::png_size(&page.screenshot()?)?;
        assert_eq!(size, (width, height), "{name}");

        let mut shown = Screen::open(&mut page, &served.url, screen, (width, height))?;
        let picture = shown.read(&mut page, F::TEXT, Duration::from_secs(20))?;
        let mounted = fixture.view(&picture.root);
        fixture.shows(&mounted, &native, F::TEXT);
        fixture.page(&mut page)?;
        let details = fixture.mounted(Mounted {
            c,
            page: &mut page,
            url: &served.url,
            picture: &picture,
            native: &native,
            size: (width, height),
        })?;

        let mut samples = Vec::new();
        let mut hot = Value::Null;
        for index in 0..10 {
            let text = format!("{} {index:02}", F::TEXT);
            let next = fixture.edit(&original, &text, index);
            ensure!(next.contains(&text), "the edit does not add {text}");
            let started = Instant::now();
            fs::write(&source, next)?;
            hot = fixture.view(&shown.read(&mut page, &text, F::SAVE_LIMIT)?.root);
            samples.push(started.elapsed());
            if index < 9 {
                fixture.shows(&hot, &native, &text);
            } else {
                fixture.last(&hot, &native, &text);
            }
        }
        fixture.page(&mut page)?;
        let mut run = json!({
            "name": name,
            "width": width,
            "height": height,
            "native": native,
            "mounted": mounted,
            "hot": hot,
            "saves": super::reload::times(&samples)?,
        });
        if !details.is_null() {
            run["details"] = details;
        }
        runs.push(run);
    }
    Ok(json!({
        "ok": true,
        "fixture": format!("fixtures/{}", F::NAME),
        "measurement": "Source write to expanded model response, excluding GPUI repaint",
        "runs": runs,
    }))
}

/// The entry of a component's slot in an archived model.
fn slot<'a>(model: &'a Value, component: &str, name: &str) -> &'a Value {
    let component = super::find(&model["components"], "name", component);
    super::find(&component["slots"], "name", name)
}
fn section<'a>(card: &'a Value, case: &str) -> &'a Value {
    super::find(&card["sections"], "caseId", case)
}
fn sections(card: &Value) -> &[Value] {
    array(&card["sections"])
}
