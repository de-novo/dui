//! Exercise the capture cache using two worktrees of a temporary fixture repository.
use super::{
    Case, Command, Instant, Path, PathBuf, Result, Value, array, env, fs, json, path, string,
};

fn fixture(dir: &Path) -> Result {
    fn copy(src: &Path, dst: &Path) -> Result {
        fs::create_dir_all(dst)?;
        for item in fs::read_dir(src)? {
            let item = item?;
            let name = item.file_name();
            if name == "dist" || name == "node_modules" {
                continue;
            }
            let out = dst.join(name);
            if item.file_type()?.is_dir() {
                copy(&item.path(), &out)?;
            } else {
                fs::copy(item.path(), out)?;
            }
        }
        Ok(())
    }
    copy(Path::new("fixtures/toggle"), dir)?;
    modules(dir)
}
fn modules(dir: &Path) -> Result {
    let source = Path::new("fixtures/toggle/node_modules").canonicalize()?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(source, dir.join("node_modules"))?;
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(source, dir.join("node_modules"))?;
    Ok(())
}
fn worktrees(c: &Case) -> Result<(PathBuf, PathBuf)> {
    let repo = c.dir.path().join("repo");
    let other = c.dir.path().join("repo-wt2");
    fixture(&repo)?;
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["config", "user.name", "Test"],
        &["config", "user.email", "test@example.com"],
        &[
            "add",
            "dui.json",
            "hooks.ts",
            "index.html",
            "main.tsx",
            "package.json",
            "tsconfig.json",
        ],
        &["commit", "-s", "-q", "-m", "initial"],
        &["worktree", "add", "-q", "-b", "branch-two", path(&other)],
    ] {
        let status = Command::new("git").current_dir(&repo).args(args).status()?;
        if !status.success() {
            return Err(format!("git {args:?} {status}").into());
        }
    }
    modules(&other)?;
    Ok((repo, other))
}
fn normalized(report: &Value) -> Vec<Value> {
    array(&report["cells"])
        .iter()
        .map(|cell| {
            let mut item = json!({});
            for field in [
                "scenario", "path", "state", "width", "status", "reason", "image",
            ] {
                item[field] = cell[field].clone();
            }
            if let Some(e) = cell["observation"].get("screenEvidence") {
                item["screenEvidence"] = e.clone();
            }
            item
        })
        .collect()
}
#[cfg(unix)]
fn disk(dirs: &[&Path]) -> Result<Value> {
    use std::{collections::BTreeMap, os::unix::fs::MetadataExt};
    let mut unique = BTreeMap::new();
    let mut files = 0;
    let mut logical = 0;
    for dir in dirs {
        if !dir.try_exists()? {
            continue;
        }
        for file in fs::read_dir(dir)? {
            let file = file?;
            let name = file.file_name();
            let name = name.to_string_lossy();
            if !name.ends_with(".png") || name.starts_with("thumb-") {
                continue;
            }
            let meta = fs::metadata(file.path())?;
            files += 1;
            logical += meta.len();
            unique.insert((meta.dev(), meta.ino()), meta.len());
        }
    }
    let bytes = unique.values().sum::<u64>();
    assert!(
        bytes < logical,
        "expected hard-linked PNGs: {bytes}/{logical}"
    );
    Ok(
        json!({"logicalFiles":files,"logicalBytes":logical,"uniqueInodes":unique.len(),"uniqueBytes":bytes}),
    )
}
#[cfg(not(unix))]
fn disk(_: &[&Path]) -> Result<Value> {
    Err("device and inode checks require Unix".into())
}
fn counts(report: &Value, rendered: usize, hits: usize) {
    assert_eq!(report["cache"]["rendered"], rendered, "{}", report["cache"]);
    assert_eq!(report["cache"]["hits"], hits);
    assert_eq!(array(&report["cells"]).len(), rendered + hits);
}
fn miss(cell: &Value, reason: &str) {
    let cache = &cell["cache"];
    assert_eq!(cache["result"], "miss", "{cache}");
    assert!(
        array(&cache["changed"]).iter().any(|k| k == reason),
        "{reason}: {cache}"
    );
}
fn capture(c: &Case, dir: &Path, extra: &[(&str, &str)], force: bool) -> Result<(Value, f64)> {
    let manifest = dir.join("dui.json");
    let mut args = vec!["run"];
    if force {
        args.push("--force");
    }
    args.extend([path(dir), path(&manifest)]);
    let start = Instant::now();
    let result = c.run(&env::current_dir()?, &args, 0, extra, None)?;
    Ok((result, start.elapsed().as_secs_f64() * 1000.0))
}
fn selective(c: &Case) -> Result {
    let dir = c.dir.path().join("multi");
    fixture(&dir)?;
    let component = |name: &str, title: &str| {
        fs::write(
            dir.join(format!("{name}.tsx")),
            format!(
                r#"import {{ SharedBadge }} from "./SharedBadge";
export function {name}() {{ return <main data-testid="{}"><h1>{title}</h1><SharedBadge /></main>; }}
"#,
                name.to_lowercase()
            ),
        )
    };
    let badge = |version: u8| {
        fs::write(
            dir.join("SharedBadge.tsx"),
            format!(
                r#"export function SharedBadge() {{ return <span data-testid="badge">v{version}</span>; }}
"#
            ),
        )
    };
    badge(1)?;
    for name in ["Catalog", "Settings"] {
        component(name, name)?;
    }
    fs::write(
        dir.join("main.tsx"),
        r#"import { createRoot } from "react-dom/client";
import { Catalog } from "./Catalog";
import { Settings } from "./Settings";
function App() {
  return window.location.pathname === "/settings" ? <Settings /> : <Catalog />;
}
createRoot(document.getElementById("app")!).render(<App />);
"#,
    )?;
    fs::write(dir.join("dui.json"),json!({"tsconfig":"tsconfig.json","path":"/catalog","sourceFile":"Catalog.tsx","widths":[375],"readySelector":"[data-testid=catalog]","scenarios":[{"path":"/settings","sourceFile":"Settings.tsx","readySelector":"[data-testid=settings]"}]}).to_string())?;
    let run = || capture(c, &dir, &[], false).map(|r| r.0);
    counts(&run()?, 2, 0);
    component("Catalog", "Catalog Updated")?;
    let edited = run()?;
    counts(&edited, 1, 1);
    let cell = |route: &str| {
        array(&edited["cells"])
            .iter()
            .find(|v| v["path"] == route)
            .expect("route")
    };
    miss(cell("/catalog"), "source-files");
    assert_eq!(cell("/settings")["cache"]["result"], "hit");
    badge(2)?;
    let shared = run()?;
    counts(&shared, 2, 0);
    for cell in array(&shared["cells"]) {
        miss(cell, "source-files");
    }
    Ok(())
}
fn prune(c: &Case, blobs: &Path) -> Result<Value> {
    let orphan = blobs.join(format!("{}.png", "0".repeat(64)));
    fs::write(&orphan, b"orphan-blob-data")?;
    let run = |name: &str| c.run(&env::current_dir()?, &[name], 0, &[], None);
    let pruned = run("prune")?;
    assert!(pruned["removedBlobs"].as_u64().is_some_and(|n| n >= 1));
    assert!(!orphan.try_exists()?);
    let history = run("history")?;
    let snapshots = array(&history["snapshots"]);
    assert!(snapshots.len() >= 6);
    for snap in snapshots {
        let dir = Path::new(string(&snap["output"]));
        assert!(dir.join("graph.json").is_file());
        let report: Value = serde_json::from_slice(&fs::read(dir.join("report.json"))?)?;
        for cell in array(&report["cells"]) {
            if let Some(image) = cell["image"].as_str().filter(|s| !s.is_empty()) {
                assert!(dir.join(image).is_file(), "{image}");
            }
        }
    }
    Ok(pruned)
}
pub(super) fn check(c: &Case) -> Result {
    let (repo, other) = worktrees(c)?;
    let (cold, cold_ms) = capture(c, &repo, &[], false)?;
    counts(&cold, 18, 0);
    assert_eq!(cold["coverage"]["verified"], 18);
    let (warm, warm_ms) = capture(c, &repo, &[], false)?;
    counts(&warm, 0, 18);
    assert_eq!(normalized(&warm), normalized(&cold));
    assert_eq!(warm["coverage"], cold["coverage"]);
    assert!(
        array(&warm["cells"])
            .iter()
            .all(|cell| cell["cache"]["result"] == "hit")
    );
    let (second, _) = capture(c, &other, &[], false)?;
    counts(&second, 0, 18);
    let blobs = c.home.join(".dui/blobs");
    let usage = disk(&[
        &blobs,
        Path::new(string(&cold["output"])),
        Path::new(string(&second["output"])),
    ])?;
    let main = repo.join("main.tsx");
    let source = fs::read_to_string(&main)?;
    fs::write(
        &main,
        source.replacen("<h1>Catalog</h1>", "<h1>Store</h1>", 1),
    )?;
    for (reason, extra) in [
        ("source-files", &[][..]),
        (
            "renderer-environment",
            &[("DUI_CACHE_RENDERER", "Chrome/999.0.0")],
        ),
        ("dui-version", &[("DUI_CACHE_VERSION", "9.9.9")]),
        ("forced", &[]),
    ] {
        let force = reason == "forced";
        let (report, _) = capture(c, &repo, extra, force)?;
        counts(&report, 18, 0);
        if force {
            assert_eq!(report["cache"]["forced"], true);
        }
        for cell in array(&report["cells"]) {
            miss(cell, reason);
        }
        if reason == "source-files" {
            fs::write(&main, &source)?;
        }
    }
    selective(c)?;
    let pruned = prune(c, &blobs)?;
    println!(
        "{}",
        json!({"fixture":"fixtures/toggle","coldMs":cold_ms.round() as u64,"warmMs":warm_ms.round() as u64,
        "speedup":(100.0*cold_ms/warm_ms.max(1.0)).round()/100.0,"coldRendered":cold["cache"]["rendered"],
        "warmRendered":warm["cache"]["rendered"],"twoWorktreesDisk":usage,"pruned":pruned})
    );
    Ok(())
}
