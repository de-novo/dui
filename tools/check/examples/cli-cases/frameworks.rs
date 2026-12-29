//! Build one small app per framework and capture the screens its build links to.
use super::{
    Case, Command, Path, Result, Value, array, copy, env, fs, json, link, path, read, sorted,
    string,
};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const WIDTHS: [u32; 2] = [375, 1280];

fn screen<'a>(items: &'a Value, route: &str) -> Option<&'a Value> {
    array(items).iter().find(|screen| screen["route"] == route)
}

pub(super) fn check(c: &Case, astro: &Path) -> Result<Value> {
    let fixtures = env::current_dir()?.join("fixtures/web-frameworks");
    let astro = astro.canonicalize()?.join("node_modules");
    let root = c.dir.path();
    // SvelteKit's optional TypeScript peer stays apart from dui's own compiler.
    for file in ["package.json", "package-lock.json", "screen.css"] {
        fs::copy(fixtures.join(file), root.join(file))?;
    }
    build(
        Command::new("npm")
            .args(["ci", "--no-audit", "--no-fund"])
            .current_dir(root),
    )?;
    let modules = root.join("node_modules");
    link(
        &modules.join("@typescript/typescript6"),
        &modules.join("typescript"),
    )?;
    let mut results = Vec::new();
    for name in ["vue", "preact", "sveltekit", "astro"] {
        let app = root.join(name);
        copy(&fixtures.join(name), &app)?;
        fs::write(
            app.join("package.json"),
            json!({"name":name,"private":true,"type":"module"}).to_string(),
        )?;
        let (modules, builder) = if name == "astro" {
            (&astro, "astro")
        } else {
            (&modules, "vite")
        };
        link(modules, &app.join("node_modules"))?;
        build(
            Command::new(modules.join(".bin").join(builder))
                .arg("build")
                .env("ASTRO_TELEMETRY_DISABLED", "1")
                .current_dir(&app),
        )?;
        let dir = if name == "sveltekit" { "build" } else { "dist" };
        let report = map(c, &[path(&app), "--build-dir", dir, "--capture"])?;
        let pages = read(app.join("pages.json"))?;
        assert_eq!(
            report["snapshot"]["projectRoot"],
            path(&app.canonicalize()?)
        );
        captures(name, &report, array(&pages))?;
        if name == "vue" {
            vue(c, &map(c, &[path(&app)])?, array(&pages).len())?;
        }
        if let Some(evidence) = env::var_os("DUI_WEB_EVIDENCE") {
            copy(
                Path::new(string(&report["output"])),
                &Path::new(&evidence).join(name),
            )?;
        }
        let result = json!({
            "framework": name,
            "pages": array(&pages).len(),
            "captures": array(&report["cells"]).len(),
            "widths": WIDTHS,
        });
        println!("{result}");
        results.push(result["framework"].clone());
    }
    Ok(json!({"status":"ok","frameworks":results}))
}

/// Builds print their own progress and errors.
fn build(command: &mut Command) -> Result {
    let status = command.status()?;
    ensure!(status.success(), "{command:?}: {status}");
    Ok(())
}
fn map(c: &Case, args: &[&str]) -> Result<Value> {
    let mut command = vec!["map"];
    command.extend(args);
    c.run(&command)
}

