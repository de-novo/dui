//! Independent, opt-in observations on the same two builds as the shipped CLI.
//! Browser accessibility and geometry readings never come from the replay graph.
pub(in crate::chromium) mod viewer;
use super::{Browser, Reference, Result, Value, executable, fs, json, variants::Origin};
use std::{
    env,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const OVERVIEW: &str = r#"[role="tab"][id$="-trigger-overview"]"#;
const ANALYTICS: &str = r#"[role="tab"][id$="-trigger-analytics"]"#;
const REPORTS: &str = r#"[role="tab"][id$="-trigger-reports"]"#;

fn wait<T>(mut read: impl FnMut() -> Result<T>) -> Result<T> {
    let start = Instant::now();
    loop {
        match read() {
            Ok(value) => return Ok(value),
            Err(error) if start.elapsed() > Duration::from_secs(10) => return Err(error),
            Err(_) => std::thread::sleep(Duration::from_millis(25)),
        }
    }
}

fn property(node: &Value, name: &str) -> Result<bool> {
    let props = node["properties"]
        .as_array()
        .ok_or("missing accessibility properties")?;
    match props.iter().find(|p| p["name"] == name) {
        None => Ok(false),
        Some(prop) => prop["value"]["value"]
            .as_bool()
            .ok_or_else(|| "expected boolean accessibility property".into()),
    }
}

fn control(page: &mut Reference<'_>, selector: &str) -> Result<Value> {
    let doc = page.call("DOM.getDocument", json!({"depth":0}))?;
    let matches = page.call(
        "DOM.querySelectorAll",
        json!({"nodeId":doc["root"]["nodeId"],"selector":selector}),
    )?;
    let [id] = matches["nodeIds"]
        .as_array()
        .ok_or("missing query result")?
        .as_slice()
    else {
        return Err(format!("expected one control for {selector}").into());
    };
    let ax = page.call(
        "Accessibility.getPartialAXTree",
        json!({"nodeId":id,"fetchRelatives":false}),
    )?;
    let node = &ax["nodes"][0];
    if node["ignored"] != false {
        return Err(format!("control is missing from the accessibility tree: {selector}").into());
    }
    let model = page.call("DOM.getBoxModel", json!({"nodeId":id}))?;
    let border = &model["model"]["border"];
    if !border
        .as_array()
        .is_some_and(|v| v.len() == 8 && v.iter().all(Value::is_number))
    {
        return Err("missing browser geometry".into());
    }
    Ok(json!({
        "role":node["role"]["value"], "name": node["name"]["value"],
        "focused":property(node, "focused")?, "disabled":property(node, "disabled")?,
        "selected":property(node,"selected")?, "border":border
    }))
}

fn focus(page: &mut Reference<'_>, selector: &str) -> Result<()> {
    let id = page.node(selector)?;
    page.call("DOM.focus", json!({"nodeId":id}))?;
    Ok(())
}

fn tabs(page: &mut Reference<'_>, selected: &str) -> Result<Value> {
    wait(|| {
        let overview = control(page, OVERVIEW)?;
        let analytics = control(page, ANALYTICS)?;
        let reports = control(page, REPORTS)?;
        if overview["selected"] != (selected == "overview")
            || analytics["selected"] != (selected == "analytics")
        {
            return Err(format!("browser did not select {selected}").into());
        }
        Ok(json!({"overview":overview,"analytics":analytics,"reports":reports}))
    })
}

/// The original HTML keeps its external stylesheet link. Match the same
/// explicit offline answer by exact URL in both independent processes.
struct Sheet {
    url: String,
    body: Vec<u8>,
    digest: String,
}

/// Both the built dashboard and its development server use the exact same
/// recorded answer for the external font sheet. Never fetch it in a check.
pub(super) fn dashboard_cache(build: &Path, output: &Path) -> Result<PathBuf> {
    Sheet::prepare(build, output)?;
    Ok(output.join("controlled-cache"))
}

impl Sheet {
    fn prepare(build: &Path, output: &Path) -> Result<Self> {
        use dui_built_css::remote::{RemoteResource, store};
        use sha2::{Digest, Sha256};
        let inputs: Value = serde_json::from_str(include_str!(
            "../../../../../fixtures/state-replay/projects.json"
        ))?;
        let sheet = &inputs["dashboard"]["offlineSheet"];
        let url = sheet["url"]
            .as_str()
            .ok_or("missing stylesheet URL")?
            .to_owned();
        let body = sheet["body"]
            .as_str()
            .ok_or("missing stylesheet sample")?
            .as_bytes()
            .to_vec();
        let digest = format!("{:x}", Sha256::digest(&body));
        if sheet["sha256"] != digest
            || !fs::read_to_string(build.join("index.html"))?.contains(&url)
        {
            return Err("unrecognized dashboard stylesheet".into());
        }
        store(
            &output.join("controlled-cache"),
            &RemoteResource {
                url: url.clone(),
                final_url: url.clone(),
                status: 200,
                content_type: Some("text/css".into()),
                access_control_allow_origin: None,
                request_origin: None,
                sha256: digest.clone(),
                bytes: body.clone(),
                fetched_at: "2026-12-28T17:32:00Z".into(),
                replayed: false,
            },
        )?;
        Ok(Self { url, body, digest })
    }
}

fn environment(page: &mut Reference<'_>) -> Result<()> {
    page.call("Emulation.setTimezoneOverride", json!({"timezoneId":"UTC"}))?;
    page.call("Emulation.setLocaleOverride", json!({"locale":"en-US"}))?;
    page.call("Accessibility.enable", json!({}))?;
    Ok(())
}

fn dashboard(port: u16, width: u32, height: u32, sheet: &Sheet) -> Result<Value> {
    let profile = tempfile::tempdir()?;
    let mut browser = Browser::local(&executable(), profile.path(), port)?;
    let mut page = Reference::attach(&mut browser, width, height)?;
    environment(&mut page)?;
    page.browser
        .network
        .rules
        .mock_stylesheet(&sheet.url, &sheet.body);
    page.call(
        "Fetch.enable",
        json!({"patterns":[{"urlPattern":"https://*","resourceType":"Stylesheet"}]}),
    )?;
    page.call(
        "Page.navigate",
        json!({"url":format!("http://127.0.0.1:{port}/")}),
    )?;
    let initial = tabs(&mut page, "overview")?;
    if !page.browser.network.traffic.used_mock(&sheet.url) {
        return Err("the browser did not consume the controlled stylesheet".into());
    }
    focus(&mut page, ANALYTICS)?;
    let opened = tabs(&mut page, "analytics")?;
    page.click(ANALYTICS, 0)?;
    let repeated = tabs(&mut page, "analytics")?;
    focus(&mut page, OVERVIEW)?;
    let restored = tabs(&mut page, "overview")?;
    // Availability is observable even though dispatch on the disabled tab is
    // outside the active path.
    if restored["reports"]["disabled"] != true {
        return Err("reports became actionable".into());
    }
    Ok(json!([initial, opened, repeated, restored]))
}

fn search(page: &mut Reference<'_>, expected: &str) -> Result<Value> {
    wait(|| {
        let result = page.text("result")?;
        if result != expected {
            return Err(format!("expected {expected}, observed {result}").into());
        }
        Ok(json!({
            "text":result, "query":control(page, "#query")?,
            "submit":control(page,"#submit")?, "retry":control(page,"#retry")?
        }))
    })
}

fn catalog(port: u16, width: u32, height: u32, sample: bool) -> Result<Value> {
    let profile = tempfile::tempdir()?;
    let mut browser = Browser::local(&executable(), profile.path(), port)?;
    let mut page = Reference::attach(&mut browser, width, height)?;
    let origin = format!("http://127.0.0.1:{port}");
    environment(&mut page)?;
    if sample {
        page.call("Page.navigate", json!({"url":format!("{origin}/seed")}))?;
        wait(|| {
            if page.text("result")? == "Seed" {
                Ok(())
            } else {
                Err("waiting for origin".into())
            }
        })?;
        page.call("DOMStorage.enable", json!({}))?;
        page.call("DOMStorage.setDOMStorageItem",json!({"storageId":{"securityOrigin":origin,"isLocalStorage":false},"key":"sample","value":"demo"}))?;
    }
    page.call("Page.navigate", json!({"url":format!("{origin}/")}))?;
    let mut visits = vec![search(&mut page, "Ready")?];
    focus(&mut page, "#query")?;
    visits.push(search(&mut page, "Ready")?);
    page.call("Input.insertText", json!({"text":"example"}))?;
    visits.push(search(&mut page, "Ready")?);
    focus(&mut page, "#submit")?;
    visits.push(search(&mut page, "Ready")?);
    page.click("#submit", 0)?;
    visits.push(search(&mut page, "Ready")?);
    page.click("#submit", 0)?;
    visits.push(search(&mut page, if sample { "Failed" } else { "Guest" })?);
    if sample {
        focus(&mut page, "#retry")?;
        visits.push(search(&mut page, "Failed")?);
        page.click("#retry", 0)?;
        visits.push(search(&mut page, "Recovered")?);
    }
    Ok(Value::Array(visits))
}

fn root(name: &str) -> Result<PathBuf> {
    let value = env::var_os(name).ok_or_else(|| format!("required project path {name}"))?;
    Ok(Path::new(&value).canonicalize()?)
}

pub(in crate::chromium) fn record() -> Result<()> {
    let output = root("DUI_REFERENCE_DIR")?;
    let build = root("DUI_DASHBOARD_BUILD")?;
    let sheet = Sheet::prepare(&build, &output)?;
    let server =
        crate::universal_web::start_universal_session(&build, &json!({"host":"static","root":"."}))
            .map_err(|_| "could not serve the compiled project")?;
    let app = Origin::catalog(&root("DUI_CATALOG_BUILD")?)?;
    for (w, h) in [(390, 844), (1440, 920)] {
        let observed = json!({
            "viewport":[w,h],
            "sheetSha256":sheet.digest, "tabs": dashboard(server.port(), w,h, &sheet)?,
            "guest": catalog(app.port,w,h,false)?,
            "sample": catalog(app.port,w,h,true)?,
        });
        let file = output.join(format!("reference-{w}.json"));
        fs::write(file, serde_json::to_vec_pretty(&observed)?)?;
        eprintln!("{w}x{h} browser reference captured");
    }
    Ok(())
}
