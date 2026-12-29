use super::{refused, with};
use crate::{
    canvas::{self, Canvas},
    catalog::{self, Project},
    files, repository,
};
use serde_json::{Value, json};
use std::fs;

fn captures() -> Vec<Project> {
    let mut projects = catalog::projects().expect("catalog");
    projects.retain(|spec| spec.canvas_sha256.is_some());
    projects
}

#[test]
fn a_saved_canvas_is_its_only_evidence_and_links_to_no_reconstruction() {
    let captures = captures();
    assert!(captures.len() >= 2);
    let page = repository().join("site/public/showcase.html");
    let html = fs::read_to_string(page).expect("gallery");
    let comparisons = catalog::comparisons().expect("catalog");
    for spec in &captures {
        let key = &spec.key;
        assert!(comparisons.iter().all(|other| other.key != *key));
        assert!(html.contains(&format!(
            "href=\"./demo/?run={key}\" data-phone-width=\"390\""
        )));
        assert!(!html.contains(&format!("run={key}&amp;view=compare")));
        let dir = repository().join("fixtures/showcase").join(key);
        canvas::check(spec, &dir).expect("saved canvas");
    }
    let entries = super::entries();
    let entry = entries
        .iter()
        .find(|entry| entry["key"] == *captures[0].key)
        .expect("entry");
    for change in [
        json!({"canvasSha256": "bad"}),
        json!({"archive": {"kind": "static-build", "maxRoutes": 1}}),
        json!({"kind": "next-start"}),
        json!({"route": "/another"}),
        json!({"localStorage": {"user": "sample"}}),
        json!({"chartCount": 1}),
    ] {
        refused(catalog::parse(json!([with(entry, &change)])), "Invalid");
    }
}

#[test]
fn only_reviewed_files_install_and_changed_captures_are_refused() {
    let spec = captures().remove(0);
    let root = tempfile::tempdir().expect("directory");
    let dir = root.path().join("fixture");
    let target = root.path().join("site");
    files::copy_tree(
        &repository().join("fixtures/showcase").join(&spec.key),
        &dir,
    )
    .expect("copy");
    fs::write(dir.join("report.json"), "internal").expect("report");
    let Canvas {
        files: mut names,
        graph,
    } = canvas::check(&spec, &dir).expect("canvas");
    canvas::install(&spec, &dir, &target).expect("install");
    names.push("overview.json".into());
    names.sort();
    let mut installed: Vec<_> = fs::read_dir(&target)
        .expect("site")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .into_string()
                .expect("name")
        })
        .collect();
    installed.sort();
    assert_eq!(installed, names);
    let overview: Value = files::json(&target.join("overview.json")).expect("overview");
    let cells = &overview["screens"][0]["cells"];
    assert_eq!(cells[0]["image"], graph["cells"][0]["image"]);
    assert_eq!(cells[1]["width"], 1440);

    let moved = Project {
        commit: "0".repeat(40),
        ..spec.clone()
    };
    refused(canvas::check(&moved, &dir), "different source");
    let file = dir.join("graph.json");
    for change in [
        json!({"path": "/wrong"}),
        json!({"image": "../other.png"}),
        json!({"status": "unverified"}),
        json!({"renderTree": []}),
        json!({"width": 1440}),
        json!({"imageHeight": 1}),
    ] {
        let mut copy = graph.clone();
        copy["cells"][0] = with(&graph["cells"][0], &change);
        let bytes = copy.to_string();
        fs::write(&file, &bytes).expect("graph");
        refused(canvas::check(&spec, &dir), "changed graph");
        let accepted = Project {
            canvas_sha256: Some(files::hex(&bytes)),
            ..spec.clone()
        };
        assert!(canvas::check(&accepted, &dir).is_err(), "{change}");
    }
    fs::copy(target.join("graph.json"), &file).expect("graph");
    let image = dir.join(graph["cells"][0]["image"].as_str().expect("image"));
    let mut bytes = fs::read(&image).expect("image");
    bytes.extend(b"extra");
    fs::write(&image, &bytes).expect("image");
    refused(canvas::install(&spec, &dir, &target), "Changed canvas PNG");
    #[cfg(unix)]
    {
        let original = root.path().join("original.png");
        fs::copy(target.join(image.file_name().expect("name")), &original).expect("copy");
        fs::remove_file(&image).expect("image");
        std::os::unix::fs::symlink(&original, &image).expect("link");
        refused(canvas::check(&spec, &dir), "Expected regular file");
    }
}
