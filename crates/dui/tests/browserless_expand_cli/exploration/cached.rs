//! A remote author sheet can change the cascade without changing a single
//! replay step. Everything below runs through the offline CLI.
use super::{App, Command, Value, expanded_text_by_id, fs, json, report_json};
use crate::remote_fixture::{REMOTE_SHEET, seed_remote_cache};
use std::path::Path;

const IMPORT: &str = "https://styles.example.test/control.css";
const IMPORT_BYTES: &[u8] = b"/* base */";
const RULES: &[u8] = b"@import './control.css'; #submit { display:block; width:128px; height:48px; box-sizing:border-box; }";

fn cache(app: &App) -> std::path::PathBuf {
    app.root.path().join(".dui/cache/remote-resources/v1")
}

fn compiled() -> App {
    let mut app = App::entry("cached.html", "cached.ts");
    app.inputs = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/cached.json"
    ))
    .expect("input");
    seed_remote_cache(&cache(&app), REMOTE_SHEET, "text/css", RULES);
    app
}

fn boxes(model: &Path, width: &str, height: &str) -> Value {
    let out = model.with_extension("boxes.json");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .args(["--offline", "layout-boxes"])
        .arg(model)
        .args([
            "--component",
            "index.html#document",
            "--width",
            width,
            "--height",
            height,
            "--tree-out",
        ])
        .arg(model.with_extension("tree.json"))
        .arg("--out")
        .arg(&out)
        .output()
        .expect("layout");
    assert!(output.status.success(), "{output:?}");
    report_json(&out)
}

fn reject(app: &App, width: &str, height: &str, previous: &[u8]) {
    let failure = app.restore_at("r0", width, height, &[]);
    assert_eq!(failure["status"], "error", "{failure}");
    assert!(
        failure["reason"]
            .as_str()
            .is_some_and(|v| v.contains("replay-mismatch")),
        "{failure}"
    );
    assert_eq!(
        fs::read(app.root.path().join("screen.json")).expect("preserved"),
        previous
    );
}

#[test]
fn cached_import_matches_a_clean_run_and_changing_only_its_bytes_invalidates_replay() {
    let app = compiled();
    let screen = app.root.path().join("screen.json");
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/cached-expected.json"
    ))
    .expect("expected values");
    for size in [(390, 844), (1440, 920)] {
        let (w, h) = (size.0.to_string(), size.1.to_string());
        let cache = cache(&app);
        let sha = seed_remote_cache(&cache, IMPORT, "text/css", IMPORT_BYTES);
        let graph = app.explore_at(&app.inputs, 1, 1, size);
        for private in [
            IMPORT,
            REMOTE_SHEET,
            "#submit",
            cache.to_str().expect("temp path"),
        ] {
            assert!(!graph.to_string().contains(private));
        }
        let reply = app.restore_at("r0", &w, &h, &[]);
        assert_eq!(reply["replay"]["matched"], true, "{reply}");
        let previous = fs::read(&screen).expect("restored model");
        let text = expanded_text_by_id(
            std::str::from_utf8(&previous).expect("model UTF-8"),
            "index.html#document",
            "result",
        )
        .expect("status");
        assert_eq!(expected["text"], text);
        let (report, cold) = app.expand(&app.inputs, size);
        assert_eq!(report["execution"]["evidence"]["secondRun"]["same"], true);
        assert!(
            previous == fs::read(&cold).expect("fresh model"),
            "model differs after restore"
        );
        assert!(String::from_utf8_lossy(&previous).contains(&sha));
        let layout = boxes(&screen, &w, &h);
        assert_eq!(layout, boxes(&cold, &w, &h));
        let button = layout
            .as_array()
            .expect("boxes")
            .iter()
            .find(|b| b["tag"] == "button")
            .expect("submit");
        assert_eq!(button["width"].as_f64(), expected["width"].as_f64());
        assert_eq!(button["height"].as_f64(), expected["height"].as_f64());
        assert!(button["unresolved"].as_array().is_none_or(Vec::is_empty));

        // Headers and bytes matter even if the new rule computes the same box.
        seed_remote_cache(&cache, IMPORT, "text/plain", IMPORT_BYTES);
        reject(&app, &w, &h, &previous);
        seed_remote_cache(
            &cache,
            IMPORT,
            "text/css",
            &[IMPORT_BYTES, b" /* revision */"].concat(),
        );
        reject(&app, &w, &h, &previous);
    }
}