fn captures(name: &str, report: &Value, pages: &[Value]) -> Result {
    let run = Path::new(string(&report["output"]));
    let graph = read(run.join("graph.json"))?;
    let sources = &report["screenDiscovery"]["sources"];
    assert_eq!(sources["/"]["kind"], "entry");
    let cells = array(&report["cells"]);
    assert_eq!(cells.len(), pages.len() * WIDTHS.len(), "{name}");
    let mut images = BTreeSet::new();
    for page in pages {
        let [route, next] = ["path", "next"].map(|key| string(&page[key]));
        let edge = array(&graph["edges"])
            .iter()
            .find(|edge| {
                edge["kind"] == "linksTo"
                    && edge["source"] == format!("route:{route}")
                    && edge["target"] == format!("route:{next}")
            })
            .ok_or_else(|| format!("{name}: missing {route} -> {next}"))?;
        assert_eq!(
            edge["observedWidths"],
            json!(WIDTHS),
            "{name}: {route} -> {next}"
        );
        if next != "/" {
            assert_eq!(sources[next]["kind"], "anchor", "{name} {next}");
            assert_eq!(sources[next]["from"], route, "{name} {next}");
        }
        for width in WIDTHS {
            let label = format!("{name} {route} at {width}px");
            let cell = cells
                .iter()
                .find(|cell| cell["path"] == route && cell["width"] == width)
                .ok_or_else(|| format!("missing {label}"))?;
            assert_eq!(cell["status"], "verified", "{label}");
            assert!(
                array(&cell["observation"]["renderTree"])
                    .iter()
                    .any(|node| node["tag"] == "h1" && node["text"] == page["heading"]),
                "{label}"
            );
            let png = fs::read(run.join(string(&cell["image"])))?;
            let (w, h) = super::png_size(&png)?;
            assert_eq!(w, width, "{label}");
            assert!(h > 0, "{label}");
            images.insert(Sha256::digest(&png).to_vec());
        }
    }
    assert_eq!(images.len(), cells.len(), "{name}: captures must differ");
    Ok(())
}

/// The Vue source map uses declared routes and leaves computed classes open.
fn vue(c: &Case, report: &Value, pages: usize) -> Result {
    assert_eq!(report["vueSourceModel"]["screens"], pages);
    let file = Path::new(string(&report["output"])).join("source-model.json");
    let model = read(&file)?;
    assert!(!array(&model["builtCssCascade"]["rules"]).is_empty());
    assert!(
        array(&model["files"])
            .iter()
            .any(|file| file["language"] == "css"
                && string(&file["path"]).starts_with("dist/assets/")),
        "missing built stylesheet provenance"
    );
    let component = |route: &str| {
        screen(&model["screens"], route)
            .and_then(|screen| screen["component"].as_str())
            .filter(|component| !component.is_empty())
            .ok_or_else(|| format!("missing component of {route}"))
    };
    component("/nights")?;
    assert!(
        screen(&model["screens"], "/nights/").is_none(),
        "a route name is not its declared path"
    );
    let expanded = c.dir.path().join("vue-expanded.json");
    c.expect(
        &[],
        &[
            "expand",
            path(&file),
            "--component",
            component("/")?,
            "--width",
            "1280",
            "--height",
            "900",
            "--out",
            path(&expanded),
        ],
        0,
    )?;
    let expanded = read(&expanded)?;
    let element = |tag: &str| {
        first_tag(&expanded, tag).ok_or_else(|| format!("missing expanded {tag} element"))
    };
    let main = element("main")?;
    let classes = &main["classEvidence"];
    assert_eq!(classes["closed"], true, "evaluable classes are closed");
    assert_eq!(
        sorted(
            array(&classes["classes"])
                .iter()
                .map(|entry| string(&entry["name"]))
        ),
        ["fixture-active", "fixture-padded", "fixture-shell"]
    );
    let probe = &element("output")?["classEvidence"];
    assert_eq!(probe["closed"], false, "a computed class stays open");
    assert!(
        probe["classes"].as_array().is_none_or(Vec::is_empty),
        "{probe}"
    );
    for (property, value) in [
        ("maxWidth", 30.0),
        ("paddingTop", 2.0),
        ("paddingStart", 1.5),
    ] {
        let found = array(&main["style"])
            .iter()
            .rfind(|declaration| declaration["property"] == property)
            .ok_or_else(|| format!("missing {property}"))?;
        let found = &found["value"];
        assert_eq!(found["kind"], "length", "{property}");
        assert_eq!(found["unit"], "rem", "{property}");
        assert_eq!(found["value"].as_f64(), Some(value), "{property}");
    }
    for declaration in array(&main["style"]) {
        assert_ne!(
            declaration["from"]["syntax"], "class",
            "a class name must not stand in for its stylesheet"
        );
    }
    Ok(())
}

/// The first element with this tag in document order.
fn first_tag<'a>(node: &'a Value, tag: &str) -> Option<&'a Value> {
    if node["tag"] == tag && node["kind"].as_str().is_some_and(|kind| !kind.is_empty()) {
        return Some(node);
    }
    match node {
        Value::Array(items) => items.iter().find_map(|item| first_tag(item, tag)),
        Value::Object(fields) => fields.values().find_map(|item| first_tag(item, tag)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => None,
    }
}
