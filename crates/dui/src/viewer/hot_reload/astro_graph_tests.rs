//! The snapshot and patch served by /api/source-model must agree after a page goes away.

use super::{ArchivedMap, HotSession, test_support::model};
use serde_json::json;
use std::fs;

#[test]
fn astro_source_reload_removes_a_page_from_both_graph_responses() {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path();
    let pages = root.join("src/pages");
    fs::create_dir_all(&pages).expect("pages");
    fs::write(pages.join("index.astro"), "<main>Home</main>").expect("home");
    fs::write(pages.join("old.astro"), "<main>Old</main>").expect("old");
    let state = json!({"version":1, "from":"pages"});
    let archive = crate::astro_map::extract_hot(root, &state, &model(vec![], vec![]), None)
        .expect("source pages");
    let mut graph = crate::tsx_map::project_model(&archive.model);
    graph.discovery["kind"] = json!("astro-source");
    let extra = json!({"id":"extra","kind":"screen"});
    graph.nodes.push(extra.clone());
    let link = json!({"source":"extra","target":"route:/","kind":"linksTo"});
    graph.edges.push(link.clone());
    let entries = archive
        .model
        .files
        .iter()
        .map(|file| file.path.clone().into())
        .collect();

    // The first refresh compares the current files with the immutable archive.
    fs::remove_file(pages.join("old.astro")).expect("delete old page");
    let session = HotSession::start(
        root.to_owned(),
        entries,
        archive.model,
        ArchivedMap {
            nodes: graph.nodes,
            edges: graph.edges,
            discovery: graph.discovery,
        },
        Some(archive.source_state),
        false,
    );
    let patch = serde_json::to_value(session.response(Some(0), None, true)).expect("patch");
    assert_eq!(patch["kind"], "patch", "{patch}");
    assert_eq!(patch["patch"]["screens"]["remove"], json!(["route:/old"]));
    assert_eq!(
        patch["graphPatch"]["screens"]["remove"],
        json!(["route:/old"])
    );

    let snapshot = serde_json::to_value(session.response(None, None, false)).expect("snapshot");
    let nodes = snapshot["graph"]["nodes"].as_array().expect("nodes");
    assert_eq!(nodes.len(), 2);
    assert!(nodes.contains(&extra));
    assert!(
        nodes
            .iter()
            .any(|node| node["id"] == "route:/" && node["sourceModel"] == true)
    );
    assert_eq!(snapshot["graph"]["edges"], json!([link]));
    let discovery = &snapshot["graph"]["screenDiscovery"];
    assert_eq!(discovery["kind"], "astro-source");
    assert_eq!(discovery["declared"], 1);
    assert_eq!(patch["graphPatch"]["screenDiscovery"], *discovery);
}

fn astro_template_session() -> (tempfile::TempDir, std::path::PathBuf, HotSession) {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path().join("project");
    let pages = root.join("src/pages");
    fs::create_dir_all(pages.join("tags")).expect("pages");
    fs::write(
        root.join("package.json"),
        r#"{"dependencies":{"astro":"^7.0.0"}}"#,
    )
    .expect("package");
    fs::write(
        root.join("astro.config.mjs"),
        "export default { base: '/garden' };",
    )
    .expect("configuration");
    fs::write(pages.join("index.astro"), "<main>Home</main>").expect("home");
    fs::write(
        pages.join("tags/[tag].astro"),
        "---\nexport const getStaticPaths = () => tags();\n---\n<h1>Tag</h1>",
    )
    .expect("template");
    assert!(crate::astro_map::is_astro_project(&root));
    let state = json!({"version":1,"from":"pages"});
    let archive = crate::astro_map::extract_hot(&root, &state, &model(vec![], vec![]), None)
        .expect("source pages");
    let entries = archive
        .model
        .files
        .iter()
        .map(|file| file.path.clone().into())
        .collect();
    let mut graph = crate::tsx_map::project_model(&archive.model);
    graph.discovery["kind"] = json!("astro-source");
    // Archive-only links have endpoint keys. Neither direction may outlive the template.
    graph.edges.extend([
        json!({"source":"route:/","target":"route:/tags/:tag","kind":"linksTo"}),
        json!({"source":"route:/tags/:tag","target":"route:/","kind":"linksTo"}),
    ]);
    let session = HotSession::start(
        root.clone(),
        entries,
        archive.model,
        ArchivedMap {
            nodes: graph.nodes,
            edges: graph.edges,
            discovery: graph.discovery,
        },
        Some(archive.source_state),
        false,
    );
    (dir, root, session)
}