#[test]
fn a_miss_cannot_be_reused_after_an_import_becomes_available() {
    let app = compiled();
    let first = app.explore(&app.inputs, 1, 1);
    let restored = app.replay("r0", "390", &[]);
    assert_eq!(restored["replay"]["matched"], true, "{restored}");
    let previous = fs::read(app.root.path().join("screen.json")).expect("missing sheet");
    assert!(String::from_utf8_lossy(&previous).contains("unreadable stylesheet"));
    // The access probe is allowed to be unknown. It must not fabricate
    // an application read or suppress the stylesheet diagnostic.
    let (_, cold) = app.expand(&app.inputs, (390, 844));
    assert!(previous == fs::read(cold).expect("cold model with missing import"));
    assert!(!String::from_utf8_lossy(&previous).contains("layout-read-unknown"));
    seed_remote_cache(&cache(&app), IMPORT, "text/css", IMPORT_BYTES);
    reject(&app, "390", "844", &previous);
    let second = app.explore(&app.inputs, 1, 1);
    assert_ne!(first["revision"], second["revision"]);
}

#[test]
fn an_unresolved_geometry_read_by_the_application_still_taints_the_screen() {
    let mut app = compiled();
    app.inputs["states"]["default"]["execution"]["replay"]["steps"] =
        json!([{"kind":"click","targetId":"submit"}]);
    let graph = app.explore(&app.inputs, 1, 1);
    assert_eq!(graph["transitions"][0]["action"], "click submit");
    let result = app.replay("r0", "390", &[]);
    assert_eq!(result["replay"]["matched"], true, "{result}");
    let screen = fs::read(app.root.path().join("screen.json")).expect("screen");
    let (_, cold) = app.expand(&app.inputs, (390, 844));
    assert!(screen == fs::read(cold).expect("clean model"));
    assert!(String::from_utf8_lossy(&screen).contains("layout-read-unknown"));
}

#[test]
fn a_generated_click_measures_the_application_again_at_each_size() {
    let mut app = compiled();
    app.inputs["states"]["default"]["execution"]["replay"]["steps"]
        .as_array_mut()
        .expect("plan")
        .push(json!({"kind":"input","targetId":"query","sampleId":"term","value":"example"}));
    let rules = b"@import './control.css'; #submit { display:block; width:128px; height:48px; box-sizing:border-box; } #result {box-sizing:border-box; height:57px} #result.expanded {height:96px} @media (min-width:800px) { #result.expanded {height:112px} }";
    seed_remote_cache(&cache(&app), IMPORT, "text/css", IMPORT_BYTES);
    seed_remote_cache(&cache(&app), REMOTE_SHEET, "text/css", rules);
    for size in [(390, 844), (1440, 920)] {
        let graph = app.explore_at(&app.inputs, 2, 1, size);
        let path = &graph["replays"][1];
        assert_eq!(
            path["trace"]["replay"]["steps"][2]["targetId"], "submit",
            "{path}"
        );
        let reply = app.restore_at("r1", &size.0.to_string(), &size.1.to_string(), &[]);
        assert_eq!(reply["replay"]["matched"], true, "{reply}");
        let screen = fs::read_to_string(app.root.path().join("screen.json")).expect("screen");
        assert_eq!(
            expanded_text_by_id(&screen, "index.html#document", "result").as_deref(),
            Some(if size.0 == 390 { "96" } else { "112" })
        );
        let mut inputs = app.inputs.clone();
        inputs["states"]["default"]["execution"]["replay"]["steps"]
            .as_array_mut()
            .expect("plan")
            .push(json!({"kind":"click","targetId":"submit"}));
        let (report, cold) = app.expand(&inputs, size);
        assert_eq!(report["execution"]["evidence"]["secondRun"]["same"], true);
        assert_eq!(
            report_json(&cold)["executedDocument"]["replay"],
            path["trace"]["replay"]
        );
    }
}

/// Only the checks of the host are measured in the first run. If the page asks for layout too,
/// its path starts again without that, and so does no other path of the search.
#[cfg(unix)]
#[test]
fn a_page_that_reads_its_own_layout_starts_again_once_in_a_search() {
    let mut app = compiled();
    app.inputs["states"]["default"]["execution"]["replay"]["steps"] =
        json!([{"kind":"click","targetId":"submit"}]);
    seed_remote_cache(&cache(&app), IMPORT, "text/css", IMPORT_BYTES);
    app.count_workers();
    let graph = app.explore(&app.inputs, 2, 1);
    assert_eq!(graph["replays"].as_array().expect("paths").len(), 2);
    // The attempt that was given up, then a run, its measured run and the repeat of each path.
    assert_eq!(app.workers(), 1 + 2 * 3);
    let (text, clean) = app.show(&app.inputs, (390, 844));
    assert_eq!(text, "48");
    assert_eq!(graph["replays"][0]["trace"]["replay"], clean);
}
