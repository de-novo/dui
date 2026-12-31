use super::super::build;
use crate::{Result, files, repository};
use serde_json::{Value, json};
use std::fs;

#[test]
fn a_reused_archive_drops_only_the_local_fixture() -> Result {
    let directory = tempfile::tempdir()?;
    let archive = directory.path();
    let runs = [json!({"key":"workspace"}), json!({"key":"dispatch"})];
    for key in ["dispatch", "locale-products"] {
        fs::create_dir(archive.join(key))?;
    }
    let local = [&runs[..], &[json!({"key":"locale-products"})]].concat();
    assert!(build::write_runs(archive, &local).is_err());
    assert!(archive.join("locale-products").exists());
    build::write_runs(archive, &runs)?;
    assert!(!archive.join("locale-products").exists());
    assert!(archive.join("dispatch").exists());
    let written: Vec<Value> = files::json(&archive.join("runs.json"))?;
    assert_eq!(written, runs);
    Ok(())
}

#[test]
fn the_baseline_needs_the_gallery_and_the_title_that_it_changes() -> Result {
    let page = fs::read_to_string(repository().join("site/public/showcase.html"))?;
    let before = build::baseline(&page)?;
    assert!(!before.contains("live-oss-showcase\">"));
    assert!(before.contains("<h1>Deterministic UI review from your real compiler.</h1>"));
    assert_eq!(
        page.matches("</section>").count(),
        before.matches("</section>").count() + 1
    );
    assert!(build::baseline(&before).is_err());
    Ok(())
}

#[test]
fn a_published_difference_names_runs_and_overlays_without_paths() -> Result {
    let cell = |image: &str| json!({"path":"/","pixelDiff":{"overlayImage":image,"changed":1}});
    let diff = json!({
        "before":{"run":"/tmp/a"},"after":{"run":"/tmp/b"},
        "changed":[cell("/tmp/x/one.png")],"added":[{"path":"/new"}],"unchanged":[],
        "screens":[{"cells":[cell("/tmp/x/two.png")]},{}],
    });
    assert_eq!(
        build::public_diff(diff)?,
        json!({
            "beforeRunKey":"dui-site-baseline","afterRunKey":"dui-site",
            "changed":[cell("one.png")],"added":[{"path":"/new"}],"unchanged":[],
            "screens":[{"cells":[cell("two.png")]},{}],
        })
    );
    assert!(build::public_diff(json!([])).is_err());
    Ok(())
}

#[test]
fn a_stale_native_recording_is_refused() -> Result {
    let directory = tempfile::tempdir()?;
    let root = directory.path().join("root");
    let base = "fixtures/source-preview-native";
    let recordings = root.join(base).join("recordings");
    files::copy_tree(&repository().join(base), &root.join(base))?;
    files::copy_tree(
        &repository().join("fixtures/source-preview"),
        &root.join("fixtures/source-preview"),
    )?;
    let node =
        |id: &str, source: &str| json!({"id":id,"label":source,"nativeSource":{"source":source}});
    let graph = json!({"nodes":[node("a", "ios/Settings.swift"),node("b", "android/Settings.kt")]});
    let attach = |graph: &Value| {
        build::recordings(&root, graph, &json!({"id":"snapshot"}), directory.path())
    };
    let manifest = attach(&graph)?;
    assert_eq!(manifest["sourceSnapshot"], "snapshot");
    assert_eq!(manifest["captures"][0]["screenId"], "a");
    assert_eq!(manifest["captures"][1]["runtime"], "android");
    assert!(directory.path().join("ios.png").exists());
    assert!(attach(&json!({"nodes":[graph["nodes"][0]]})).is_err());
    let record: Value = files::json(&recordings.join("ios.json"))?;
    for file in ["fixture", "host"] {
        let path = root.join(record[file].as_str().ok_or("Missing file")?);
        let original = fs::read(&path)?;
        fs::write(&path, "changed")?;
        assert!(attach(&graph).is_err(), "{file}");
        fs::write(&path, original)?;
    }
    attach(&graph)?;
    fs::write(recordings.join("ios.png"), "changed")?;
    assert!(attach(&graph).is_err());
    Ok(())
}
