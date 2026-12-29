//! Capture plain HTML sites through the static, URL and command hosts.
use super::{
    BTreeSet, Case, Path, PathBuf, Result, Value, array, find, fs, hosts, json, mobile, path, read,
    sorted, string,
};

const PAGES: [(&str, &str); 4] = [
    ("index.html", include_str!("web/index.html")),
    ("more.html", include_str!("web/more.html")),
    ("pricing.html", include_str!("web/pricing.html")),
    ("about.html", include_str!("web/about.html")),
];

pub(super) fn check(c: &Case) -> Result<Value> {
    let mut summary = static_site(c)?;
    summary["urlVerified"] = url(c)?;
    summary["commandVerified"] = command(c)?;
    shared_header(c)?;
    summary["status"] = json!("ok");
    Ok(summary)
}

fn cell_nodes(cell: &Value) -> &[Value] {
    array(&cell["observation"]["renderTree"])
}

/// A multi-page site without a framework or bundler.
fn static_site(c: &Case) -> Result<Value> {
    for (name, html) in PAGES {
        fs::write(c.site.join(name), html.trim_end())?;
    }
    let manifest = c.manifest(json!({
        "host": "static",
        "widths": [375, 1280],
        "routeSelector": "a[href]",
        "discoverOverlays": true,
    }))?;
    let [first, second] = ["out-static-1", "out-static-2"].map(|name| c.dir.path().join(name));
    c.run(&["run", path(&c.site), path(&manifest), path(&first)])?;
    let report = read(first.join("report.json"))?;
    let verified = &report["coverage"]["verified"];
    // Five screens at two widths. A disclosure reveals /more.html and a native dialog is a
    // screen of its own.
    assert_eq!(*verified, 10);
    let cells = array(&report["cells"]);
    let routes: BTreeSet<_> = cells.iter().map(|cell| string(&cell["path"])).collect();
    for route in [
        "/",
        "/pricing.html",
        "/about.html",
        "/more.html",
        "/#overlay:create-item",
    ] {
        assert!(routes.contains(route), "missing {route}: {routes:?}");
    }
    for cell in cells {
        assert!(!cell_nodes(cell).is_empty(), "{cell}");
    }
    let pricing = find(&report["cells"], "path", "/pricing.html");
    let evidence = &pricing["observation"]["screenEvidence"];
    assert_eq!(
        *evidence,
        json!({
            "screenStatus": "unverified",
            "settled": true,
            "canonicalPath": "/pricing.html",
            "canonicalMatches": true,
            "requestedPath": "/pricing.html",
            "observedPath": "/pricing.html",
            "documentStatus": 200,
            "routeMatches": true,
            "heading": "Pricing Plans",
            "selector": "body",
            "selectorMatched": true,
            "selectorVisible": true,
            "selectorSource": "default",
        })
    );
    let selected = json!({"state":pricing["state"],"width":pricing["width"]}).to_string();
    let inspected = c.run(&["inspect", path(&first), &selected])?;
    assert_eq!(inspected["screenEvidence"], *evidence);
    let graph = read(first.join("graph.json"))?;
    let links = array(&graph["edges"])
        .iter()
        .filter(|edge| edge["kind"] == "linksTo")
        .count();
    assert!(links >= 2, "{links} links");

    // An edit invalidates the cache and appears as an element-level difference.
    fs::write(
        c.site.join("index.html"),
        PAGES[0]
            .1
            .trim_end()
            .replacen("Universal Home", "Universal Home v2", 1),
    )?;
    c.run(&["run", path(&c.site), path(&manifest), path(&second)])?;
    let diff = c.run(&["diff", path(&first), path(&second)])?;
    assert!(diff["summary"]["changed"].as_u64() >= Some(1), "{diff}");
    let changes = mobile::changes(&diff, "/")?;
    assert!(
        changes.iter().any(|change| change["tag"] == "h1"
            && change["beforeText"] == "Universal Home"
            && change["afterText"] == "Universal Home v2"),
        "{changes:?}"
    );
    Ok(json!({
        "staticVerified": verified,
        "staticLinks": links,
        "renderDiffChanges": changes.len(),
    }))
}

fn live_page(request: &hosts::Request) -> hosts::Page {
    hosts::Page::html(
        200,
        if request.path == "/docs" {
            "<html><body><h1>Live Docs</h1><a href='/'>Home</a></body></html>"
        } else {
            include_str!("web/live.html").trim_end()
        },
    )
}

/// Attach to a server that is already running and redirects itself after loading.
fn url(c: &Case) -> Result<Value> {
    let manifest = c.dir.path().join("url-dui.json");
    fs::write(
        &manifest,
        json!({
            "host": "url",
            "url": hosts::origin(live_page)?,
            "readySelector": "h1",
            "widths": [375],
            "routeSelector": "a[href]",
        })
        .to_string(),
    )?;
    let out = c.dir.path().join("out-url");
    c.run(&["run", path(c.dir.path()), path(&manifest), path(&out)])?;
    let report = read(out.join("report.json"))?;
    let entry = &find(&report["cells"], "path", "/")["observation"];
    assert_eq!(entry["redirectedTo"], "/dashboard");
    for (key, value) in [
        ("observedPath", json!("/dashboard")),
        ("routeMatches", json!(false)),
        ("screenStatus", json!("verified")),
        ("selectorSource", json!("project")),
        ("selectorMatched", json!(true)),
    ] {
        assert_eq!(entry["screenEvidence"][key], value, "{key}");
    }
    let graph = read(out.join("graph.json"))?;
    assert!(
        array(&graph["edges"])
            .iter()
            .any(|edge| edge["kind"] == "linksTo"
                && edge["source"] == "route:/"
                && edge["target"] == "route:/docs"),
        "the entry alias keeps its outbound links"
    );
    // The landing route was already seen through the entry.
    assert_eq!(array(&report["cells"]).len(), 2);
    let verified = &report["coverage"]["verified"];
    assert_eq!(*verified, 2);
    Ok(verified.clone())
}

