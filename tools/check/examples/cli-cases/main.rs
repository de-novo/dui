//! Run the real CLI with a fresh home and project for each regression case.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};
mod audit;
mod design;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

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
    fn invoke(&self, home: &str, args: &[&str], code: i32) -> Result<Value> {
        let output = Command::new(&self.binary)
            .args(args)
            .env("HOME", self.dir.path().join(home))
            .output()?;
        if output.status.code() != Some(code) {
            return Err(format!(
                "{args:?}: expected {code}, got {}\n{}\n{}",
                output.status,
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            )
            .into());
        }
        Ok(serde_json::from_slice(&output.stdout)?)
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
        #[cfg(unix)]
        std::os::unix::fs::symlink(modules, self.site.join("node_modules"))?;
        #[cfg(windows)]
        std::os::windows::fs::symlink_dir(modules, self.site.join("node_modules"))?;
        Ok(())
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
    if env::current_exe()?
        .file_stem()
        .is_some_and(|n| n == "check-text")
    {
        return design::plugin();
    }
    let mut args = env::args_os().skip(1);
    let case = args.next().ok_or("expected case name")?;
    let binary = args
        .next()
        .or_else(|| env::var_os("DUI_BIN"))
        .map(PathBuf::from)
        .unwrap_or(
            env::current_exe()?
                .parent()
                .and_then(Path::parent)
                .ok_or("expected Cargo example path")?
                .join(format!("dui{}", env::consts::EXE_SUFFIX)),
        );
    let c = Case::new(binary.canonicalize()?)?;
    let result = match case.to_str() {
        Some("audit") => audit::check(&c)?,
        Some("box-model") => box_model(&c)?,
        Some("settle") => settle(&c)?,
        Some("query-params") => query(&c)?,
        Some("design-audit") => design::check(&c)?,
        _ => return Err(format!("unknown case {case:?}").into()),
    };
    println!("{result}");
    Ok(())
}
