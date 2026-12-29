//! `dui map` starts no browser and no app process by default (AGENTS.md#never, #368). It still
//! maps a static build, a running URL and the source, and states what only a browser can add.
use super::{
    Case, Env, Path, PathBuf, Reply, Result, Value, array, copy, env, fs, hosts, json, path, read,
    sorted, string,
    viewer::{self, Running},
};
use std::{
    thread::sleep,
    time::{Duration, Instant},
};

/// Neither a browser nor a program from PATH can start.
const OFFLINE: Env = &[("PATH", ""), ("DUI_CHROMIUM", "/absent")];
const COMPONENT: &str = "src/Orders.tsx#Orders";

fn matches(pattern: &str, text: &str) -> Result {
    ensure!(
        regex::Regex::new(pattern)?.is_match(text),
        "expected {pattern}: {text}"
    );
    Ok(())
}
fn output<'a>(report: &'a Value, file: &str) -> Result<String> {
    let dir: &'a str = string(&report["output"]);
    Ok(fs::read_to_string(Path::new(dir).join(file))?)
}
fn model(report: &Value, file: &str) -> Result<Value> {
    Ok(serde_json::from_str(&output(report, file)?)?)
}
fn no_browser(report: &Value) {
    assert_eq!(report.get("browser"), Some(&Value::Null));
}
fn fixture(name: &str) -> Result<PathBuf> {
    Ok(env::current_dir()?.join(name))
}
fn offline(c: &Case, home: &str, args: &[&str]) -> Result<Value> {
    c.at(home, OFFLINE, args, 0)?.json()
}
fn planned(report: &Value) {
    let cells = array(&report["cells"]);
    assert!(
        cells.iter().all(|cell| cell["status"] == "unverified"
            && cell["reason"] == "not-rendered"
            && cell["image"].as_str().unwrap_or_default().is_empty()),
        "cells must be planned, not captured: {cells:?}"
    );
}

struct Programs {
    /// Records each call and exits with an error.
    spy: PathBuf,
    log: PathBuf,
    absent: String,
}
impl Programs {
    fn unused(&self, step: &str) -> Result {
        ensure!(
            !self.log.try_exists()?,
            "{step} started a program: {}",
            fs::read_to_string(&self.log)?
        );
        Ok(())
    }
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let programs = Programs {
        spy: hosts::install(c, "mock-spy")?,
        log: c.dir.path().join("spy.log"),
        absent: c.home("no-browser"),
    };
    let run = source_entries(c)?;
    static_fallback(c, &programs, &run)?;
    live_revisions(c, &programs)?;
    disabled(c, &programs, &run)?;
    runtime_route(c)?;
    next_routes(c, &programs)?;
    command_host(c, &programs)?;
    filters(c)?;
    let summary = served_html(c, &programs)?;
    rust_projects(c)?;
    declared_entry(c)?;
    electron(c, &programs)?;
    Ok(summary)
}

/// The source model is the same with and without a named entry.
fn source_entries(c: &Case) -> Result<String> {
    let project = fixture("fixtures/source-model")?;
    let mut runs = Vec::new();
    for entry in [&[][..], &["--entry", "src/App.tsx"]] {
        let mut args = vec!["map", path(&project)];
        args.extend(entry);
        let report = offline(c, "tsx-home", &args)?;
        assert_eq!(report["screenDiscovery"]["kind"], "tsx-source");
        no_browser(&report);
        assert_eq!(report["cells"], json!([]));
        let graph = model(&report, "graph.json")?;
        assert_eq!(graph["sourceModel"], "source-model.json");
        let first = &graph["nodes"][0];
        assert_eq!(first["name"], "Orders");
        assert_eq!(first["component"], COMPONENT);
        assert_eq!(first["location"]["file"], "src/App.tsx");
        let labels: Vec<_> = array(&graph["nodes"]).iter().map(|n| &n["label"]).collect();
        assert_eq!(labels, ["/", "/settings"]);
        assert_eq!(
            edges(array(&graph["edges"])),
            [
                ("route:/", "route:/settings"),
                ("route:/settings", "route:/")
            ]
        );
        runs.push((
            output(&report, "source-model.json")?,
            string(&report["output"]).to_owned(),
        ));
    }
    assert_eq!(runs[0].0, runs[1].0);
    Ok(runs.swap_remove(0).1)
}
fn edges<'a>(edges: impl IntoIterator<Item = &'a Value>) -> Vec<(&'a str, &'a str)> {
    let pair = |edge: &'a Value| (string(&edge["source"]), string(&edge["target"]));
    edges.into_iter().map(pair).collect()
}

