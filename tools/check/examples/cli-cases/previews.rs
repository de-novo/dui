//! Preview native components from source on the map: their cards, a stale, missing or
//! unsupported source, a renamed component and a recorded picture. Needs Swift 6 and Kotlin 2.
use super::{
    BTreeSet, Case, Duration, Path, Result, Value, array, fs, json,
    page::{Page, VIEWPORTS},
    path, png_size, read, string,
    viewer::{self, Running},
};

fn nodes(archive: &str) -> Result<Value> {
    Ok(read(Path::new(archive).join("graph.json"))?["nodes"].take())
}
fn statuses(nodes: &Value) -> Vec<&str> {
    let nodes = array(nodes).iter();
    nodes
        .map(|node| string(&node["sourcePreview"]["status"]))
        .collect()
}

/// A viewer of one archive, started in a folder.
struct Viewer {
    _running: Running,
    url: String,
    graph: String,
}
impl Viewer {
    fn start(c: &Case, archive: &str, folder: &Path) -> Result<Self> {
        let mut command = c.command(&[], &["open", "--no-open", archive]);
        let limit = Duration::from_secs(15);
        let (running, url) = viewer::start(command.current_dir(folder), limit)?;
        let runs = viewer::read(&format!("{url}/archive/runs.json"))?;
        let query = viewer::query(&[("run", string(&runs[0]["key"]))]);
        Ok(Self {
            _running: running,
            graph: format!("{url}/archive/graph.json?{query}"),
            url,
        })
    }
    fn nodes(&self) -> Result<Value> {
        Ok(viewer::read(&self.graph)?["nodes"].take())
    }
    /// The server lists these cards and the map shows them. Returns a picture of the phone.
    fn shows(&self, nodes: &Value) -> Result<Vec<u8>> {
        let served = self.nodes()?;
        assert_eq!(array(&served).len(), array(nodes).len());
        for (served, node) in array(&served).iter().zip(array(nodes)) {
            for key in ["/id", "/nativeSource/source", "/sourcePreview/status"] {
                assert_eq!(served.pointer(key), node.pointer(key), "{key}");
            }
        }
        let page = format!("{}/?uiLang=en", self.url);
        let mut picture = Vec::new();
        for (width, height, _) in VIEWPORTS {
            picture = Page::map(&page, (width, height), Some(array(nodes).len()))?.picture;
        }
        Ok(picture)
    }
}

