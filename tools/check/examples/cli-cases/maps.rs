//! Open captured and source-only maps in the GPUI viewer. It paints its cards from the model.
use super::{
    Case, Duration, Path, Result, Value, array, env, fs, json, overview,
    page::{Page, VIEWPORTS},
    path, png_size, read, string,
    viewer::{self, Running},
};

/// Write pages that link to each other. `body` gets the number of the page and the links.
fn site(dir: &Path, pages: usize, body: impl Fn(usize, &str) -> String) -> Result {
    fs::create_dir_all(dir)?;
    let links: String = (0..pages)
        .map(|page| match page {
            0 => r#"<a href="/">Page 0</a> "#.to_owned(),
            page => format!(r#"<a href="/p{page}.html">Page {page}</a> "#),
        })
        .collect();
    for page in 0..pages {
        let name = match page {
            0 => "index.html".to_owned(),
            page => format!("p{page}.html"),
        };
        let html = format!(
            r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Page {page}</title></head>
<body>{}</body></html>"#,
            body(page, &links)
        );
        fs::write(dir.join(name), html)?;
    }
    Ok(())
}

/// Serve an archive. The key names its only run.
pub(super) fn serve(c: &Case, home: &str, archive: &str) -> Result<(Running, String, String)> {
    let mut command = c.command(&[("HOME", home)], &["open", "--no-open", archive]);
    let (server, url) = viewer::start(&mut command, Duration::from_secs(30))?;
    let runs = viewer::read(&format!("{url}/archive/runs.json"))?;
    assert_eq!(array(&runs).len(), 1, "{runs}");
    let key = string(&runs[0]["key"]).to_owned();
    Ok((server, url, key))
}

/// A site of 24 pages with dialogs, and a page of deeply nested elements.
pub(super) fn renders(c: &Case) -> Result<Value> {
    site(&c.site, 24, |page, links| {
        let dialog = r#"style="width:420px;height:220px""#;
        format!(
            r#"<header><button type="button" aria-haspopup="dialog" onclick="profile.showModal()">Profile</button></header>
<nav>{links}</nav>
<main><h1>Page {page}</h1><button type="button" aria-haspopup="dialog" onclick="create.showModal()">Create item {page}</button></main>
<dialog id="profile" aria-label="Profile" {dialog}><h2>Profile</h2></dialog>
<dialog id="create" aria-label="Create item {page}" {dialog}><h2>Create item {page}</h2></dialog>"#
        )
    })?;
    // Real pages nest this deep, and the viewer lays them out with one call inside another.
    let deep = c.dir.path().join("deep");
    site(&deep, 1, |_, _| {
        let (open, close) = (r#"<div style="display:flex">"#, "</div>");
        format!("{}deep{}", open.repeat(50), close.repeat(50))
    })?;
    let (site, deep) = (path(&c.site), path(&deep));
    let mut shown = Vec::new();
    for args in [
        &["map", site, "--build-dir", site, "--capture"][..],
        &["map", deep],
    ] {
        // The map only needs to exist, so unverified cells are accepted.
        let mapped = c.execute(&[], args)?;
        ensure!(matches!(mapped.code, Some(0 | 5)), "{}", mapped.stderr);
        let mapped = mapped.json()?;
        let (_server, url, _) = serve(c, &c.home("home"), string(&mapped["output"]))?;
        let state = Page::map(&url, (VIEWPORTS[0].0, VIEWPORTS[0].1), None)?.state;
        shown.push(json!({"cards":state["cards"],"visible":state["visible"]}));
    }
    Ok(json!({"ok":true,"maps":shown}))
}

/// `dui map --capture` writes a thumbnail beside each capture and lists it for the cards of the
/// map (#350). The viewer opens every card without loading a thumbnail or a capture.
pub(super) fn thumbnails(c: &Case) -> Result<Value> {
    site(&c.site, 16, |page, links| {
        let text = "<p>Orders, stock and prices for this page.</p>".repeat(8);
        format!("<nav>{links}</nav><main><h1>Page {page}</h1>{text}</main>")
    })?;
    c.manifest(json!({"widths":[1280]}))?;
    let site = path(&c.site);
    let report = c.run(&["map", site, "--build-dir", site, "--capture"])?;
    let archive = string(&report["output"]);
    let captured = array(&report["cells"]).iter();
    let images: Vec<_> = captured.filter_map(|cell| cell["image"].as_str()).collect();
    assert_eq!(report["thumbnails"]["made"], images.len());
    for image in images {
        let thumbnail = Path::new(archive).join(format!("thumb-{image}"));
        assert!(thumbnail.exists(), "{}", thumbnail.display());
    }
    let (_server, url, key) = serve(c, &c.home("home"), archive)?;
    assert_eq!(viewer::shell(&url)?, "gpui");
    let graph = viewer::read(&format!("{url}/archive/{key}/graph.json"))?;
    let mut listed = 0;
    for item in array(&graph["overview"]) {
        let Some(image) = item["image"].as_str() else {
            continue;
        };
        let thumbnail = format!("thumb-{image}");
        assert_eq!(item["thumbnail"], *thumbnail);
        let (kind, png) = viewer::file(&format!("{url}/archive/{key}/{thumbnail}"))?;
        assert_eq!(kind, "image/png", "{thumbnail}");
        assert!(png_size(&png)?.0 <= 200, "{thumbnail}");
        listed += 1;
    }
    assert!(listed > 0, "no card has a capture");
    let nodes = array(&graph["nodes"]).iter();
    let screens = nodes.filter(|node| node["kind"] == "screen").count();
    let page = format!("{url}/?{}", viewer::query(&[("run", &key)]));
    for (width, height, _) in VIEWPORTS {
        let images = Page::map(&page, (width, height), Some(screens))?.images;
        assert!(images.is_empty(), "the viewer loaded {images:?}");
    }
    Ok(json!({"ok":true,"thumbnails":listed,"cards":screens}))
}

/// A native map that was read from source shows every declared screen.
pub(super) fn native(c: &Case, archive: &Path) -> Result<Value> {
    let archive = archive.canonicalize()?;
    let decoded = overview::decode(&read(archive.join("graph.json"))?)?;
    let discovery = &decoded["screenDiscovery"];
    assert!(discovery.is_object(), "no source discovery metadata");
    // The archive belongs to the caller's home.
    let home = env::var("HOME")?;
    let (_server, url, key) = serve(c, &home, path(&archive))?;
    let query = viewer::query(&[("run", &key), ("uiLang", "en")]);
    let served = viewer::read(&format!("{url}/archive/graph.json?{query}"))?;
    let limitations = served["screenDiscovery"]["limitations"].as_array();
    assert_eq!(
        limitations.map_or(&[][..], Vec::as_slice),
        array(&discovery["limitations"])
    );
    let screens = array(&decoded["screens"]).len();
    for (width, height, _) in VIEWPORTS {
        Page::map(&format!("{url}/?{query}"), (width, height), Some(screens))?;
    }
    Ok(json!({"ok":true,"screens":screens}))
}