fn serve(
    c: &Case,
    programs: &Programs,
    home: &str,
    run: &str,
    extra: &[&str],
) -> Result<(Running, String)> {
    let home = c.home(home);
    let mut args = vec!["serve", run];
    args.extend(extra);
    let env = [
        ("HOME", home.as_str()),
        ("DUI_CHROMIUM", path(&programs.spy)),
    ];
    let (running, url) = viewer::start(&mut c.command(&env, &args), Duration::from_secs(5))?;
    Ok((running, url + "/api/source-model?"))
}
fn execute(extra: &[(&str, &str)]) -> String {
    let mut fields = vec![
        ("execute", "1"),
        ("component", COMPONENT),
        ("route", "/"),
        ("width", "390"),
        ("height", "844"),
    ];
    fields.extend(extra);
    viewer::query(&fields)
}

/// The viewer may use the sandboxed runtime but never the configured browser. Without a built
/// client, the labelled static expansion stays.
fn static_fallback(c: &Case, programs: &Programs, run: &str) -> Result {
    let (_viewer, api) = serve(c, programs, "viewer-home", run, &[])?;
    let url = api + &execute(&[]);
    let mut reply = Value::Null;
    for _ in 0..80 {
        reply = viewer::read(&url)?;
        let status = &reply["execution"]["status"];
        if status != "pending" && status != "stale" {
            break;
        }
        sleep(Duration::from_millis(100));
    }
    let execution = &reply["execution"];
    assert_eq!(execution["status"], "execution-failed");
    assert_eq!(execution["result"], "static");
    matches("execution-input-missing", string(&execution["reason"]))?;
    let label = "static expansion used as the labelled fallback";
    assert!(
        array(&reply["model"]["diagnostics"]).iter().any(|item| {
            item["code"] == "execution-failed"
                && item["message"]
                    .as_str()
                    .is_some_and(|text| text.contains(label))
        }),
        "{}",
        reply["model"]["diagnostics"]
    );
    programs.unused("viewer execution")
}

/// The live model API of one viewer.
struct Live(String);
impl Live {
    fn revision_after(&self, last: i64) -> Result<i64> {
        for _ in 0..100 {
            let reply = viewer::read(&self.0)?;
            let revision = reply["revision"].as_i64().ok_or("missing revision")?;
            if reply["watch"]["status"] == "ready" && revision > last {
                return Ok(revision);
            }
            sleep(Duration::from_millis(100));
        }
        Err(format!("no live revision after {last}").into())
    }
    fn execute(&self, revision: i64, state: &str) -> Result<Value> {
        let revision = revision.to_string();
        let url = self.0.clone() + &execute(&[("revision", &revision), ("state", state)]);
        for _ in 0..100 {
            let reply = viewer::read(&url)?;
            if reply["execution"]["status"] != "pending" {
                return Ok(reply);
            }
            sleep(Duration::from_millis(100));
        }
        Err(format!("no execution result at revision {revision}").into())
    }
}
fn bundle(project: &Path, script: &str) -> Result {
    Ok(fs::write(project.join("dist/assets/index.js"), script)?)
}
fn heading(text: &str) -> String {
    format!("document.getElementById('root').innerHTML='<main><h1>{text}</h1></main>'")
}
/// A build that shows its screen only with a stored session.
fn guarded(heading: &str) -> String {
    format!(
        r#"document.getElementById("root").innerHTML = localStorage.getItem("session")
        ? '<main data-dui-component="{COMPONENT}">{heading}</main>'
        : '<form><h1>Sign in</h1><input type="password"><button>Sign in</button></form>'"#
    )
}