/// Attach a picture to a card. A card that the map does not have is refused.
fn attach(c: &Case, archive: &str, nodes: &Value, picture: &[u8]) -> Result {
    fs::write(c.dir.path().join("frame.png"), picture)?;
    let snapshot = read(Path::new(archive).join("snapshot.json"))?;
    let manifest = c.dir.path().join("recordings.json");
    let attach = |id: &Value| {
        let recorded = json!({
            "sourceSnapshot": snapshot["id"],
            "captures": [{"screenId":id,"runtime":"web","image":"frame.png",
                "width":png_size(picture)?.0,"observedPath":"/settings"}],
        });
        fs::write(&manifest, recorded.to_string())?;
        c.execute(&[], &["map", "attach", archive, path(&manifest)])
    };
    let refused = attach(&json!("6f1d2c1e-an-unknown-card"))?;
    ensure!(refused.code != Some(0), "attached to an unknown card");
    let card = &nodes[1];
    let attached = attach(&card["id"])?;
    ensure!(attached.code == Some(0), "{}", attached.stderr);
    let attached = attached.json()?;
    assert_eq!(array(&attached["cells"]).len(), 1);
    let cell = &attached["cells"][0];
    let source = &card["nativeSource"];
    let name = format!("{}#{}", string(&source["source"]), string(&source["name"]));
    assert_eq!(cell["path"], name);
    assert_eq!(cell["status"], "unverified");
    assert_eq!(attached["coverage"]["verified"], 0);
    Ok(())
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let entry = |source: &str, entry: &str| json!({"source":source,"entry":entry});
    let mut entries = [
        entry("ios/Settings.swift", "Settings"),
        entry("android/Settings.kt", "Settings"),
        entry("missing.swift", "Missing"),
        entry("unsupported.swift", "Unavailable"),
    ];
    for (file, title) in [
        ("ios/Settings.swift", "Swift 9d0f6a4c"),
        ("android/Settings.kt", "Compose <img src=x> 41b7e2d8"),
    ] {
        let to = c.site.join(file);
        let name = to.file_name().ok_or("no file name")?;
        let code = fs::read_to_string(Path::new("fixtures/source-preview").join(name))?
            .replacen("package example", "", 1)
            .replace("Notifications", title);
        assert!(code.contains(title), "{file} has no title to replace");
        fs::create_dir_all(to.parent().ok_or("no folder")?)?;
        fs::write(to, code)?;
    }
    fs::write(
        c.site.join("unsupported.swift"),
        "import SwiftUI\nstruct Unavailable: View { var body: some View { NotAPreviewPrimitive() } }",
    )?;
    let project = path(&c.site);
    c.manifest(json!({"sourcePreviews":entries}))?;
    let mapped = c.run(&["map", project])?;
    let archive = string(&mapped["output"]);
    // A preview is no evidence of the native screen.
    assert_eq!(
        mapped["coverage"],
        json!({"planned":0,"captured":0,"verified":0,"capturedRenderable":0,"attempted":0,"renderable":0,"unrenderable":0})
    );
    let first = nodes(archive)?;
    let expected = ["ready", "ready", "missing", "unsupported"];
    assert_eq!(statuses(&first), expected, "{first}");
    let ids: BTreeSet<_> = array(&first)
        .iter()
        .map(|node| string(&node["id"]))
        .collect();
    assert_eq!(ids.len(), entries.len());

    let shown = Viewer::start(c, archive, &c.site)?;
    attach(c, archive, &first, &shown.shows(&first)?)?;

    // Rename one component. The open map tells that its card is out of date.
    let old = c.site.join("ios/Settings.swift");
    let renamed = fs::read_to_string(&old)?.replace("Settings", "Preferences");
    fs::write(&old, renamed)?;
    assert_eq!(statuses(&shown.nodes()?)[0], "stale");
    fs::rename(&old, c.site.join("ios/Preferences.swift"))?;
    entries[0] = entry("ios/Preferences.swift", "Preferences");
    c.manifest(json!({"sourcePreviews":entries}))?;
    let next = c.run(&["map", project])?;
    let next = string(&next["output"]);
    let after = nodes(next)?;
    assert_ne!(after[0]["id"], first[0]["id"]);
    assert_eq!(after[0]["sourcePreview"]["status"], "ready");
    assert_eq!(after[1]["id"], first[1]["id"]);
    let hash = |nodes: &Value| nodes[1]["sourcePreview"]["sourceSha256"].clone();
    assert!(hash(&first).is_string(), "{}", first[1]);
    assert_eq!(hash(&after), hash(&first));
    Viewer::start(c, next, &c.site)?.shows(&after)?;
    assert_eq!(statuses(&shown.nodes()?)[0], "stale");
    assert_eq!(statuses(&nodes(archive)?)[0], "ready");

    // The archive keeps its previews in another folder, where the same component is another card.
    let other = c.dir.path().join("other");
    fs::create_dir(&other)?;
    let saved = Viewer::start(c, archive, &other)?.nodes()?;
    assert_eq!(array(&saved).len(), array(&first).len());
    for (saved, node) in array(&saved).iter().zip(array(&first)) {
        assert_eq!(saved["sourcePreview"], node["sourcePreview"]);
    }
    let same = json!({"sourcePreviews":[entries[2]]});
    fs::write(other.join("dui.json"), same.to_string())?;
    let mapped = c.run(&["map", path(&other)])?;
    let elsewhere = nodes(string(&mapped["output"]))?;
    assert_ne!(elsewhere[0]["id"], first[2]["id"]);
    Ok(json!({"ok":true,"cards":entries.len(),"statuses":expected}))
}
