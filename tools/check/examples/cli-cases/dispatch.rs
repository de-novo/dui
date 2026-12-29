//! The public walkthrough in `examples/dispatch`. Follow the site from its first page by
//! clicking its links and opening its dialogs, and compare what Chrome shows with the capture.
//! Then change a heading and compare the two captures in the CLI, the server and the viewer.
use super::{
    BTreeSet, Case, Duration, Path, Result, Value, array, copy, env, find, fs, hosts, json,
    page::{Page, VIEWPORTS},
    path, png_size, read, sorted, string, viewer,
};

const LINKS: &str = "Array.from(document.links).filter((a) => a.origin === location.origin)";
const TRIGGERS: &str = r#"Array.from(document.querySelectorAll('button[aria-haspopup="dialog"]'))"#;

/// Wait inside the page until an expression holds.
fn wait_for(page: &mut Page, condition: &str) -> Result {
    let message = json!(format!("timed out waiting for {condition}"));
    page.evaluate(&format!(
        "(async () => {{
          const start = performance.now();
          while (!({condition})) {{
            if (performance.now() - start > 10000) throw Error({message});
            await new Promise(requestAnimationFrame);
          }}
        }})()"
    ))
    .map(drop)
}
fn open(page: &mut Page, url: &str) -> Result {
    page.loaded(|page| page.navigate(url))
}
fn text(page: &mut Page, expression: &str) -> Result<String> {
    let value = page.evaluate(expression)?;
    let value = value
        .as_str()
        .ok_or_else(|| format!("{expression}: {value}"))?;
    Ok(value.to_owned())
}
fn count(page: &mut Page, list: &str) -> Result<u64> {
    let value = page.evaluate(&format!("{list}.length"))?;
    value
        .as_u64()
        .ok_or_else(|| format!("{list}: {value}").into())
}
/// The captured page has an element with this text.
fn shows(cell: &Value, text: &str, tag: Option<&str>) -> bool {
    array(&cell["observation"]["renderTree"])
        .iter()
        .any(|node| node["text"] == text && tag.is_none_or(|tag| node["tag"] == tag))
}

struct Archive<'a> {
    dir: &'a Path,
    cells: &'a [Value],
    graph: Value,
}
impl Archive<'_> {
    fn cell(&self, route: &str, width: &Value) -> Result<(&Value, Vec<u8>)> {
        let mut cells = self.cells.iter();
        let cell = cells.find(|cell| cell["path"] == route && cell["width"] == *width);
        let image = cell.and_then(|cell| Some((cell, cell["image"].as_str()?)));
        let (cell, image) = image.ok_or_else(|| format!("no capture of {route} at {width}"))?;
        let png = fs::read(self.dir.join(image))?;
        png_size(&png)?;
        Ok((cell, png))
    }
    fn screens(&self) -> impl Iterator<Item = &Value> {
        let nodes = array(&self.graph["nodes"]).iter();
        nodes.filter(|node| node["kind"] == "screen")
    }
    fn label(&self, id: &Value) -> Result<&str> {
        let mut screens = self.screens();
        let screen = screens.find(|screen| screen["id"] == *id);
        Ok(string(&screen.ok_or("an edge names no screen")?["label"]))
    }
    fn edges(&self, width: &Value) -> Vec<&Value> {
        array(&self.graph["edges"])
            .iter()
            .filter(|edge| {
                edge["kind"] == "linksTo" && array(&edge["observedWidths"]).contains(width)
            })
            .collect()
    }
}