#[test]
fn astro_live_build_replaces_the_template_and_its_links_only_when_complete() {
    use super::diff::keyed;

    let (dir, root, session) = astro_template_session();
    let response = |since, status| {
        serde_json::to_value(session.response(since, status, since.is_some())).expect("response")
    };
    let ready = response(Some(0), Some(0));
    assert_eq!(ready["watch"]["status"], "ready", "{ready}");
    let source = response(None, None);
    assert_eq!(source["revision"], 0);
    assert_eq!(source["watch"]["routes"]["status"], "settings-unread");
    let mut nodes = keyed(source["graph"]["nodes"].as_array().expect("nodes"), "id");
    assert_eq!(nodes.len(), 2);
    assert!(nodes.contains_key("route:/tags/:tag"));

    // Publish each batch atomically outside the initial scan. The fixed home page is last.
    let stage = dir.path().join("stage");
    for tag in ["a", "b"] {
        let path = stage.join("tags").join(tag);
        fs::create_dir_all(&path).expect("tag folder");
        fs::write(
            path.join("index.html"),
            format!("<html><body><h1>{tag}</h1></body></html>"),
        )
        .expect("tag");
    }
    fs::rename(stage, root.join("dist")).expect("partial build");
    let partial = response(Some(0), None);
    assert_eq!(partial["kind"], "snapshot", "{partial}");
    assert_eq!(partial["model"], source["model"]);
    assert_eq!(partial["graph"], source["graph"]);
    assert!(partial.get("graphPatch").is_none());

    let home = dir.path().join("index.html");
    fs::write(
        &home,
        r#"<html><body><a href="/tags/a">A</a></body></html>"#,
    )
    .expect("built home");
    fs::rename(home, root.join("dist/index.html")).expect("complete build");
    let patch = response(Some(partial["revision"].as_u64().expect("revision")), None);
    // An entity patch cannot replace the extractor. A client with the previous
    // revision receives the full built model on this one transition.
    assert_eq!(patch["kind"], "snapshot", "{patch}");
    assert_eq!(patch["model"]["extractor"]["name"], "dui-astro-static");
    assert!(patch["watch"].get("routes").is_none(), "{}", patch["watch"]);
    assert!(patch.get("patch").is_none());
    let delta = &patch["graphPatch"];
    assert_eq!(delta["screens"]["remove"], json!(["route:/tags/:tag"]));
    nodes.remove("route:/tags/:tag");
    nodes.extend(keyed(
        delta["screens"]["upsert"].as_array().expect("screens"),
        "id",
    ));
    assert_eq!(
        delta["links"]["remove"],
        json!(["route:/->route:/tags/:tag", "route:/tags/:tag->route:/"])
    );
    let built = response(None, None);
    assert_eq!(built["revision"], patch["revision"]);
    assert_eq!(built["graph"], patch["graph"]);
    let discovery = &built["graph"]["screenDiscovery"];
    assert_eq!(discovery["kind"], "astro-static");
    assert_eq!(discovery["declared"], 3);
    assert_eq!(discovery["diagnostics"], built["model"]["diagnostics"]);
    assert_eq!(delta["screenDiscovery"], *discovery);
    let clean = crate::astro_map::extract(&root, None).expect("clean build");
    let expected = crate::tsx_map::project_model(&clean.model);
    assert_eq!(
        nodes.keys().map(String::as_str).collect::<Vec<_>>(),
        ["route:/", "route:/tags/a", "route:/tags/b"]
    );
    assert_eq!(nodes, keyed(&expected.nodes, "id"));
    let snapshot = built["graph"]["nodes"].as_array().expect("built nodes");
    assert_eq!(snapshot.len(), nodes.len());
    assert_eq!(keyed(snapshot, "id"), nodes);
    assert_eq!(expected.edges.len(), 1);
    assert_eq!(built["graph"]["edges"], json!(expected.edges));
    let mut link = expected.edges[0].clone();
    link["key"] = link["modelEdge"].clone();
    assert_eq!(delta["links"]["upsert"], json!([link]));
}

