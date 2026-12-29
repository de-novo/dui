//! Run the real CLI with a fresh home and project for each regression case.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

macro_rules! ensure {
    ($check:expr, $($message:tt)+) => {
        if !$check {
            return Err(format!($($message)+).into());
        }
    };
}

mod android;
mod audit;
mod branches;
mod compose;
mod design;
mod electron;
mod frameworks;
mod hosts;
mod html;
mod ios;
mod mobile;
/// The archive decoder of the showcase reads digests through this path.
mod files {
    pub(crate) fn is_digest(value: &str) -> bool {
        value.len() == 64
            && value
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }
}
#[path = "../showcase/overview.rs"]
mod overview;
mod reliability;
mod router;
mod rules;
mod swift;
mod terminal;
mod tsx;
mod vite7;
mod web;
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn read(path: impl AsRef<Path>) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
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
/// Run a build tool or a host program and return what it printed.
fn output(command: &mut Command) -> Result<String> {
    let out = command.output()?;
    ensure!(
        out.status.success(),
        "{command:?}: {}\n{}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(String::from_utf8(out.stdout)?)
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
}
impl Case {
    fn new(binary: PathBuf) -> Result<Self> {
        let dir = tempfile::tempdir()?;
        let site = dir.path().join("project");
        fs::create_dir(&site)?;
        Ok(Self { binary, dir, site })
    }
    /// Run dui with this case's home. `env` may replace it.
    fn execute(&self, env: Env, args: &[&str]) -> Result<Reply> {
        let out = Command::new(&self.binary)
            .args(args)
            .env("HOME", self.dir.path().join("home"))
            .envs(env.iter().copied())
            .output()?;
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
    fn invoke(&self, home: &str, args: &[&str], code: i32) -> Result<Value> {
        let home = self.dir.path().join(home);
        self.expect(&[("HOME", path(&home))], args, code)?.json()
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
        let template = env::current_dir()?.join("fixtures/toggle");
        copy(&template, &self.site)?;
        let modules = template.join("node_modules").canonicalize()?;
        link(&modules, &self.site.join("node_modules"))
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
    let verify_render = case == "tsx-model" && {
        let count = rest.len();
        rest.retain(|arg| arg != "--verify-render");
        rest.len() != count
    };
    let toolchain = (case == "web-frameworks")
        .then(|| {
            (!rest.is_empty())
                .then(|| rest.remove(0))
                .ok_or("pass the path to an installed Astro toolchain (see web-frameworks.yml)")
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
    let c = Case::new(binary.canonicalize()?)?;
    let result = match case {
        "android" => android::check(&c)?,
        "audit" => audit::check(&c)?,
        "box-model" => box_model(&c)?,
        "branch-diff" => branches::check(&c)?,
        "compose" => compose::check(&c)?,
        "design-audit" => design::check(&c)?,
        "electron" => electron::check(&c)?,
        "html-model" => html::check(&c)?,
        "ios" => ios::check(&c)?,
        "large-router" => router::check(&c)?,
        "p2-rules" => rules::check(&c)?,
        "query-params" => query(&c)?,
        "reliability" => reliability::check(&c)?,
        "settle" => settle(&c)?,
        "swift-map" => swift::check(&c)?,
        "tsx-model" => tsx::check(&c, verify_render)?,
        "tui" => terminal::check(&c)?,
        "universal-web" => web::check(&c)?,
        "vite7" => vite7::check(&c)?,
        "web-frameworks" => {
            frameworks::check(&c, Path::new(&toolchain.ok_or("missing Astro toolchain")?))?
        }
        _ => return Err(format!("unknown case {case:?}").into()),
    };
    println!("{result}");
    Ok(())
}