/// The graph never supplies destinations, triggers or the expected contents of a dialog.
fn walk(page: &mut Page, origin: &str, archive: &Archive, width: &Value) -> Result<Value> {
    let pixels = u32::try_from(width.as_u64().ok_or("width")?)?;
    page.resize(pixels, 800)?;
    let edges = archive.edges(width);
    let mut routes = vec!["/".to_owned()];
    let mut connections = BTreeSet::new();
    let mut screens = BTreeSet::new();
    let mut dialogs = 0;
    let mut next = 0;
    while let Some(route) = routes.get(next).cloned() {
        next += 1;
        let url = format!("{origin}{route}");
        open(page, &url)?;
        screens.insert(route.clone());
        let heading = text(page, r#"document.querySelector("h1").textContent"#)?;
        let (cell, closed) = archive.cell(&route, width)?;
        assert!(shows(cell, &heading, Some("h1")), "{route}: {heading}");
        for link in 0..count(page, LINKS)? {
            let click = format!("void setTimeout(() => {LINKS}[{link}].click(), 0)");
            page.loaded(|page| page.evaluate(&click).map(drop))?;
            let target = text(page, "location.pathname + location.search")?;
            connections.insert((route.clone(), target.clone()));
            if !routes.contains(&target) {
                routes.push(target);
            }
            open(page, &url)?;
        }
        for trigger in 0..count(page, TRIGGERS)? {
            let click = format!(
                "(() => {{ const b = {TRIGGERS}[{trigger}]; b.click(); return b.innerText.trim(); }})()"
            );
            let label = text(page, &click)?;
            wait_for(page, r#"document.querySelector("dialog[open]")"#)?;
            let title = r#"document.querySelector("dialog[open] :is(h1,h2,h3)").textContent"#;
            let title = text(page, title)?;
            let mut found = Vec::new();
            for edge in &edges {
                if edge["action"]["label"] == label && archive.label(&edge["source"])? == route {
                    found.push(edge);
                }
            }
            assert_eq!(found.len(), 1, "{route}: captured dialogs of {label}");
            let target = archive.label(&found[0]["target"])?;
            let (overlay, opened) = archive.cell(target, width)?;
            assert!(shows(overlay, &title, None), "{target}: no {title}");
            assert!(opened != closed, "{label} changed no pixel");
            screens.insert(target.to_owned());
            connections.insert((route.clone(), target.to_owned()));
            dialogs += 1;
            open(page, &url)?;
        }
    }
    assert!(
        routes.len() > 1 && dialogs > 0,
        "no navigation or no dialog"
    );
    let archived = edges
        .iter()
        .map(|edge| {
            let end = |key: &str| archive.label(&edge[key]).map(str::to_owned);
            Ok((end("source")?, end("target")?))
        })
        .collect::<Result<BTreeSet<_>>>()?;
    assert_eq!(archived, connections);
    let labels: BTreeSet<_> = archive
        .screens()
        .map(|screen| string(&screen["label"]).to_owned())
        .collect();
    assert_eq!(labels, screens);
    Ok(
        json!({"width":width,"routes":routes.len(),"dialogs":dialogs,"connections":connections.len()}),
    )
}

/// Exactly the first page changed, at each of its widths, and only in its heading.
fn compared(diff: &Value, widths: &[u64], from: &str, to: &str) {
    let screens = array(&diff["screens"]).iter();
    let cells: Vec<_> = screens.flat_map(|screen| array(&screen["cells"])).collect();
    let changed = cells.iter().filter_map(|cell| cell["width"].as_u64());
    assert_eq!(sorted(changed), widths, "{diff}");
    for cell in cells {
        assert_eq!(cell["path"], "/");
        let changes = array(&cell["renderDiff"]["changes"]);
        let heading = changes.iter().any(|change| {
            change["tag"] == "h1" && change["beforeText"] == from && change["afterText"] == to
        });
        assert!(heading, "{changes:?}");
    }
}

/// The viewer opens the captured run and the compared pair, and lists the same changed cells.
fn viewed(c: &Case, archive: &Archive, runs: [&Value; 2], widths: &[u64]) -> Result {
    let mut command = c.command(&[], &["open", "--no-open"]);
    let (_server, url) = viewer::start(&mut command, Duration::from_secs(15))?;
    assert_eq!(viewer::shell(&url)?, "gpui");
    let listed = viewer::read(&format!("{url}/archive/runs.json"))?;
    let [before, after] = runs.map(|run| {
        let id = run["snapshot"]["id"].clone();
        string(&find(&listed, "version", id)["key"])
    });
    let size = (VIEWPORTS[0].0, VIEWPORTS[0].1);
    // A static site has no source model, so each card is painted or says why it cannot be.
    let screens = archive.screens().count();
    let opened = Page::map_until(
        &format!("{url}/?{}", viewer::query(&[("run", before)])),
        size,
        |state| state["cards"] == screens && state["visible"] == screens,
    )?;
    assert!(opened.images.is_empty(), "loaded {:?}", opened.images);
    assert_eq!(opened.state["activeProject"], before);
    let cards = ["painted", "unrenderable"].map(|key| opened.state[key].as_u64().unwrap_or(0));
    assert_eq!(cards.iter().sum::<u64>(), screens as u64, "{cards:?}");

    let pair = viewer::query(&[("before", before), ("after", after)]);
    let served = viewer::read(&format!("{url}/api/diff?{pair}"))?;
    let rows = array(&served["screens"]).iter();
    let rows: Vec<_> = rows
        .flat_map(|screen| array(&screen["cells"]))
        .map(|cell| (string(&cell["path"]), cell["width"].as_u64()))
        .collect();
    let expected: Vec<_> = widths.iter().map(|width| ("/", Some(*width))).collect();
    assert_eq!(sorted(rows), expected);
    // Without a painted card the viewer selects no screen, so its summary carries the result.
    let query = [("run", after), ("compare", before), ("view", "compare")];
    let compared = Page::map_until(
        &format!("{url}/?{}", viewer::query(&query)),
        size,
        |state| state["hasDiff"] == true && state["diffSummary"]["totalChanged"] == widths.len(),
    )?;
    assert!(compared.images.is_empty(), "loaded {:?}", compared.images);
    assert_eq!(compared.state["diffSummary"]["screensAffected"], 1);
    assert_eq!(compared.state["activeProject"], after);
    Ok(())
}

/// The native viewer paints an overview and a detail of the first capture.
fn native(c: &Case, before: &Value, cells: usize) -> Result {
    let default = env::current_dir()?.join("apps/desktop/target/debug/dui-desktop");
    let program = env::var("DUI_DESKTOP_BIN").ok().filter(|p| !p.is_empty());
    let program = program.unwrap_or(path(&default).to_owned());
    let home = c.home("home/.dui");
    let mut pictures = Vec::new();
    for view in ["overview", "detail"] {
        let file = c.home(&format!("{view}.png"));
        let mut args = vec!["desktop", "--home", &home];
        args.extend(["--run", string(&before["snapshot"]["id"])]);
        args.extend(["--view", view, "--screen", "/", "--snapshot-out", &file]);
        let env = [("DUI_DESKTOP_BIN", program.as_str())];
        let shown = c.expect(&env, &args, 0)?.json()?;
        assert_eq!(shown["ok"], true, "{shown}");
        assert_eq!(shown["summary"]["cells"], cells, "{shown}");
        let picture = fs::read(file)?;
        let (width, height) = png_size(&picture)?;
        assert_eq!(
            [&shown["pixelWidth"], &shown["pixelHeight"]],
            [width, height]
        );
        pictures.push(picture);
    }
    assert!(pictures[0] != pictures[1], "the selection changed no pixel");
    Ok(())
}

/// The recorded walkthrough decodes near its end.
fn video(page: &mut Page) -> Result<Value> {
    let file = env::current_dir()?.join("examples/recordings/dispatch.mp4");
    let clip = url::Url::from_file_path(file).map_err(|()| "expected an absolute path")?;
    open(page, clip.as_str())?;
    wait_for(page, r#"document.querySelector("video")?.readyState >= 2"#)?;
    let seconds = page.evaluate(
        r#"(async () => {
          const v = document.querySelector("video");
          v.pause();
          if (!(Number.isFinite(v.duration) && v.duration > 0 && v.videoWidth && v.videoHeight)) throw Error("Invalid walkthrough video");
          await new Promise((resolve) => { v.addEventListener("seeked", resolve, { once: true }); v.currentTime = v.duration * 0.9; });
          return v.duration;
        })()"#,
    )?;
    ensure!(seconds.is_number(), "video length {seconds}");
    Ok(seconds)
}

pub(super) fn check(c: &Case, desktop: bool) -> Result<Value> {
    copy(&env::current_dir()?.join("examples/dispatch"), &c.site)?;
    let capture = || c.run(&["map", path(&c.site), "--capture"]);
    let before = capture()?;
    let dir = Path::new(string(&before["output"]));
    let report = read(dir.join("report.json"))?;
    let cells = array(&report["cells"]);
    let archive = Archive {
        dir,
        cells,
        graph: read(dir.join("graph.json"))?,
    };
    let entry = find(&report["cells"], "path", "/");
    let heading = find(&entry["observation"]["renderTree"], "tag", "h1");
    let heading = string(&heading["text"]);

    let folder = c.site.clone();
    let origin = hosts::origin(move |request| {
        let file = request.path.split('?').next().unwrap_or_default();
        let file = match file.trim_start_matches('/') {
            "" => "index.html",
            file => file,
        };
        let kind = if file.ends_with(".css") {
            "text/css"
        } else {
            "text/html; charset=utf-8"
        };
        match fs::read_to_string(folder.join(file)) {
            Ok(body) if !file.contains(['/', '\\']) => hosts::Page::new(200, kind, body),
            _ => hosts::Page::html(404, ""),
        }
    })?;
    let mut page = Page::open()?;
    let widths: BTreeSet<_> = cells
        .iter()
        .filter_map(|cell| cell["width"].as_u64())
        .collect();
    let mut walked = Vec::new();
    for width in widths {
        walked.push(walk(&mut page, &origin, &archive, &json!(width))?);
    }
    assert!(!walked.is_empty(), "nothing was captured");

    let index = c.site.join("index.html");
    let html = fs::read_to_string(&index)?;
    let revised = format!("{heading} · revised");
    let old = format!("<h1>{heading}</h1>");
    assert!(html.contains(&old), "no {old} in the example");
    fs::write(
        &index,
        html.replacen(&old, &format!("<h1>{revised}</h1>"), 1),
    )?;
    let after = capture()?;
    let diff = c.run(&["diff", path(dir), string(&after["output"])])?;
    let first = cells.iter().filter(|cell| cell["path"] == "/");
    let widths = sorted(first.filter_map(|cell| cell["width"].as_u64()));
    compared(&diff, &widths, heading, &revised);
    if desktop {
        native(c, &before, cells.len() + array(&after["cells"]).len())?;
    }
    viewed(c, &archive, [&before, &after], &widths)?;
    let seconds = video(&mut page)?;
    Ok(json!({"ok":true,"walked":walked,"changedCells":widths.len(),"videoSeconds":seconds}))
}