/// A source edit and the rebuild after it are separate events. The old build output never
/// replaces the new static revision.
fn live_revisions(c: &Case, programs: &Programs) -> Result {
    let project = c.dir.path().join("live-project");
    copy(&fixture("fixtures/source-model")?, &project)?;
    fs::create_dir_all(project.join("dist/assets"))?;
    fs::write(
        project.join("dist/index.html"),
        r#"<!doctype html><html><head></head><body><div id="root"></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )?;
    bundle(&project, &heading("Old content"))?;
    let args = ["map", path(&project), "--entry", "src/App.tsx"];
    let archive = c
        .at("live-home", &[("DUI_OFFLINE", "1")], &args, 0)?
        .json()?;
    let run = string(&archive["output"]);
    let (_viewer, api) = serve(c, programs, "live-home", run, &[])?;
    let live = Live(api);
    let shows = |reply: &Value, text: &str| reply["model"].to_string().contains(text);

    let first = live.revision_after(-1)?;
    let invalid = live.execute(first, "missing")?;
    assert_eq!(invalid["execution"]["result"], "static");
    matches(
        "invalid or missing selected state",
        string(&invalid["execution"]["reason"]),
    )?;
    assert!(invalid.get("model").is_none(), "{invalid}");
    let old = live.execute(first, "")?;
    assert_eq!(old["execution"]["status"], "executed", "{old}");
    assert_eq!(old["execution"]["origin"], "run");
    assert_eq!(old["execution"]["mocked"], false);
    assert!(shows(&old, "Old content"), "{old}");

    let source = project.join("src/Orders.tsx");
    let edited = fs::read_to_string(&source)?.replacen("No orders yet", "New source", 1);
    fs::write(&source, edited)?;
    let edited = live.revision_after(first)?;
    let superseded = live.execute(first, "")?;
    assert_eq!(superseded["execution"]["status"], "stale");
    assert_eq!(superseded["execution"]["modelRevision"], edited);
    assert!(superseded.get("model").is_none(), "{superseded}");
    let stale = live.execute(edited, "")?;
    assert_eq!(stale["execution"]["result"], "static");
    matches("predate", string(&stale["execution"]["reason"]))?;
    bundle(&project, &heading("New output"))?;
    let rebuilt = live.revision_after(edited)?;
    let now = live.execute(rebuilt, "")?;
    assert_eq!(now["execution"]["status"], "executed", "{now}");
    assert!(shows(&now, "New output"), "{now}");
    assert!(!shows(&now, "Old content"), "{now}");

    // A key that only the built file reads gets no sample session.
    bundle(&project, &guarded("Orders behind a login"))?;
    let locked = live.revision_after(rebuilt)?;
    let needed = live.execute(locked, "")?;
    let execution = &needed["execution"];
    assert_eq!(execution["status"], "execution-failed");
    assert_eq!(execution["result"], "static");
    matches(
        r"needs a session: the app read storage\.session",
        string(&execution["reason"]),
    )?;
    let evidence = &execution["evidence"];
    assert_eq!(evidence["needsSession"], json!(["storage.session"]));
    assert!(evidence.get("sessionStates").is_none(), "{evidence}");
    assert_eq!(execution["mocked"], false);
    for text in ["Orders behind a login", "sample-1"] {
        assert!(!shows(&needed, text), "{needed}");
    }
    // Once the source reads the key too, a request that names no state gets the sample.
    let orders = fs::read_to_string(&source)?;
    let reads = r#"export const signedIn = () => localStorage.getItem("session") !== null;"#;
    fs::write(&source, format!("{orders}\n{reads}\n"))?;
    let line = orders.split('\n').count() + 1;
    let guarded_source = live.revision_after(locked)?;
    bundle(&project, &guarded("Orders with a sample"))?;
    let mocked = live.execute(live.revision_after(guarded_source)?, "")?;
    // Both a new and a cached execution keep the origin of the sample.
    let is_sample = |reply: &Value| {
        let execution = &reply["execution"];
        assert_eq!(execution["status"], "executed", "{reply}");
        assert_eq!(execution["mocked"], true);
        assert_eq!(
            execution["evidence"]["sessionStates"],
            json!(["default@session"])
        );
        assert!(shows(reply, "Orders with a sample"), "{reply}");
        let [value] = array(&reply["model"]["mockValues"]) else {
            panic!("expected one sample: {}", reply["model"]["mockValues"]);
        };
        assert_eq!(value["expression"], "execution.storage.session");
        let origin = string(&value["provenance"]);
        assert!(
            origin.starts_with("mock: sample session, made by dui")
                && origin.ends_with(&format!("read at src/Orders.tsx:{line}")),
            "{origin}"
        );
    };
    is_sample(&mocked);
    assert_eq!(mocked["execution"]["origin"], "run");
    let (_reopened, api) = serve(c, programs, "live-home", run, &[])?;
    let reopened = Live(api);
    let cached = reopened.execute(reopened.revision_after(-1)?, "")?;
    is_sample(&cached);
    assert_eq!(cached["execution"]["origin"], "cache");
    programs.unused("live execution")
}

fn disabled(c: &Case, programs: &Programs, run: &str) -> Result {
    let home = "viewer-no-execute-home";
    let (_viewer, api) = serve(c, programs, home, run, &["--no-execute"])?;
    let reply = viewer::read(&(api + &execute(&[("revision", "0")])))?;
    let execution = &reply["execution"];
    assert_eq!(execution["status"], "disabled");
    assert_eq!(execution["result"], "static");
    assert_eq!(execution["reason"], "execution-disabled-by-no-execute");
    Ok(())
}

/// A route known only at runtime stays unresolved, with its place in the source.
fn runtime_route(c: &Case) -> Result {
    let project = c.dir.path().join("dynamic");
    fs::create_dir(&project)?;
    fs::write(
        project.join("App.tsx"),
        "import { Link, Route } from \"react-router\";\nexport function App(){return <><Route path={runtimePath} element={<App/>}/><Link to={runtimeTarget}>Open</Link></>}",
    )?;
    let report = offline(c, "dynamic-home", &["map", path(&project)])?;
    let discovery = &report["screenDiscovery"];
    assert_eq!(discovery["resolvedRelations"], 0);
    assert_eq!(array(&discovery["unresolvedRelations"]).len(), 1);
    let route = super::find(&discovery["diagnostics"], "code", "unresolved-route");
    assert_eq!(route["location"]["file"], "App.tsx");
    assert_eq!(route["location"]["line"], 2);
    Ok(())
}

/// The default Next.js map reads the source. It starts neither `next dev` nor a browser, even
/// when both programs are configured.
fn next_routes(c: &Case, programs: &Programs) -> Result {
    let app = c.dir.path().join("next-app");
    for (dir, name) in [
        ("", "Home"),
        ("pricing", "Pricing"),
        ("orders/[id]", "Order"),
    ] {
        let dir = app.join("app").join(dir);
        fs::create_dir_all(&dir)?;
        fs::write(
            dir.join("page.tsx"),
            format!("export default function {name}(){{return <main/>}}"),
        )?;
    }
    fs::write(
        app.join("package.json"),
        json!({"name":"next-app","private":true,"dependencies":{"next":"16.4.6"}}).to_string(),
    )?;
    let spy = path(&programs.spy);
    let env = [("DUI_CHROMIUM", spy), ("DUI_NEXT_BIN", spy)];
    let report = c.at("next-home", &env, &["map", path(&app)], 0)?.json()?;
    no_browser(&report);
    assert_eq!(array(&report["nextAppRoutes"]).len(), 3);
    assert!(array(&report["cells"]).len() >= 4, "{}", report["cells"]);
    planned(&report);
    programs.unused("the default Next.js map")
}

/// A host command is the app's own server, which only a capture may start.
fn command_host(c: &Case, programs: &Programs) -> Result {
    let app = c.dir.path().join("command-app");
    fs::create_dir(&app)?;
    let started = c.dir.path().join("command-started.log");
    fs::write(
        app.join("dui.json"),
        json!({
            "host": "command",
            "command": hosts::command(&["touch", path(&started)])?,
            "path": "/",
            "widths": [375],
        })
        .to_string(),
    )?;
    let env = [("DUI_CHROMIUM", programs.absent.as_str())];
    let report = c
        .at("command-home", &env, &["map", path(&app)], 0)?
        .json()?;
    no_browser(&report);
    let [cell] = array(&report["cells"]) else {
        return Err(format!("expected one cell: {}", report["cells"]).into());
    };
    assert_eq!(cell["path"], "/");
    assert_eq!(cell["status"], "unverified");
    assert_eq!(cell["reason"], "not-rendered");
    ensure!(!started.try_exists()?, "the default map started the host");
    Ok(())
}

/// Class components whose hash router selects a filter.
fn filters(c: &Case) -> Result {
    let project = c.dir.path().join("filters");
    fs::create_dir(&project)?;
    fs::write(
        project.join("Links.tsx"),
        include_str!("browserless/Links.tsx").trim_end(),
    )?;
    let source = include_str!("browserless/Filter.tsx").trim_end();
    let extract = |source: &str| -> Result<Value> {
        fs::write(project.join("App.tsx"), source)?;
        let args = ["map", path(&project), "--entry", "App.tsx"];
        Ok(offline(c, "filter-home", &args)?["screenDiscovery"].take())
    };
    let found = extract(source)?;
    assert_eq!(found["declared"], 2);
    assert_eq!(found["resolvedRelations"], 4);
    for (before, after) in [
        ("declare var Router;", "function Router(x){return x}"),
        ("routes.init(\"/one\");", ""),
        ("\"/two\": selectTwo", "\"/unknown\": selectTwo"),
        ("return <main>{menu}", "menu = null; return <main>{menu}"),
    ] {
        let edited = source.replacen(before, after, 1);
        assert_ne!(edited, source, "{before}");
        assert_eq!(extract(&edited)?["resolvedRelations"], 0, "{after}");
    }
    Ok(())
}

const ROUTES: [&str; 3] = ["/docs/", "/docs/guide.html", "/pricing.html?plan=team"];

fn site(c: &Case) -> Result<PathBuf> {
    let site = c.dir.path().join("site");
    fs::create_dir_all(site.join("docs"))?;
    fs::write(
        site.join("index.html"),
        include_str!("browserless/index.html").trim_end(),
    )?;
    for (file, title, body) in [
        (
            "docs/index.html",
            "Docs",
            r#"<a href="../">Home</a> <a href="guide.html">Guide</a>"#,
        ),
        ("docs/guide.html", "Guide", r#"<a href="/docs/">Back</a>"#),
        ("pricing.html", "Pricing", r#"<a href="/">Home</a>"#),
        ("from-script.html", "Only scripts reach this", ""),
    ] {
        fs::write(
            site.join(file),
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>{title}</title></head><body>{body}</body></html>"#
            ),
        )?;
    }
    Ok(site)
}
/// Map without a browser. Returns the report and the time in milliseconds.
fn map(c: &Case, programs: &Programs, home: &str, args: &[&str]) -> Result<(Value, u128)> {
    let mut all = vec!["map"];
    all.extend(args);
    let started = Instant::now();
    let reply = c.at(home, &[("DUI_CHROMIUM", &programs.absent)], &all, 0)?;
    let elapsed = started.elapsed().as_millis();
    matches("planned without a browser", &reply.stderr)?;
    Ok((reply.json()?, elapsed))
}
fn served(report: &Value) -> Result {
    no_browser(report);
    assert_eq!(
        sorted(array(&report["discoveredRoutes"]).iter().map(string)),
        ROUTES
    );
    planned(report);
    let cells = array(&report["cells"]);
    let coverage = &report["coverage"];
    for (key, count) in [
        ("planned", cells.len()),
        ("captured", 0),
        ("attempted", 0),
        ("capturedRenderable", 0),
        ("renderable", cells.len()),
    ] {
        assert_eq!(coverage[key], count, "{key}");
    }
    let mut paths = sorted(cells.iter().map(|cell| string(&cell["path"])));
    paths.dedup();
    assert_eq!(paths, ["/", ROUTES[0], ROUTES[1], ROUTES[2]]);
    let limits = array(&report["screenDiscovery"]["limitations"]);
    assert!(
        limits
            .iter()
            .any(|limit| string(limit).contains("only scripts add")),
        "{limits:?}"
    );
    let graph = model(report, "graph.json")?;
    let screens = array(&graph["nodes"]).iter();
    assert!(screens.filter(|node| node["kind"] == "screen").count() >= 4);
    assert!(array(&graph["edges"]).len() >= 4, "{}", graph["edges"]);
    Ok(())
}

/// The links of a build directory and of a running server, from their HTML.
fn served_html(c: &Case, programs: &Programs) -> Result<Value> {
    let site = site(c)?;
    let build = [path(&site), "--build-dir", path(&site)];
    let (report, build_ms) = map(c, programs, "home-build", &build)?;
    served(&report)?;
    let audit = c.invoke("home-build", &["audit", string(&report["output"])], 0)?;
    let cells = array(&report["cells"]).len();
    assert_eq!(audit["meetsGoal"], false);
    for (key, count) in [
        ("plannedCells", cells),
        ("capturedCells", 0),
        ("capturedRenderableCells", 0),
        ("notCapturedCells", cells),
        ("unverifiedCells", 0),
    ] {
        assert_eq!(audit["summary"][key], count, "{key}");
    }
    assert_eq!(audit["gaps"], json!([]));
    let missing = array(&audit["notCaptured"]);
    assert_eq!(missing.len(), cells);
    assert!(
        missing
            .iter()
            .all(|cell| cell["status"] == "not-captured" && cell["reason"] == "not-rendered"),
        "{missing:?}"
    );
    let (report, again_ms) = map(c, programs, "home-build", &build)?;
    served(&report)?;

    let origin = hosts::origin(move |request| {
        let route = request.path.split('?').next().unwrap_or("/");
        let mut file = route.trim_start_matches('/').to_owned();
        if route.ends_with('/') {
            file.push_str("index.html");
        }
        match fs::read_to_string(site.join(file)) {
            Ok(body) => hosts::Page::new(200, "text/html", body),
            Err(_) => hosts::Page::html(404, ""),
        }
    })?;
    let url = format!("{origin}/");
    let args = [path(c.dir.path()), "--url", &url];
    let (report, url_ms) = map(c, programs, "home-url", &args)?;
    served(&report)?;
    Ok(json!({"ok":true,"buildDirMs":build_ms,"buildDirAgainMs":again_ms,"urlMs":url_ms}))
}

/// A Rust application exits 4 with its own diagnostic, without Node or package.json (#431). A
/// web project beside a Cargo.toml still maps.
fn rust_projects(c: &Case) -> Result {
    for (project, surface) in [
        ("fixtures/gpui-kit", "gpui-desktop"),
        ("apps/desktop", "rust"),
    ] {
        let project = fixture(project)?;
        let args = ["map", path(&project)];
        let reply = c.at("rust-home", OFFLINE, &args, 4)?.json()?;
        assert_eq!(reply["status"], "unsupported");
        assert_eq!(reply["surface"], surface);
        assert_eq!(reply["manifest"], "Cargo.toml");
        let reason = string(&reply["reason"]);
        assert!(!reason.contains("package.json"), "{reason}");
        matches(r"Cargo\.toml|Rust", reason)?;
    }
    let project = c.dir.path().join("hybrid-rust-static");
    fs::create_dir(&project)?;
    fs::write(
        project.join("Cargo.toml"),
        "[package]\nname = \"hybrid-static\"\nversion = \"0.1.0\"\n",
    )?;
    fs::write(
        project.join("index.html"),
        "<!doctype html><html><body><h1>Web</h1></body></html>",
    )?;
    let report = offline(c, "hybrid-home", &["map", path(&project)])?;
    assert_eq!(report["screenDiscovery"]["kind"], "html-source");
    Ok(())
}

/// A TSX entry that only the project's metadata or its mount call names (#435).
fn declared_entry(c: &Case) -> Result {
    let source = fixture("fixtures/declared-entry")?;
    let bare = offline(c, "declared-bare", &["map", path(&source)])?;
    let args = ["map", path(&source), "--entry", "js/app.tsx"];
    let named = offline(c, "declared-explicit", &args)?;
    no_browser(&bare);
    for report in [&bare, &named] {
        assert_eq!(report["sourceEntry"], "js/app.tsx");
    }
    let discovery = &bare["screenDiscovery"];
    assert_eq!(discovery["kind"], "tsx-source");
    assert_eq!(discovery["declared"], 3);
    assert_eq!(discovery["resolvedRelations"], 9);
    for file in ["source-model.json", "graph.json"] {
        assert_eq!(output(&bare, file)?, output(&named, file)?, "{file}");
    }
    let graph = model(&bare, "graph.json")?;
    let crossing = edges(array(&graph["edges"]));
    let crossing = crossing.iter().filter(|(from, to)| from != to).count();
    assert_eq!(crossing, 6, "transitions between two screens");

    // Without package.json, only the mount call names the entry.
    let mounted = c.dir.path().join("declared-bootstrap-only");
    copy(&source, &mounted)?;
    for file in ["package.json", "package-lock.json"] {
        fs::remove_file(mounted.join(file))?;
    }
    let report = offline(c, "bootstrap-only-home", &["map", path(&mounted)])?;
    assert_eq!(report["sourceEntry"], "js/app.tsx");
    assert_eq!(
        output(&report, "source-model.json")?,
        output(&named, "source-model.json")?
    );

    // Two mount calls need a choice.
    let ambiguous = c.dir.path().join("declared-ambiguous");
    copy(&mounted, &ambiguous)?;
    fs::write(
        ambiguous.join("js/admin.tsx"),
        "import { createRoot } from \"react-dom/client\";\nexport function Admin(){return <main/>;}\ncreateRoot(document.body).render(<Admin/>);\n",
    )?;
    let args = ["map", path(&ambiguous)];
    let reply = c.at("ambiguous-home", OFFLINE, &args, 2)?.json()?;
    assert_eq!(reply["status"], "error");
    let candidates = ["js/admin.tsx", "js/app.tsx"];
    assert_eq!(reply["candidates"], json!(candidates));
    let reason = string(&reply["reason"]);
    for text in ["--entry", candidates[0], candidates[1]] {
        assert!(reason.contains(text), "missing {text}: {reason}");
    }

    // TSX files that nothing mounts do not take over an HTML project.
    let html = c.dir.path().join("html-unrelated-tsx");
    for (file, text) in [
        (
            "index.html",
            "<!doctype html><html><body><h1>Static Docs</h1></body></html>",
        ),
        (
            "docs/Snippet.tsx",
            "export function Snippet(){return <p>Unrelated</p>;}",
        ),
        (
            "js/app.test.tsx",
            "import { createRoot } from \"react-dom/client\";\ncreateRoot(document.body).render(<div/>);\n",
        ),
    ] {
        let file = html.join(file);
        fs::create_dir_all(file.parent().ok_or("missing directory")?)?;
        fs::write(file, text)?;
    }
    let report = offline(c, "unrelated-tsx-home", &["map", path(&html)])?;
    assert_eq!(report["screenDiscovery"]["kind"], "html-source");
    assert_eq!(report["sourceEntry"], "index.html");
    Ok(())
}

/// The static pages of an Electron renderer map without a browser. A capture stays explicit
/// (#433).
fn electron(c: &Case, programs: &Programs) -> Result {
    let app = c.dir.path().join("electron-static");
    let renderer = app.join("out/renderer");
    fs::create_dir_all(&renderer)?;
    for (file, html) in [
        ("index.html", include_str!("browserless/electron.html")),
        (
            "preferences.html",
            include_str!("browserless/preferences.html"),
        ),
    ] {
        fs::write(renderer.join(file), html.trim_end())?;
    }
    fs::write(
        app.join("dui.json"),
        json!({
            "host": "electron",
            "rendererRoot": "out/renderer",
            "widths": [1024, 1440],
            "routeSelector": "a[href]",
            "ipcMocks": {"getAppVersion":"45.0.0"},
        })
        .to_string(),
    )?;
    let (report, _) = map(c, programs, "home-electron", &[path(&app)])?;
    no_browser(&report);
    assert_eq!(report["discoveredRoutes"], json!(["/preferences.html"]));
    assert_eq!(report["coverage"]["planned"], 4);
    assert_eq!(report["coverage"]["captured"], 0);
    planned(&report);
    let limits = array(&report["screenDiscovery"]["limitations"]);
    assert!(
        limits.iter().any(|limit| string(limit)
            .to_lowercase()
            .contains("electron main process")),
        "{limits:?}"
    );
    let graph = read(Path::new(string(&report["output"])).join("graph.json"))?;
    assert_eq!(graph["sourceModel"], "source-model.json");
    let screens = array(&graph["nodes"]).iter();
    let screens = screens.filter(|node| node["kind"] == "screen");
    let [home, preferences] = ["route:/", "route:/preferences.html"];
    assert_eq!(
        sorted(screens.map(|node| string(&node["id"]))),
        [home, preferences]
    );
    let links = array(&graph["edges"]).iter();
    let links = links.filter(|edge| edge["kind"] == "linksTo");
    assert_eq!(
        sorted(edges(links)),
        [(home, preferences), (preferences, home)]
    );
    let env = [("DUI_CHROMIUM", programs.absent.as_str())];
    let args = ["map", path(&app), "--capture"];
    let reply: Reply = c.at("home-electron", &env, &args, 5)?;
    let reply = reply.json()?;
    assert_eq!(reply["status"], "unrenderable");
    assert_eq!(reply["surface"], "electron-desktop");
    assert_eq!(reply["reason"], "no-browser");
    Ok(())
}
