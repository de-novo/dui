//! An Astro page shows its document body and both disclosure states before and after a save that
//! changes only the source.
use super::{
    Case, Duration, Path, Result, Value, array, find, fs, json,
    page::{Page, VIEWPORTS},
    read,
    saves::{Picture, Screen, Served},
    tree,
};

const SOURCE: &str = include_str!("astro/index.astro");
const HEADING: &str = "Mingalaba";
const SAVED: &str = "Mingalaba mounted save marker";

fn archive(served: &Served) -> Result {
    let directory = Path::new(&served.archive);
    let state = fs::read_to_string(directory.join("astro-source-state.json"))?;
    ensure!(state.contains(HEADING), "the source state has no heading");
    let model = served.model()?;
    let graph = read(directory.join("graph.json"))?;
    for screen in array(&model["screens"]) {
        let same = |node: &Value| {
            node["kind"] == "screen"
                && node["id"] == screen["id"]
                && node["component"] == screen["component"]
        };
        assert!(
            array(&graph["nodes"]).iter().any(same),
            "no node for {screen}"
        );
    }
    assert!(
        model.to_string().contains("mounted cell"),
        "no table content"
    );
    find(&model["screens"], "id", "route:/");
    Ok(())
}

fn body(picture: &Picture, heading: &str) {
    let main = tree::first(&picture.root, "main");
    assert!(!main.is_null(), "missing main content");
    let text = |root: &Value, tag: &str| tree::text(tree::first(root, tag));
    assert_eq!(text(main, "h1").trim(), heading);
    assert_eq!(text(main, "td"), "mounted cell");
    assert_eq!(
        tree::spaced(&text(main, "p")),
        "Updated Friday at noon UTC, note2."
    );
    let all = tree::text(main);
    for wrong in ["[html]", "stale static-build content"] {
        assert!(!all.contains(wrong), "{wrong} in {all}");
    }
    let details = tree::tagged(main, "details");
    let states: Vec<_> = details
        .iter()
        .map(|item| json!([item["props"].get("open").is_some(), text(item, "summary")]))
        .collect();
    assert_eq!(states, [json!([false, "More"]), json!([true, "Note"])]);
    assert_eq!(text(details[0], "p"), "Initially concealed");
    assert_eq!(text(details[1], "blockquote"), "Initially shown");
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let source = c.site.join("src/pages/index.astro");
    fs::create_dir_all(c.site.join("src/pages"))?;
    fs::create_dir_all(c.site.join("dist"))?;
    fs::write(
        c.site.join("package.json"),
        json!({"dependencies":{"astro":"^7.0.0"}}).to_string(),
    )?;
    fs::write(&source, SOURCE)?;
    fs::write(
        c.site.join("dist/index.html"),
        include_str!("astro/index.html").trim_end(),
    )?;
    let served = Served::start(c)?;
    archive(&served)?;
    let mut page = Page::open()?;
    let mut revisions = [0; 2];
    for heading in [HEADING, SAVED] {
        if heading == SAVED {
            fs::write(&source, SOURCE.replacen(HEADING, SAVED, 1))?;
        }
        for ((width, height, name), last) in VIEWPORTS.into_iter().zip(&mut revisions) {
            let mut screen = Screen::open(&mut page, &served.url, "route:/", (width, height))?;
            let picture = screen.read(&mut page, heading, Duration::from_secs(10))?;
            let revision = picture.execution["modelRevision"].as_i64();
            let revision = revision.ok_or("missing model revision")?;
            if heading == SAVED {
                assert!(revision > *last, "{name}: {revision} after {last}");
            }
            *last = revision;
            body(&picture, heading);
            let boxes = tree::layout(c, &picture.model, width, height)?;
            let visible = tree::spaced(&tree::visible(&boxes));
            for text in [heading, "mounted cell", "Initially shown"] {
                assert!(visible.contains(text), "{name}: no {text} in {visible}");
            }
            assert!(
                !visible.contains("Initially concealed"),
                "{name}: {visible}"
            );
        }
    }
    Ok(json!({"ok":true,"documentBody":true,"sourceInvalidation":true}))
}
