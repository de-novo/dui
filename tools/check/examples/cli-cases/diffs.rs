//! Compare two captures of one project over the CLI, MCP and the viewer server (#11).
use super::{
    Case, Duration, Path, Result, Value, array, fs, hosts, json, path, read, string, viewer,
};
use sha2::{Digest, Sha256};

const MAIN: &str = r#"import { createRoot } from "react-dom/client";
import { Catalog } from "./Catalog";
import { Settings } from "./Settings";
function App() {
  return window.location.pathname === "/settings" ? <Settings /> : <Catalog />;
}
createRoot(document.getElementById("app")!).render(<App />);
"#;
const BADGE: &str =
    "export function SharedBadge() { return <span data-testid=\"badge\">v1</span>; }\n";

/// A screen that shows the shared component.
fn screen(name: &str, id: &str, style: &str, heading: &str) -> String {
    format!(
        "import {{ SharedBadge }} from \"./SharedBadge\";
export function {name}() {{ return <main data-testid=\"{id}\" style={{{{ padding: \"24px\"{style} }}}}><h1>{heading}</h1><SharedBadge /></main>; }}\n"
    )
}

/// What the server and the CLI must agree on for each changed cell.
fn cells(diff: &Value) -> Vec<Value> {
    let of = |screen: &Value| -> Vec<Value> {
        array(&screen["cells"])
            .iter()
            .map(|cell| {
                json!([
                    screen["path"],
                    cell["kind"],
                    cell["state"],
                    cell["width"],
                    cell["changedFiles"]
                ])
            })
            .collect()
    };
    array(&diff["screens"]).iter().flat_map(of).collect()
}

pub(super) fn check(c: &Case) -> Result<Value> {
    c.toggle()?;
    for (file, text) in [
        ("main.tsx", MAIN.to_owned()),
        ("SharedBadge.tsx", BADGE.to_owned()),
        ("Catalog.tsx", screen("Catalog", "catalog", "", "Catalog")),
        (
            "Settings.tsx",
            screen("Settings", "settings", "", "Settings"),
        ),
    ] {
        fs::write(c.site.join(file), text)?;
    }
    let manifest = c.manifest(json!({
        "tsconfig": "tsconfig.json",
        "path": "/catalog",
        "sourceFile": "Catalog.tsx",
        "widths": [375],
        "readySelector": "[data-testid=catalog]",
        "scenarios": [{
            "path": "/settings",
            "sourceFile": "Settings.tsx",
            "readySelector": "[data-testid=settings]",
        }],
    }))?;
    let capture = || -> Result<String> {
        let report = c.run(&["run", path(&c.site), path(&manifest)])?;
        Ok(string(&report["output"]).to_owned())
    };
    let [first, second] = [capture()?, capture()?];
    let same = c.run(&["diff", &first, &second])?;
    assert_eq!(
        same,
        hosts::mcp(c, "diff", json!({"before":first,"after":second}))?
    );
    assert_eq!(same["summary"]["totalChanged"], 0);
    assert_eq!(same["summary"]["unchanged"], 2);
    assert_eq!(same["screens"], json!([]));

    let dark = r##", background: "#111", color: "#fff""##;
    let edited = screen("Catalog", "catalog", dark, "Catalog Updated");
    fs::write(c.site.join("Catalog.tsx"), edited)?;
    let third = capture()?;
    let overlays = c.home("overlays");
    let changed = c.run(&["diff", &first, &third, "--overlay-dir", &overlays])?;
    let input = json!({"before":first,"after":third,"overlayDir":overlays});
    assert_eq!(changed, hosts::mcp(c, "diff", input)?);
    for (key, count) in [("totalChanged", 1), ("changed", 1), ("unchanged", 1)] {
        assert_eq!(changed["summary"][key], count, "{key}");
    }
    assert_eq!(array(&changed["screens"]).len(), 1);
    assert_eq!(changed["screens"][0]["path"], "/catalog");
    let cell = &changed["screens"][0]["cells"][0];
    assert_eq!(cell["kind"], "changed");
    assert_eq!(cell["changedFiles"], json!(["Catalog.tsx"]));
    let pixels = &cell["pixelDiff"];
    assert!(pixels["diffPixels"].as_u64() > Some(0), "{pixels}");
    assert!(pixels["changedBounds"].is_object(), "{pixels}");
    let overlay = string(&pixels["overlayImage"]);
    super::png_size(&fs::read(Path::new(&overlays).join(overlay))?)?;

    let status = status_change(c, &first)?;
    served(c, [&first, &second, &third], &same, &changed, overlay)?;
    Ok(
        json!({"ok":true,"same":same["summary"],"changed":changed["summary"],"pixelDiff":pixels,"statusChange":status}),
    )
}

/// A cell that can no longer be rendered shows its new status and no pixel comparison.
fn status_change(c: &Case, before: &str) -> Result<Value> {
    let mut report = read(Path::new(before).join("report.json"))?;
    let cell = &mut report["cells"][0];
    cell["status"] = json!("unrenderable");
    cell["reason"] = json!("no-render-env");
    cell["image"] = Value::Null;
    let broken = c.dir.path().join("broken-run");
    fs::create_dir(&broken)?;
    fs::write(broken.join("report.json"), report.to_string())?;
    let diff = c.run(&["diff", before, path(&broken)])?;
    assert_eq!(diff["summary"]["totalChanged"], 1);
    let cell = &diff["screens"][0]["cells"][0];
    assert!(cell.get("pixelDiff").is_none(), "{cell}");
    let change = &cell["statusChange"];
    for (key, value) in [
        ("from", "verified"),
        ("to", "unrenderable"),
        ("toReason", "no-render-env"),
    ] {
        assert_eq!(change[key], value, "{change}");
    }
    Ok(change.clone())
}

fn served(c: &Case, runs: [&str; 3], same: &Value, changed: &Value, overlay: &str) -> Result {
    let mut args = vec!["open", "--no-open"];
    args.extend(runs);
    let (_server, url) = viewer::start(&mut c.command(&[], &args), Duration::from_secs(30))?;
    let listed = viewer::read(&format!("{url}/archive/runs.json"))?;
    assert_eq!(array(&listed).len(), 3);
    let mut keys = Vec::new();
    for run in runs {
        let folder = fs::canonicalize(run)?;
        let key = format!("{:x}", Sha256::digest(path(&folder)));
        super::find(&listed, "key", key.as_str());
        keys.push(key);
    }
    let pair = |after: usize| viewer::query(&[("before", &keys[0]), ("after", &keys[after])]);
    let diff = |after| viewer::read(&format!("{url}/api/diff?{}", pair(after)));
    let reply = diff(1)?;
    assert_eq!(reply["summary"], same["summary"]);
    assert_eq!(reply["screens"], same["screens"]);
    let reply = diff(2)?;
    assert_eq!(reply["summary"], changed["summary"]);
    assert_eq!(cells(&reply), cells(changed));
    let image = format!("{url}/api/diff/overlay?{}&file={overlay}", pair(2));
    assert_eq!(viewer::content_type(&image)?, "image/png");
    Ok(())
}
