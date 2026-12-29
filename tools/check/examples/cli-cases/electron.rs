//! Map an Electron renderer from its HTML, then capture it with preload mocks.
use super::{
    Case, Path, Result, Value, array, fs, hosts, json, mobile, path, read, sorted, string, tsx,
};

const NO_BROWSER: (&str, &str) = ("DUI_CHROMIUM", "/nonexistent/chromium");
const INDEX: &str = include_str!("electron/index.html");

pub(super) fn check(c: &Case) -> Result<Value> {
    let renderer = c.site.join("out/renderer");
    fs::create_dir_all(&renderer)?;
    let index = renderer.join("index.html");
    let write_index = |title: &str| fs::write(&index, INDEX.replace("{title}", title));
    write_index("Workspace Studio")?;
    fs::write(
        renderer.join("preferences.html"),
        include_str!("electron/preferences.html"),
    )?;
    let manifest = c.manifest(json!({
        "host": "electron",
        "rendererRoot": "out/renderer",
        "widths": [1024, 1440],
        "routeSelector": "a[href]",
        "ipcMocks": {"getAppVersion":"45.0.0"},
    }))?;
    let mut summary = browserless(c)?;
    negative_controls(c)?;

    let [first, second, missing] =
        ["out-1", "out-2", "out-missing"].map(|name| c.dir.path().join(name));
    c.run(&["run", path(&c.site), path(&manifest), path(&first)])?;
    let report = read(first.join("report.json"))?;
    assert_eq!(report["coverage"]["verified"], 4);
    let home = array(&report["cells"])
        .iter()
        .find(|cell| cell["path"] == "/" && cell["width"] == 1024)
        .ok_or("missing Electron home")?;
    let seen = &home["observation"];
    // The preload mock must resolve before the capture.
    assert!(string(&seen["text"]).contains("Electron 45.0.0"), "{seen}");
    assert!(array(&seen["renderTree"]).len() >= 2);

    write_index("Workspace Studio v2")?;
    c.run(&["run", path(&c.site), path(&manifest), path(&second)])?;
    let diff = c.run(&["diff", path(&first), path(&second)])?;
    let changed = &diff["summary"]["changed"];
    assert!(changed.as_u64() >= Some(2), "{diff}");
    let changes = mobile::changes(&diff, "/")?;
    assert!(
        changes.iter().any(|change| change["tag"] == "h1"
            && change["beforeText"] == "Workspace Studio"
            && change["afterText"] == "Workspace Studio v2"),
        "{changes:?}"
    );

    let binary = c.site.join("dui-bin.json");
    fs::write(
        &binary,
        json!({"host":"electron","mode":"binary","widths":[1024]}).to_string(),
    )?;
    let reason = mobile::unrenderable(
        c,
        &[("DUI_ELECTRON", "/nonexistent/electron")],
        &["run", path(&c.site), path(&binary), path(&missing)],
        "electron-desktop",
        "no-electron-binary",
    )?;
    summary["status"] = json!("ok");
    summary["verifiedCells"] = report["coverage"]["verified"].clone();
    summary["preloadResolved"] = json!(true);
    summary["diffChangedCells"] = changed.clone();
    summary["missingBinaryReason"] = reason;
    Ok(summary)
}

fn mentions(discovery: &Value, text: &str) {
    assert!(
        array(&discovery["limitations"])
            .iter()
            .any(|line| string(line).to_lowercase().contains(&text.to_lowercase())),
        "expected a limitation about {text}: {discovery}"
    );
}