pub(super) fn command_page(_request: &hosts::Request) -> hosts::Page {
    hosts::Page::html(
        200,
        "<html><body><h1>Command Server</h1><aside hidden></aside><p>Spawned on demand</p></body></html>",
    )
}

/// Start an arbitrary local server.
fn command(c: &Case) -> Result<Value> {
    let site = c.dir.path().join("cmd-site");
    fs::create_dir(&site)?;
    let manifest = site.join("dui.json");
    fs::write(
        &manifest,
        json!({
            "host": "command",
            "command": hosts::command(&["web"])?,
            "readySelector": "aside",
            "widths": [768],
        })
        .to_string(),
    )?;
    let out = c.dir.path().join("out-cmd");
    c.run(&["run", path(&site), path(&manifest), path(&out)])?;
    let report = read(out.join("report.json"))?;
    let hidden = &report["cells"][0]["observation"]["screenEvidence"];
    assert_eq!(hidden["selectorMatched"], true);
    assert_eq!(hidden["selectorVisible"], false);
    assert_eq!(hidden["screenStatus"], "unverified");
    let verified = &report["coverage"]["verified"];
    assert_eq!(*verified, 1);
    Ok(verified.clone())
}

/// The capture of the shared site. Its unverified screens may make dui exit with an error.
fn capture_shared(c: &Case, site: &Path, home: &str, out: &str, workers: u8) -> Result<Value> {
    let manifest = site.join("dui.json");
    fs::write(
        &manifest,
        json!({
            "host": "static",
            "widths": [375, 1280],
            "readySelector": "h1",
            "routeSelector": "a[href]",
            "discoverOverlays": true,
            "concurrency": workers,
        })
        .to_string(),
    )?;
    let [home, out]: [PathBuf; 2] = [home, out].map(|name| c.dir.path().join(name));
    c.execute(
        &[("HOME", path(&home))],
        &["run", path(site), path(&manifest), path(&out)],
    )?;
    read(out.join("report.json"))
}

/// A header trigger on every page is opened once per width, and parallel capture changes
/// nothing but time.
fn shared_header(c: &Case) -> Result {
    let site = c.dir.path().join("shared-header");
    fs::create_dir(&site)?;
    let pages = ["index", "a", "b", "c"];
    let links = pages.map(|page| format!(r#"<a href="/{page}.html">{page}</a>"#));
    for page in pages {
        fs::write(
            site.join(format!("{page}.html")),
            include_str!("web/shared.html")
                .trim_end()
                .replace("{links}", &links.join(" "))
                .replace("{page}", page),
        )?;
    }
    let single = capture_shared(c, &site, "home", "out-shared-header", 1)?;
    let is_overlay = |cell: &&Value| string(&cell["path"]).contains("#overlay:");
    let cells = array(&single["cells"]);
    let screens: Vec<_> = cells.iter().filter(|cell| !is_overlay(cell)).collect();
    assert_eq!(
        screens.len(),
        10,
        "/, index.html and three pages at two widths"
    );
    let probes: Vec<_> = screens
        .iter()
        .filter_map(|cell| cell["observation"]["overlays"].as_array())
        .flatten()
        .filter(|overlay| overlay["scope"] == "header")
        .collect();
    assert_eq!(probes.len(), screens.len());
    let opened = probes.iter().filter(|probe| probe["probe"] != "reused");
    assert_eq!(opened.count(), 2, "the header trigger opens once per width");
    for probe in probes {
        assert!(
            !matches!(probe["dismissal"], Value::Null | Value::Bool(false))
                && probe["dismissal"] != "",
            "a reused overlay keeps its dismissal: {probe}"
        );
    }
    let overlays = sorted(
        cells
            .iter()
            .filter(is_overlay)
            .map(|cell| string(&cell["path"])),
    );
    let count = |part: &str| overlays.iter().filter(|path| path.contains(part)).count();
    assert_eq!(count("#overlay:profile"), 2);
    assert_eq!(count("#overlay:create-"), 10);

    let parallel = capture_shared(c, &site, "home-parallel", "out-shared-parallel", 3)?;
    let fingerprint = |report: &Value| -> Vec<Value> {
        array(&report["cells"])
            .iter()
            .map(|cell| json!(["path", "width", "state", "status", "image"].map(|key| &cell[key])))
            .collect()
    };
    assert_eq!(fingerprint(&parallel), fingerprint(&single));
    for cell in array(&parallel["cells"])
        .iter()
        .filter(|cell| !is_overlay(cell))
    {
        for phase in [
            "navigateMs",
            "settleMs",
            "screenshotMs",
            "overlaysMs",
            "totalMs",
        ] {
            assert!(cell["timing"][phase].is_number(), "{phase}: {cell}");
        }
    }
    let timings = &parallel["timings"];
    for elapsed in [&timings["wallMs"], &timings["totals"]["totalMs"]] {
        assert!(elapsed.as_f64() > Some(0.0), "{timings}");
    }
    Ok(())
}
