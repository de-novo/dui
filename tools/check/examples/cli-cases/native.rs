//! Map three pinned upstream apps from their source. Every declared screen and every link must
//! be on the map with its place in the source, and no native screen may count as captured.
use super::{
    Case, Path, Result, Value, array, copy, fs, json, maps, overview, page::Page, path, read,
    sorted, string,
};
use rusqlite::{Connection, OpenFlags};
use std::collections::{BTreeMap, BTreeSet};

/// How each app declares its screens, and the least number of links that the source audit in
/// #424 counted by hand. The mapper never uses these conventions.
struct Sample {
    screens: fn(&Path) -> Result<Vec<String>>,
    /// What identifies a mapped screen among the declarations.
    place: fn(&Value) -> String,
    links: usize,
    recordings: bool,
}
const SAMPLES: [Sample; 3] = [
    Sample {
        screens: react_navigation,
        place: |source| format!("{}#{}", string(&source["source"]), string(&source["name"])),
        links: 3,
        recordings: false,
    },
    Sample {
        screens: expo_router,
        place: |source| string(&source["source"]).to_owned(),
        links: 5,
        recordings: true,
    },
    Sample {
        screens: go_router,
        place: |source| source["line"].to_string(),
        links: 13,
        recordings: false,
    },
];

/// Source files below a folder of the project, by their path in the project.
fn components(project: &Path, folder: &str) -> Result<Vec<String>> {
    let mut files = Vec::new();
    for file in glob::glob(&format!("{}/{folder}/**/*.tsx", path(project)))? {
        files.push(path(file?.strip_prefix(project)?).replace('\\', "/"));
    }
    ensure!(!files.is_empty(), "no component in {folder}");
    Ok(files)
}
fn react_navigation(project: &Path) -> Result<Vec<String>> {
    let screen = regex::Regex::new(
        r#"(?m)^\s*(\w+): createNativeStackScreen\(|<\w+\.Screen\s+name="([^"]+)""#,
    )?;
    let mut screens = Vec::new();
    for file in components(project, "src")? {
        let source = fs::read_to_string(project.join(&file))?;
        for found in screen.captures_iter(&source) {
            let name = found.get(1).or(found.get(2)).ok_or("no screen name")?;
            screens.push(format!("{file}#{}", name.as_str()));
        }
    }
    Ok(screens)
}
fn expo_router(project: &Path) -> Result<Vec<String>> {
    let mut files = components(project, "app")?;
    files.retain(|file| !file.ends_with(".web.tsx") && !file.ends_with("/_layout.tsx"));
    Ok(files)
}
fn go_router(project: &Path) -> Result<Vec<String>> {
    let source = fs::read_to_string(project.join("lib/routing/router.dart"))?;
    let lines = source.lines().enumerate();
    Ok(lines
        .filter(|(_, line)| line.trim_start().starts_with("GoRoute("))
        .map(|(index, _)| (index + 1).to_string())
        .collect())
}

/// The lines of the project's files, to check that a place in the source is not empty.
struct Source<'a> {
    project: &'a Path,
    files: BTreeMap<String, String>,
}
impl Source<'_> {
    fn has(&mut self, file: &Value, line: &Value) -> Result {
        let name = string(file);
        if !self.files.contains_key(name) {
            let text = fs::read_to_string(self.project.join(name))?;
            self.files.insert(name.to_owned(), text);
        }
        let number = line.as_u64().and_then(|line| usize::try_from(line).ok());
        let text = number
            .and_then(|line| self.files[name].lines().nth(line.checked_sub(1)?))
            .map(str::trim);
        ensure!(
            text.is_some_and(|text| !text.is_empty()),
            "no source at {name}:{line}"
        );
        Ok(())
    }
}
fn filled(item: &Value, keys: [&str; 2]) {
    for key in keys {
        assert!(
            item[key].as_str().is_some_and(|text| !text.is_empty()),
            "{key}: {item}"
        );
    }
}

