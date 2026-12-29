//! Query parameters that choose a view are screens. Their links are edges only with evidence.
use super::*;
use crate::sorted;

const ENTRY: &str = "src/preview.tsx";

pub(super) fn check(c: &Case) -> Result {
    let project = c.dir.path().join("query-view");
    fs::create_dir_all(project.join("src"))?;
    let mut files = Extractor::new(c, &project);
    let entry = include_str!("preview.tsx").trim_end();
    for (file, text) in [
        (ENTRY, entry),
        (
            "src/ModelView.tsx",
            r#"export function ModelView() { return <main><a href="?">Map</a></main>; }"#,
        ),
        (
            "src/DiffView.tsx",
            "export function DiffView() { return <main>Diff</main>; }",
        ),
    ] {
        files.write(file, text)?;
    }
    let map = c
        .expect(
            &[
                ("HOME", path(&project.join("home"))),
                ("PATH", ""),
                ("DUI_CHROMIUM", "/absent"),
            ],
            &["map", path(&project), "--entry", ENTRY],
            0,
        )?
        .json()?;
    let discovery = &map["screenDiscovery"];
    assert_eq!(discovery["declared"], 3, "{discovery}");
    assert_eq!(discovery["resolvedRelations"], 2, "{discovery}");
    let graph = read(Path::new(string(&map["output"])).join("graph.json"))?;
    assert_eq!(
        sorted(
            array(&graph["nodes"])
                .iter()
                .map(|node| string(&node["label"]))
        ),
        ["/", "/?view=diff", "/?view=model"]
    );
    assert_eq!(
        sorted(
            array(&graph["edges"])
                .iter()
                .map(|edge| ["source", "target"].map(|key| string(&edge[key])))
        ),
        [
            ["route:/", "route:/?view=model"],
            ["route:/?view=model", "route:/"],
        ]
    );
    let model = files.extract(ENTRY)?;
    for edge in array(&model["edges"]) {
        assert!(
            edge["kind"] != "navigate"
                && !(edge["to"]["kind"] == "screen" && edge["to"]["screen"] == "route:/?view=diff"),
            "a runtime pushState is not source evidence: {edge}"
        );
    }

    files.write(
        ENTRY,
        &entry.replacen(r#"href="?view=model""#, r#"href="?view=other""#, 1),
    )?;
    let model = files.extract(ENTRY)?;
    let other = array(&model["edges"])
        .iter()
        .find(|edge| string(&edge["location"]["file"]).ends_with("preview.tsx"))
        .ok_or("missing query link")?;
    assert_eq!(
        other["to"]["kind"], "opaque",
        "a link without a matching view stays opaque"
    );

    files.write(
        ENTRY,
        &entry.replacen(
            "root.render(<ModelView />);",
            "root.render(<><ModelView /><DiffView /></>);",
            1,
        ),
    )?;
    let model = files.extract(ENTRY)?;
    assert!(
        model["screens"].as_array().is_none_or(|screens| {
            screens
                .iter()
                .all(|screen| screen["route"] != "/?view=model")
        }),
        "a branch with two possible views is not a query view"
    );
    Ok(())
}