/// The default map reads static renderer HTML and starts neither Chromium nor Electron (#433).
fn browserless(c: &Case) -> Result<Value> {
    let home = c.dir.path().join("home-browserless");
    let home = ("HOME", path(&home));
    let reply = c.expect(
        &[home, NO_BROWSER, ("DUI_ELECTRON", "/nonexistent/electron")],
        &["map", path(&c.site)],
        0,
    )?;
    assert!(
        reply
            .stderr
            .contains("2 screens, 4 planned without a browser"),
        "{}",
        reply.stderr
    );
    let report = reply.json()?;
    assert_eq!(report["surface"], "electron-desktop");
    assert_eq!(report.get("browser"), Some(&Value::Null));
    assert_eq!(report["sourceModel"], "source-model.json");
    assert_eq!(report["sourceEntry"], "out/renderer/index.html");
    assert_eq!(report["discoveredRoutes"], json!(["/preferences.html"]));
    let coverage = &report["coverage"];
    for (key, value) in [
        ("planned", 4),
        ("captured", 0),
        ("verified", 0),
        ("capturedRenderable", 0),
        ("renderable", 4),
        ("attempted", 0),
        ("unrenderable", 0),
    ] {
        assert_eq!(coverage[key], value, "{key}");
    }
    let cells = array(&report["cells"]);
    assert_eq!(cells.len(), 4);
    for cell in cells {
        assert_eq!(cell["status"], "unverified");
        assert_eq!(cell["reason"], "not-rendered");
        assert!(
            cell["image"].as_str().unwrap_or_default().is_empty(),
            "{cell}"
        );
    }
    let mut paths = sorted(cells.iter().map(|cell| string(&cell["path"])));
    paths.dedup();
    assert_eq!(paths, ["/", "/preferences.html"]);
    let discovery = &report["screenDiscovery"];
    assert_eq!(discovery["kind"], "html-source");
    assert_eq!(discovery["declared"], 2);
    assert_eq!(discovery["resolvedRelations"], 2);
    assert_eq!(discovery["unresolvedRelations"], json!([]));
    for text in ["Electron main process", "window.electronAPI", "script-only"] {
        mentions(discovery, text);
    }

    let run = string(&report["output"]);
    let graph = read(Path::new(run).join("graph.json"))?;
    assert_eq!(graph["sourceModel"], "source-model.json");
    assert_eq!(graph["screenDiscovery"]["kind"], "html-source");
    assert!(graph["screenDiscovery"]["limitations"].is_array());
    let screens = sorted(
        array(&graph["nodes"])
            .iter()
            .filter(|node| node["kind"] == "screen")
            .map(|node| [&node["id"], &node["component"], &node["location"]["file"]].map(string)),
    );
    assert_eq!(
        screens,
        [
            [
                "route:/",
                "out/renderer/index.html#document",
                "out/renderer/index.html"
            ],
            [
                "route:/preferences.html",
                "out/renderer/preferences.html#document",
                "out/renderer/preferences.html"
            ],
        ]
    );
    let links = sorted(
        array(&graph["edges"])
            .iter()
            .filter(|edge| edge["kind"] == "linksTo")
            .map(|edge| [string(&edge["source"]), string(&edge["target"])]),
    );
    assert_eq!(
        links,
        [
            ["route:/", "route:/preferences.html"],
            ["route:/preferences.html", "route:/"],
        ]
    );
    let model = fs::read_to_string(Path::new(run).join("source-model.json"))?;
    let mut models = tsx::Models::default();
    models.add("Electron source model", serde_json::from_str(&model)?);
    models.validate()?;
    assert!(
        !model.contains("Electron 45.0.0"),
        "the map must not invent IPC text"
    );

    // Planned cells are reported as not captured, not as gaps.
    let audit = c.expect(&[home, NO_BROWSER], &["audit", run], 0)?.json()?;
    assert_eq!(audit["meetsGoal"], false);
    for (key, value) in [
        ("plannedCells", 4),
        ("capturedCells", 0),
        ("capturedRenderableCells", 0),
        ("notCapturedCells", 4),
        ("unverifiedCells", 0),
    ] {
        assert_eq!(audit["summary"][key], value, "{key}");
    }
    assert_eq!(audit["gaps"], json!([]));

    let spy = hosts::install(c, "mock-spy")?;
    c.expect(
        &[
            home,
            ("DUI_CHROMIUM", path(&spy)),
            ("DUI_ELECTRON", path(&spy)),
        ],
        &["map", path(&c.site)],
        0,
    )?;
    assert!(
        !c.dir.path().join("spy.log").try_exists()?,
        "the default map must not invoke Chromium or Electron"
    );
    let reason = mobile::unrenderable(
        c,
        &[home, NO_BROWSER],
        &["map", path(&c.site), "--capture"],
        "electron-desktop",
        "no-browser",
    )?;
    Ok(json!({
        "browserlessScreens": screens.len(),
        "browserlessReciprocalLinks": links.len(),
        "browserlessPlannedCells": coverage["planned"],
        "captureMissingBrowserReason": reason,
    }))
}

/// Script-only links stay undiscovered, broken links stay unresolved, and the renderer command
/// never runs on a default map.
fn negative_controls(c: &Case) -> Result {
    let home = c.dir.path().join("home-browserless");
    let env = [("HOME", path(&home)), NO_BROWSER];
    let app = c.dir.path().join("electron-negative");
    let renderer = app.join("out/renderer");
    fs::create_dir_all(&renderer)?;
    for (name, html) in [
        ("index.html", include_str!("electron/negative.html")),
        (
            "preferences.html",
            r#"<!doctype html><html lang="en"><head><title>Prefs</title></head><body><a href="/">Home</a></body></html>"#,
        ),
        (
            "script-only.html",
            r#"<!doctype html><html lang="en"><head><title>Script Only</title></head><body><h1>Hidden</h1></body></html>"#,
        ),
    ] {
        fs::write(renderer.join(name), html)?;
    }
    fs::write(
        app.join("dui.json"),
        json!({"host":"electron","rendererRoot":"out/renderer","widths":[1024]}).to_string(),
    )?;
    let report = c.expect(&env, &["map", path(&app)], 0)?.json()?;
    assert_eq!(report["discoveredRoutes"], json!(["/preferences.html"]));
    let discovery = &report["screenDiscovery"];
    assert_eq!(discovery["declared"], 2);
    assert_eq!(discovery["resolvedRelations"], 2);
    assert_eq!(array(&discovery["unresolvedRelations"]).len(), 1);

    let app = c.dir.path().join("electron-command");
    fs::create_dir(&app)?;
    let marker = c.dir.path().join("electron-command-ran.log");
    fs::write(
        app.join("dui.json"),
        json!({
            "host": "electron",
            "rendererCommand": hosts::command(&["touch", path(&marker)])?,
            "widths": [1024],
        })
        .to_string(),
    )?;
    let report = c.expect(&env, &["map", path(&app)], 0)?.json()?;
    assert_eq!(report["surface"], "electron-desktop");
    assert!(
        !marker.try_exists()?,
        "the default map must not start rendererCommand"
    );
    mentions(&report["screenDiscovery"], "renderer command");
    Ok(())
}