fn links(
    edges: &[Value],
    unresolved: &[Value],
    ids: &BTreeSet<&str>,
    source: &mut Source,
) -> Result {
    let mut pairs = BTreeSet::new();
    for edge in edges {
        assert_eq!(edge["kind"], "linksTo", "{edge}");
        assert_eq!(edge["provenance"], "extracted", "{edge}");
        let pair = ["source", "target"].map(|end| string(&edge[end]));
        assert!(pair.iter().all(|end| ids.contains(end)), "{edge}");
        assert!(pairs.insert(pair), "repeated link {edge}");
        source.has(&edge["location"]["file"], &edge["location"]["line"])?;
        let evidence = array(&edge["evidence"]);
        assert!(!evidence.is_empty(), "{edge}");
        for item in evidence {
            filled(item, ["call", "target"]);
            source.has(&item["source"], &item["line"])?;
        }
    }
    for item in unresolved {
        filled(item, ["reason", "detail"]);
        if let Some(from) = item.get("from") {
            assert!(ids.contains(string(from)), "{item}");
        }
        source.has(&item["source"], &item["line"])?;
    }
    Ok(())
}

fn database(home: &str) -> Result<Connection> {
    let file = Path::new(home).join(".dui/dui.db");
    Ok(Connection::open_with_flags(
        file,
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?)
}
fn stored(home: &str, run: &str, nodes: &[Value], edges: usize) -> Result {
    let database = database(home)?;
    let mut query = database.prepare(
        "SELECT s.id, s.path, s.origin_json FROM screens s JOIN run_screens rs ON s.id = rs.screen_id WHERE rs.run_id = ?",
    )?;
    let rows = query.query_map([run], |row| {
        Ok((
            row.get::<_, String>(0)?,
            (row.get::<_, String>(1)?, row.get::<_, String>(2)?),
        ))
    })?;
    let rows: BTreeMap<_, _> = rows.collect::<std::result::Result<_, _>>()?;
    assert_eq!(rows.len(), nodes.len());
    for node in nodes {
        let (path, origin) = rows
            .get(string(&node["id"]))
            .ok_or("a screen is not stored")?;
        assert_eq!(node["label"], *path);
        let mut expected = node["nativeSource"].clone();
        expected["kind"] = json!("native");
        assert_eq!(serde_json::from_str::<Value>(origin)?, expected);
    }
    let query = "SELECT count(*) FROM edges WHERE run_id = ?";
    let count: isize = database.query_row(query, [run], |row| row.get(0))?;
    assert_eq!(usize::try_from(count)?, edges);
    Ok(())
}

fn declared(c: &Case, sample: &Sample, project: &Path, browser: bool) -> Result<Value> {
    let project = project.canonicalize()?;
    let report = c.run(&["map", path(&project)])?;
    let archive = Path::new(string(&report["output"]));
    let graph = read(archive.join("graph.json"))?;
    let nodes = array(&graph["nodes"]);
    let mapped = nodes
        .iter()
        .map(|node| (sample.place)(&node["nativeSource"]));
    assert_eq!(sorted(mapped), sorted((sample.screens)(&project)?));
    let discovery = &report["screenDiscovery"];
    assert_eq!(discovery["kind"], "native-source");
    assert_eq!(discovery["declared"], nodes.len());
    assert!(!nodes.is_empty(), "{discovery}");
    assert_eq!(report["cells"], json!([]));
    for key in ["attempted", "verified"] {
        assert_eq!(report["coverage"][key], 0, "{key}");
    }
    let ids: BTreeSet<_> = nodes.iter().map(|node| string(&node["id"])).collect();
    assert_eq!(ids.len(), nodes.len());

    let edges = array(&graph["edges"]);
    let unresolved = array(&discovery["unresolvedRelations"]);
    assert_eq!(discovery["resolvedRelations"], edges.len());
    assert!(edges.len() >= sample.links, "only {} links", edges.len());
    let mut source = Source {
        project: &project,
        files: BTreeMap::new(),
    };
    links(edges, unresolved, &ids, &mut source)?;
    for node in nodes {
        source.has(
            &node["nativeSource"]["source"],
            &node["nativeSource"]["line"],
        )?;
    }
    let decoded = overview::decode(&graph)?;
    assert_eq!(array(&decoded["screens"]).len(), nodes.len());
    assert_eq!(array(&decoded["links"]).len(), edges.len());
    let home = c.home("home");
    stored(&home, string(&report["snapshot"]["id"]), nodes, edges.len())?;
    if browser {
        maps::native(c, &home, archive)?;
        if sample.recordings {
            recordings(c, archive, nodes)?;
        }
    }
    Ok(json!({"screens":nodes.len(),"links":edges.len(),"unresolved":unresolved.len()}))
}

/// Attach pictures to two screens of a map, in a home of its own. They stay unverified, and the
/// map that they belong to does not change.
fn recordings(c: &Case, source: &Path, nodes: &[Value]) -> Result {
    let graph = fs::read(source.join("graph.json"))?;
    let snapshot = read(source.join("snapshot.json"))?;
    let id = string(&snapshot["id"]);
    assert!(nodes.len() >= 3);
    let home = c.home("recordings");
    let folder = Path::new(&home);
    let project = folder
        .join(".dui/projects")
        .join(string(&snapshot["projectId"]));
    let copied = project.join("runs").join(id);
    copy(source, &copied)?;
    let mut captures = Vec::new();
    let mut page = Page::open()?;
    page.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":390,"height":844,"deviceScaleFactor":1,"mobile":false}),
    )?;
    for (index, node) in nodes.iter().take(2).enumerate() {
        page.evaluate(&format!("document.body.textContent = {}", node["label"]))?;
        let image = format!("frame-{index}.png");
        fs::write(folder.join(&image), page.screenshot()?)?;
        captures.push(
            json!({"screenId":node["id"],"runtime":"web","image":image,"width":390,
            "observedPath":format!("/sample/{index}")}),
        );
    }
    drop(page);
    let manifest = folder.join("recordings.json");
    let attach = |snapshot: &str, captures: &[Value]| {
        let recorded = json!({"sourceSnapshot":snapshot,"captures":captures});
        fs::write(&manifest, recorded.to_string())?;
        let args = ["map", "attach", path(&copied), path(&manifest)];
        c.execute(&[("HOME", &home)], &args)
    };
    let mut unknown = captures[0].clone();
    unknown["screenId"] = json!("missing");
    for refused in [attach("stale", &captures)?, attach(id, &[unknown])?] {
        assert_ne!(refused.code, Some(0), "{}", refused.stdout);
    }
    let attached = attach(id, &captures)?;
    ensure!(attached.code == Some(0), "{}", attached.stderr);
    let run = attached.json()?;
    assert!(
        fs::read(source.join("graph.json"))? == graph,
        "the map changed"
    );
    let output = Path::new(string(&run["output"]));
    assert_ne!(output, copied);
    for key in ["attempted", "verified"] {
        assert_eq!(run["coverage"][key], 0, "{key}");
    }
    assert_eq!(array(&run["cells"]).len(), captures.len());
    let id = string(&run["snapshot"]["id"]);
    let database = database(&home)?;
    for capture in &captures {
        let screen = string(&capture["screenId"]);
        let cell = super::find(&run["cells"], "screenId", screen);
        assert_eq!(cell["status"], "unverified");
        for key in ["runtime", "observedPath"] {
            assert_eq!(cell[key], capture[key], "{key}");
        }
        let kept = fs::read(output.join(string(&cell["image"])))?;
        assert!(
            kept == fs::read(folder.join(string(&capture["image"])))?,
            "{cell}"
        );
        let (origin, image): (String, Option<String>) = database.query_row(
            "SELECT s.origin_json, CAST(c.image_blob_id AS TEXT) FROM cells c JOIN screens s ON s.id = c.screen_id WHERE c.run_id = ? AND c.screen_id = ?",
            [id, screen],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        assert!(image.is_some_and(|image| !image.is_empty()), "{cell}");
        assert_eq!(serde_json::from_str::<Value>(&origin)?["kind"], "native");
    }
    let query = "SELECT count(*) FROM run_screens WHERE run_id = ?";
    let count: isize = database.query_row(query, [id], |row| row.get(0))?;
    assert_eq!(usize::try_from(count)?, nodes.len());
    maps::native(c, &home, output)?;
    Ok(())
}

/// The folders hold T3 Code, Orca and Compass, in this order.
pub(super) fn check(c: &Case, projects: &[std::ffi::OsString], browser: bool) -> Result<Value> {
    ensure!(
        projects.len() == SAMPLES.len(),
        "pass the folders of T3 Code, Orca and Compass"
    );
    let samples = SAMPLES.iter().zip(projects);
    let maps = samples
        .map(|(sample, project)| declared(c, sample, Path::new(project), browser))
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"ok":true,"maps":maps}))
}
