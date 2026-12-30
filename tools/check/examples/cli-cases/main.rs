//! Run the real CLI with a fresh home and project for each regression case.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    env,
    ffi::OsString,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

macro_rules! ensure {
    ($check:expr, $($message:tt)+) => {
        if !$check {
            return Err(format!($($message)+).into());
        }
    };
}

mod android;
mod astro;
mod audit;
mod auth;
mod branches;
mod browserless;
#[path = "../showcase/chrome.rs"]
#[expect(
    dead_code,
    reason = "the showcase also reads page events and opens pages without a GPU"
)]
mod chrome;
mod comments;
mod components;
mod compose;
mod design;
mod desktop;
mod diffs;
mod dispatch;
mod electron;
mod embedded;
mod frameworks;
mod hosts;
mod html;
mod interact;
mod ios;
#[path = "../../src/json_schema/mod.rs"]
mod json_schema;
mod links;
mod locales;
mod map_url;
mod maps;
mod mobile;
mod mocks;
mod native;
mod next;
/// The archive decoder of the showcase reads digests through this path.
mod files {
    pub(crate) fn is_digest(value: &str) -> bool {
        value.len() == 64
            && value
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }
}
mod overlays;
#[path = "../showcase/overview.rs"]
mod overview;
mod page;
mod plans;
mod previews;
mod primitives;
mod quickstart;
mod real_api;
mod reliability;
mod reload;
mod responsive;
mod rest;
mod router;
mod rules;
mod saves;
mod shadow;
mod source_inputs;
mod swift;
mod terminal;
mod transitions;
mod tree;
mod tsx;
mod viewer;
mod vite7;
mod web;
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn read(path: impl AsRef<Path>) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
/// Check a value against one of the schemas in this repository.
fn follows(schema: &str, name: &str, value: &Value) -> Result {
    let schema = json_schema::Schema::new(read(schema)?, true)?;
    let problems = schema.problems("", value)?;
    ensure!(problems.is_empty(), "{name}: {}", problems.join(", "));
    Ok(())
}
fn array(value: &Value) -> &[Value] {
    value.as_array().expect("expected JSON array")
}
fn string(value: &Value) -> &str {
    value.as_str().expect("expected JSON string")
}
fn path(value: &Path) -> &str {
    value.to_str().expect("UTF-8 fixture path")
}