#[test]
fn astro_live_build_tracks_generated_tags_after_home_is_written_first() {
    use super::diff::keyed;

    let (dir, root, session) = astro_template_session();
    let ready = serde_json::to_value(session.response(Some(0), Some(0), true)).expect("ready");
    assert_eq!(ready["watch"]["status"], "ready", "{ready}");
    let mut revision = ready["revision"].as_u64().expect("revision");
    let mut check = |routes: &[&str], removed: &[&str]| {
        let change = serde_json::to_value(session.response(Some(revision), None, true))
            .expect("build change");
        let next = change["revision"].as_u64().expect("revision");
        assert!(next > revision, "{change}");
        revision = next;
        let snapshot = serde_json::to_value(session.response(None, None, false)).expect("snapshot");
        assert_eq!(snapshot["revision"], revision);
        let clean = crate::astro_map::extract(&root, None).expect("clean build");
        let expected = crate::tsx_map::project_model(&clean.model);
        let nodes = snapshot["graph"]["nodes"].as_array().expect("nodes");
        assert_eq!(nodes.len(), routes.len());
        let actual = keyed(nodes, "id");
        assert_eq!(
            actual.keys().map(String::as_str).collect::<Vec<_>>(),
            routes
        );
        assert_eq!(actual, keyed(&expected.nodes, "id"));
        assert_eq!(snapshot["graph"]["edges"], json!(expected.edges));
        let screens = snapshot["model"]["screens"].as_array().expect("screens");
        assert_eq!(screens.len(), routes.len());
        assert!(actual.keys().eq(keyed(screens, "id").keys()));
        assert_eq!(snapshot["model"], json!(clean.model));
        let discovery = &snapshot["graph"]["screenDiscovery"];
        assert_eq!(discovery["kind"], "astro-static");
        assert_eq!(discovery["declared"], routes.len());
        assert_eq!(change["graphPatch"]["screens"]["remove"], json!(removed));
        if change["kind"] == "patch" {
            assert_eq!(change["patch"]["screens"]["remove"], json!(removed));
        }
    };

    // No tag output is required. Only a published HTML file supplies an address.
    let publish = |page: &str, title: &str| {
        let staged = dir.path().join("page.html");
        fs::write(
            &staged,
            format!("<html><body><h1>{title}</h1></body></html>"),
        )
        .expect("page");
        let folder = root.join("dist").join(page);
        fs::create_dir_all(&folder).expect("folder");
        fs::rename(staged, folder.join("index.html")).expect("publish");
    };
    publish("", "Home");
    check(&["route:/"], &["route:/tags/:tag"]);
    publish("tags/a", "A");
    check(&["route:/", "route:/tags/a"], &[]);
    publish("tags/b", "B");
    check(&["route:/", "route:/tags/a", "route:/tags/b"], &[]);
    fs::remove_file(root.join("dist/tags/a/index.html")).expect("remove a");
    check(&["route:/", "route:/tags/b"], &["route:/tags/a"]);
    fs::remove_file(root.join("dist/tags/b/index.html")).expect("remove b");
    check(&["route:/"], &["route:/tags/b"]);
}