/// The first entry whose field has this value.
fn find<'a>(items: &'a Value, key: &str, value: impl Into<Value>) -> &'a Value {
    let value = value.into();
    array(items)
        .iter()
        .find(|item| item[key] == value)
        .unwrap_or_else(|| panic!("no entry with {key} {value} in {items}"))
}
fn sorted<T: Ord>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut items: Vec<_> = items.into_iter().collect();
    items.sort();
    items
}
fn link(target: &Path, name: &Path) -> Result {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, name)?;
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(target, name)?;
    Ok(())
}
/// Let a program clean up before it is killed.
fn stop(child: &mut Child) -> Result {
    #[cfg(unix)]
    {
        use rustix::process::{Pid, Signal, kill_process};
        if child.try_wait()?.is_none() {
            let _ = kill_process(Pid::from_child(child), Signal::TERM);
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while child.try_wait()?.is_none() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
    }
    let _ = child.kill();
    child.wait()?;
    Ok(())
}
/// Collect what a program prints. A program that is still running at the limit is an error.
fn finish(command: &mut Command, limit: Option<Duration>) -> Result<Output> {
    let Some(limit) = limit else {
        return Ok(command.output()?);
    };
    fn collect(
        mut pipe: impl Read + Send + 'static,
    ) -> thread::JoinHandle<std::io::Result<Vec<u8>>> {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            pipe.read_to_end(&mut bytes).map(|_| bytes)
        })
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = collect(child.stdout.take().ok_or("missing output pipe")?);
    let stderr = collect(child.stderr.take().ok_or("missing error pipe")?);
    let deadline = Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            stop(&mut child)?;
            return Err(format!("{command:?} did not finish in {limit:?}").into());
        }
        thread::sleep(Duration::from_millis(10));
    };
    let read = |pipe: thread::JoinHandle<_>| pipe.join().map_err(|_| "cannot read program output");
    Ok(Output {
        status,
        stdout: read(stdout)??,
        stderr: read(stderr)??,
    })
}
/// Run a build tool or a host program and return what it printed.
fn output(command: &mut Command) -> Result<String> {
    output_within(command, None)
}
fn output_within(command: &mut Command, limit: Option<Duration>) -> Result<String> {
    let out = finish(command, limit)?;
    ensure!(
        out.status.success(),
        "{command:?}: {}\n{}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(String::from_utf8(out.stdout)?)
}
/// Run a program whose output belongs in this program's log.
fn show(command: &mut Command) -> Result {
    let status = command.status()?;
    ensure!(status.success(), "{command:?}: {status}");
    Ok(())
}
/// Width and height from the header of a PNG.
fn png_size(bytes: &[u8]) -> Result<(u32, u32)> {
    let info = png::Decoder::new(std::io::Cursor::new(bytes)).read_info()?;
    Ok((info.info().width, info.info().height))
}

type Env<'a> = &'a [(&'a str, &'a str)];
struct Reply {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}
impl Reply {
    fn json(&self) -> Result<Value> {
        Ok(serde_json::from_str(&self.stdout)
            .map_err(|e| format!("{e}: {}\n{}", self.stdout, self.stderr))?)
    }
}

struct Case {
    binary: PathBuf,
    dir: tempfile::TempDir,
    site: PathBuf,
    /// How long one dui command may take.
    limit: Option<Duration>,
}
impl Case {
    fn new(binary: PathBuf) -> Result<Self> {
        let dir = tempfile::tempdir()?;
        let site = dir.path().join("project");
        fs::create_dir(&site)?;
        Ok(Self {
            binary,
            dir,
            site,
            limit: None,
        })
    }
    fn home(&self, name: &str) -> String {
        path(&self.dir.path().join(name)).to_owned()
    }
    /// dui with this case's home. `env` may replace it.
    fn command(&self, env: Env, args: &[&str]) -> Command {
        let mut command = Command::new(&self.binary);
        command
            .args(args)
            .env("HOME", self.home("home"))
            .envs(env.iter().copied());
        command
    }
    fn execute(&self, env: Env, args: &[&str]) -> Result<Reply> {
        let out = finish(&mut self.command(env, args), self.limit)?;
        Ok(Reply {
            code: out.status.code(),
            stdout: String::from_utf8(out.stdout)?,
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
    fn expect(&self, env: Env, args: &[&str], code: i32) -> Result<Reply> {
        let reply = self.execute(env, args)?;
        ensure!(
            reply.code == Some(code),
            "{args:?}: expected {code}, got {:?}\n{}\n{}",
            reply.code,
            reply.stdout,
            reply.stderr
        );
        Ok(reply)
    }
    /// Run dui in a home of its own.
    fn at(&self, home: &str, env: Env, args: &[&str], code: i32) -> Result<Reply> {
        let home = self.home(home);
        let mut all = vec![("HOME", home.as_str())];
        all.extend(env);
        self.expect(&all, args, code)
    }
    fn invoke(&self, home: &str, args: &[&str], code: i32) -> Result<Value> {
        self.at(home, &[], args, code)?.json()
    }
    fn run(&self, args: &[&str]) -> Result<Value> {
        self.invoke("home", args, 0)
    }
    fn manifest(&self, data: Value) -> Result<PathBuf> {
        let file = self.site.join("dui.json");
        fs::write(&file, data.to_string())?;
        Ok(file)
    }
    fn toggle(&self) -> Result<()> {
        self.app("toggle", "project").map(drop)
    }
    /// Copy a fixture and share its installed packages.
    fn app(&self, fixture: &str, name: &str) -> Result<PathBuf> {
        let template = env::current_dir()?.join("fixtures").join(fixture);
        let app = self.dir.path().join(name);
        copy(&template, &app)?;
        let modules = template.join("node_modules").canonicalize()?;
        link(&modules, &app.join("node_modules"))?;
        Ok(app)
    }
}
fn copy(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for item in fs::read_dir(src)? {
        let item = item?;
        let name = item.file_name();
        if name == "node_modules" || name == "dist" {
            continue;
        }
        let dest = dst.join(name);
        if item.file_type()?.is_dir() {
            copy(&item.path(), &dest)?;
        } else {
            fs::copy(item.path(), dest)?;
        }
    }
    Ok(())
}
fn box_model(c: &Case) -> Result<Value> {
    fs::write(c.site.join("index.html"), include_str!("box.html"))?;
    let manifest = c.manifest(json!({"host":"static","widths":[375]}))?;
    let mut result = Value::Null;
    for dir in ["out-1", "out-2"] {
        let out = c.dir.path().join(dir);
        c.run(&["run", path(&c.site), path(&manifest), path(&out)])?;
        let report = read(out.join("report.json"))?;
        assert_eq!(report["coverage"]["verified"], 1);
        let nodes = array(&report["cells"][0]["observation"]["renderTree"]);
        let node = |id: &str| {
            nodes
                .iter()
                .find(|n| n["id"] == id)
                .expect("missing captured node")
        };
        let card = node("[data-testid=pricing-card]");
        let cta = node("#cta");
        for (target, key, [top, right, bottom, left]) in [
            (card, "margin", [16, 8, 20, 8]),
            (card, "padding", [16, 20, 16, 20]),
            (card, "border", [2; 4]),
            (cta, "padding", [10, 16, 10, 16]),
        ] {
            assert_eq!(
                target["boxModel"][key],
                json!({"top":top,"right":right,"bottom":bottom,"left":left}),
                "{dir} {key}"
            );
        }
        let model = &card["boxModel"];
        assert_eq!(model["borderRadius"], "10px");
        assert_eq!(model["gap"], "12px");
        assert_eq!(card["attributes"]["data-testid"], "pricing-card");
        assert_eq!(cta["parentId"], card["id"]);
        assert_eq!(cta["attributes"]["aria-label"], "Upgrade now");
        assert_eq!(cta["attributes"]["type"], "button");
        let summary = json!({"status":"ok","nodesCollected":nodes.len(),"cardMargin":model["margin"],"cardPadding":model["padding"],"cardGap":model["gap"],"ctaParentId":cta["parentId"],"cachePreservedBoxModel":true});
        if result.is_null() {
            result = summary
        } else {
            assert_eq!(result, summary)
        }
    }
    Ok(result)
}
fn settle(c: &Case) -> Result<Value> {
    let mut result = json!({"ok":true});
    let pages = [
        (
            "delayed",
            r#"setTimeout(() => { document.getElementById("list").innerHTML = "<li>Loaded order</li>"; }, 250);"#,
            "Loaded order",
        ),
        (
            "polling",
            r#"(function poll() { setTimeout(poll, 400); })(); document.getElementById("list").innerHTML = "<li>Static order</li>";"#,
            "Static order",
        ),
    ];
    for (name, script, _) in pages {
        fs::write(
            c.site.join(format!("{name}.html")),
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>{name}.html</title></head>
<body><main><h1>Orders</h1><ul id="list"></ul></main><script>{script}</script></body></html>"#
            ),
        )?;
    }
    for (name, _, expected) in pages {
        let manifest=c.manifest(json!({"host":"static","path":format!("/{name}.html"),"widths":[800],"readySelector":"main h1"}))?;
        let report = c.invoke(name, &["run", path(&c.site), path(&manifest)], 0)?;
        let cell = &report["cells"][0];
        let obs = &cell["observation"];
        assert!(string(&obs["text"]).contains(expected), "{obs}");
        assert_eq!(obs["settled"], true);
        let elapsed = cell["timing"]["settleMs"].as_u64().expect("settleMs");
        if name == "delayed" {
            assert!(obs.get("pendingTimers").is_none())
        } else {
            assert!(elapsed < 1000, "polling held capture for {elapsed} ms")
        }
        result[format!("{name}SettleMs")] = json!(elapsed);
    }
    Ok(result)
}
fn query(c: &Case) -> Result<Value> {
    c.toggle()?;
    fs::write(c.site.join("main.tsx"), include_str!("query.tsx"))?;
    let manifest=c.manifest(json!({"tsconfig":"tsconfig.json","path":"/","widths":[375],"readySelector":"[data-testid=query-screen]"}))?;
    let invoke = |op: &str| c.run(&[op, path(&c.site), path(&manifest)]);
    let scan = invoke("scan")?;
    let labels: BTreeSet<_> = array(&scan["facts"])
        .iter()
        .filter(|f| f["kind"] == "searchParam")
        .map(|f| string(&f["label"]))
        .collect();
    for label in ["tab", "compact"] {
        assert!(labels.contains(label), "{labels:?}")
    }
    let report = invoke("run")?;
    assert!(Path::new(string(&report["output"])).exists());
    let cells = array(&report["cells"]);
    let paths: BTreeSet<_> = cells.iter().map(|c| string(&c["path"])).collect();
    for route in ["/", "/?tab=details", "/?tab=billing", "/?compact=1"] {
        assert!(paths.contains(route), "{paths:?}")
    }
    for cell in cells {
        assert_eq!(cell["status"], "verified", "{cell}")
    }
    let normalized = &cells.iter().find(|c| c["path"] == "/").expect("root")["normalizedQuery"];
    assert_eq!(normalized["view"], "default");
    let images: BTreeSet<_> = cells
        .iter()
        .filter_map(|c| c["image"].as_str())
        .filter(|i| !i.is_empty())
        .collect();
    assert!(images.len() >= 4, "{images:?}");
    Ok(
        json!({"ok":true,"searchParams":labels,"capturedPaths":paths,"distinctImages":images.len(),"normalizedQuery":normalized}),
    )
}
fn main() -> Result<()> {
    let program = env::current_exe()?;
    match program.file_stem().and_then(|name| name.to_str()) {
        Some("check-text") => return design::plugin(),
        Some(name) if name.starts_with("mock-") => return hosts::device(name),
        _ => {}
    }
    let mut args = env::args_os().skip(1);
    let case = args.next().ok_or("expected case name")?;
    let case = case.to_str().ok_or("expected UTF-8 case name")?;
    if case == "host" {
        return hosts::application(&args.collect::<Vec<_>>());
    }
    let mut rest: Vec<OsString> = args.collect();
    if case == "project-hot-reload" {
        println!("{}", reload::project(&rest)?);
        return Ok(());
    }
    if case == "quickstart" {
        println!("{}", quickstart::check(&rest)?);
        return Ok(());
    }
    let mut option = |of: &str, name: &str| {
        let count = rest.len();
        rest.retain(|arg| case != of || arg != name);
        rest.len() != count
    };
    let verify_render = option("tsx-model", "--verify-render");
    let desktop = option("dispatch", "--desktop");
    let no_browser = option("native-map", "--no-browser");
    let projects: Vec<_> = if case == "native-map" {
        rest.drain(..rest.len().min(3)).collect()
    } else {
        Vec::new()
    };
    let folder = ["component-capture", "web-frameworks", "native-map-viewer"]
        .contains(&case)
        .then(|| {
            (!rest.is_empty())
                .then(|| rest.remove(0))
                .ok_or("pass an installed Astro toolchain (see web-frameworks.yml), an archive or a new output directory")
        })
        .transpose()?;
    let binary = rest
        .into_iter()
        .next()
        .or_else(|| env::var_os("DUI_BIN"))
        .map(PathBuf::from)
        .unwrap_or(
            program
                .parent()
                .and_then(Path::parent)
                .ok_or("expected Cargo example path")?
                .join(format!("dui{}", env::consts::EXE_SUFFIX)),
        );
    let mut c = Case::new(binary.canonicalize()?)?;
    c.limit = match case {
        "component-capture" | "compose" => Some(Duration::from_secs(90)),
        "dispatch" | "map-mocks" => Some(Duration::from_secs(120)),
        "viewer-at-rest" => Some(Duration::from_secs(35)),
        // The first Xcode build of the fixture is slow.
        "swift-map" => Some(Duration::from_secs(30 * 60)),
        _ => None,
    };
    let result = match case {
        "android" => android::check(&c)?,
        "astro-hot-reload" => astro::check(&c)?,
        "audit" => audit::check(&c)?,
        "auth-pr-diff" => auth::check(&c)?,
        "box-model" => box_model(&c)?,
        "branch-diff" => branches::check(&c)?,
        "browserless-map" => browserless::check(&c)?,
        "comments" => comments::check(&c)?,
        "component-capture" => {
            components::capture(&c, Path::new(&folder.ok_or("missing output directory")?))?
        }
        "component-preview" => components::check(&c)?,
        "compose" => compose::check(&c)?,
        "design-audit" => design::check(&c)?,
        "desktop-search" => desktop::search(&c)?,
        "diff" => diffs::check(&c)?,
        "dispatch" => dispatch::check(&c, desktop)?,
        "electron" => electron::check(&c)?,
        "fact-overlays" => overlays::check(&c)?,
        "factory-defaults" => saves::check(&c, &saves::Factory)?,
        "field-shape" => saves::check(&c, &saves::Fields)?,
        "hot-reload" => reload::check(&c)?,
        "html-model" => html::check(&c)?,
        "i18n" => locales::check(&c)?,
        "ios" => ios::check(&c)?,
        "jsx-locals" => saves::check(&c, &saves::Locals)?,
        "large-router" => router::check(&c)?,
        "m1-gates" => plans::check(&c)?,
        "map-mocks" => mocks::check(&c)?,
        "map-thumbnails" => maps::thumbnails(&c)?,
        "map-url" => map_url::check(&c)?,
        "native-map" => native::check(&c, &projects, !no_browser)?,
        // The archive belongs to the caller's home.
        "native-map-viewer" => {
            let archive = folder.ok_or("missing archive")?;
            maps::native(&c, &env::var("HOME")?, Path::new(&archive))?
        }
        "p2-rules" => rules::check(&c)?,
        "query-params" => query(&c)?,
        "radix-nextjs" => next::check(&c)?,
        "real-api" => real_api::check(&c)?,
        "reliability" => reliability::check(&c)?,
        "responsive-preview" => responsive::check(&c)?,
        "settle" => settle(&c)?,
        "shadow-host-boundaries" => shadow::check(&c)?,
        "source-preview-map" => previews::check(&c)?,
        "source-inputs" => source_inputs::check(&c)?,
        "state-attributes" => saves::check(&c, &saves::Attributes)?,
        "svg-card-geometry" => saves::check(&c, &saves::Icon)?,
        "swift-map" => swift::check(&c)?,
        "transitions" => transitions::check(&c)?,
        "tsx-model" => tsx::check(&c, verify_render)?,
        "tui" => terminal::check(&c)?,
        "ui-sdk-primitives" => primitives::check(&c)?,
        "universal-web" => web::check(&c)?,
        "vite7" => vite7::check(&c)?,
        "viewer" => embedded::check(&c)?,
        "viewer-at-rest" => rest::check(&c)?,
        "viewer-links" => links::check(&c)?,
        "viewer-observed-link" => links::check_observed(&c)?,
        "viewer-parameter-link" => links::check_parameter(&c)?,
        "viewer-renders" => maps::renders(&c)?,
        "web-frameworks" => {
            frameworks::check(&c, Path::new(&folder.ok_or("missing Astro toolchain")?))?
        }
        _ => return Err(format!("unknown case {case:?}").into()),
    };
    println!("{result}");
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_limit_ends_a_program_and_keeps_the_output_of_a_finished_one() {
        let shell = |script: &str| {
            let mut command = Command::new("sh");
            command.args(["-c", script]);
            command
        };
        let started = Instant::now();
        let limit = Some(Duration::from_millis(200));
        let error = finish(&mut shell("exec sleep 30"), limit).expect_err("limit");
        assert!(error.to_string().contains("did not finish"), "{error}");
        assert!(started.elapsed() < Duration::from_secs(5));
        // More than a pipe holds.
        let limit = Some(Duration::from_secs(30));
        let long = output_within(&mut shell("head -c 300000 /dev/zero"), limit);
        assert_eq!(long.expect("output").len(), 300_000);
        assert!(output_within(&mut shell("exit 3"), limit).is_err());
    }
}
