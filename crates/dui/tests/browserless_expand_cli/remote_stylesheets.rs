//! Style sheets of other hosts, replayed from the cache.

use crate::expanded::read_expanded;
use crate::fixture::{run_expand_offline, write_fixture};
use crate::remote_fixture::{
    REMOTE_FONT, REMOTE_SHEET, generated_sfnt, seed_remote_cache, seed_remote_cache_typed,
    write_remote_stylesheet_fixture,
};
use crate::runtime_fixture::{
    insert_head_fixture_markup, runtime_order_font_size, runtime_style_script,
    runtime_target_script,
};
use serde_json::Value;
use std::{fs, path::Path, process::Command};

const LINKED_REMOTE_FONT: &str = "https://cdn.example.test/fonts/linked.ttf";

const INLINE_REMOTE_FONT: &str = "https://cdn.example.test/fonts/inline.ttf";

fn diagnostics_with_code(model: &Value, code: &str) -> Vec<String> {
    model["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|diagnostic| diagnostic["code"] == code)
        .filter_map(|diagnostic| diagnostic["message"].as_str().map(str::to_owned))
        .collect()
}

fn insert_fixture_font_faces(root: &Path) {
    let model_path = root.join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("source model")).expect("model json");
    let location =
        serde_json::json!({"file":"src/routes/login.tsx","line":1,"column":1,"start":0,"end":1});
    let face = |family: &str, stylesheet: &str, stylesheet_sha256: Option<&str>| {
        serde_json::json!({
            "id": format!("{stylesheet}#font-face-0"),
            "family": family,
            "stylesheet": stylesheet,
            "stylesheetSha256": stylesheet_sha256,
            "sources": [{
                "kind":"external",
                "url": format!("https://fonts.example.test/{}.woff2", family.replace(' ', "-")),
                "format":"woff2"
            }],
            "origin":"syntax",
            "location": location,
        })
    };
    model["documentStyle"] = serde_json::json!({
        "fontFaces": [
            face("Screen Evidence", "dist/assets/print-load.css", None),
            face("Print Only Evidence", "dist/assets/print-plain.css", None),
            face(
                "Unknown Sheet Evidence",
                "https://styles.example.invalid/unknown.css",
                Some("1".repeat(64).as_str()),
            ),
        ]
    });
    fs::write(model_path, serde_json::to_vec(&model).expect("model json"))
        .expect("source model with font faces");
}

#[test]
fn stylesheet_load_outcomes_determine_screen_font_evidence() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_remote_stylesheet_fixture(directory.path());
    insert_fixture_font_faces(directory.path());
    fs::write(
        directory.path().join("project/dist/assets/print-load.css"),
        "@font-face{font-family:Screen Evidence;src:url(https://fonts.example.test/screen.woff2)}",
    )
    .expect("print load sheet");
    fs::write(
        directory.path().join("project/dist/assets/print-plain.css"),
        "@font-face{font-family:Print Only Evidence;src:url(https://fonts.example.test/print.woff2)}",
    )
    .expect("print plain sheet");
    insert_head_fixture_markup(
        directory.path(),
        r#"<link rel="stylesheet" href="/assets/print-load.css" media="print" onload="this.onload=null;this.removeAttribute('media')"><link rel="stylesheet" href="/assets/print-plain.css" media="print"><link rel="stylesheet" href="https://styles.example.invalid/unknown.css">"#,
    );
    let cache = directory.path().join("empty-remote-cache");
    fs::create_dir_all(cache.join("entries")).expect("cache entries");
    fs::create_dir_all(cache.join("blobs")).expect("cache blobs");
    let out = directory.path().join("out/font-evidence.json");
    let (response, stderr) = run_expand_offline(directory.path(), &out, &cache, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let faces = model["documentStyle"]["fontFaces"]
        .as_array()
        .expect("font faces");
    let status = |family: &str| {
        faces
            .iter()
            .find(|face| face["family"] == family)
            .map(|face| {
                face["screenEvidence"]["status"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned()
            })
    };
    assert_eq!(
        status("Screen Evidence"),
        Some("applies".to_owned()),
        "{faces:?}"
    );
    assert_eq!(
        status("Print Only Evidence"),
        Some("does-not-apply".to_owned()),
        "{faces:?}"
    );
    assert_eq!(
        status("Unknown Sheet Evidence"),
        Some("unknown".to_owned()),
        "{faces:?}"
    );
    assert!(
        !diagnostics_with_code(&model, "screen-font-evidence-unknown").is_empty(),
        "unknown evidence is diagnosed: {}",
        model["diagnostics"]
    );
}

#[test]
fn remote_stylesheet_replays_from_the_cache_with_provenance_and_font_copies() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_remote_stylesheet_fixture(directory.path());
    let cache = directory.path().join("remote-cache");
    let sheet = ".runtime-order-target { font-size: 31px; }\n@font-face { font-family: Remote; src: url(files/remote.woff2) format(\"woff2\"); }";
    let sheet_sha = seed_remote_cache(
        &cache,
        REMOTE_SHEET,
        "text/css; charset=utf-8",
        sheet.as_bytes(),
    );
    let font = [b"wOF2".as_slice(), &[7u8; 64]].concat();
    let font_sha = seed_remote_cache(&cache, REMOTE_FONT, "font/woff2", &font);
    let out = directory.path().join("out/remote-sheet.json");
    let cascade = directory.path().join("remote-cascade.json");
    let (response, stderr) = run_expand_offline(
        directory.path(),
        &out,
        &cache,
        &[
            "--cascade-report",
            cascade.to_str().expect("utf-8 cascade path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    // The remote sheet is read and wins as the later sheet.
    assert_eq!(runtime_order_font_size(&out), Some(31.0));
    let report: Value =
        serde_json::from_slice(&fs::read(&cascade).expect("cascade report")).expect("cascade json");
    assert!(
        !report["rows"].to_string().contains("unreadable stylesheet"),
        "a read remote sheet is not an unknown sheet"
    );
    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let resources = model["executedDocument"]["remoteResources"]
        .as_array()
        .expect("remote resource provenance");
    let summary: Vec<(String, String, String)> = resources
        .iter()
        .map(|resource| {
            (
                resource["url"].as_str().unwrap_or_default().to_owned(),
                resource["kind"].as_str().unwrap_or_default().to_owned(),
                resource["sha256"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (REMOTE_FONT.to_owned(), "font".to_owned(), font_sha.clone()),
            (
                REMOTE_SHEET.to_owned(),
                "stylesheet".to_owned(),
                sheet_sha.clone()
            ),
        ]
    );
    assert_eq!(resources[1]["fetchedAt"], "2026-12-08T00:00:00Z");
    assert_eq!(resources[1]["contentType"], "text/css; charset=utf-8");
    // The renderer's copies sit beside the expanded model, verified by hash.
    for (sha, bytes) in [(&sheet_sha, sheet.as_bytes()), (&font_sha, font.as_slice())] {
        assert_eq!(
            fs::read(directory.path().join("out").join(format!("remote-{sha}")))
                .expect("materialized remote copy"),
            bytes
        );
    }
    assert_eq!(response["unknownSheetCount"], 0, "{response}");
    assert_eq!(response["materializedRemoteResources"], 2, "{response}");
    assert!(diagnostics_with_code(&model, "remote-resource-unavailable").is_empty());
}

#[test]
fn offline_remote_stylesheet_without_a_cache_entry_stays_unknown_with_its_reason() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_remote_stylesheet_fixture(directory.path());
    let cache = directory.path().join("empty-cache");
    let out = directory.path().join("offline-sheet.json");
    let (response, stderr) = run_expand_offline(directory.path(), &out, &cache, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["unknownSheetCount"], 1, "{response}");
    // The unread sheet could override the local winner, so it is not proven.
    assert_eq!(runtime_order_font_size(&out), None);
    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let unavailable = diagnostics_with_code(&model, "remote-resource-unavailable");
    assert!(
        unavailable
            .iter()
            .any(|message| message.starts_with(REMOTE_SHEET) && message.contains("offline")),
        "{unavailable:?}"
    );
    assert!(model["executedDocument"]["remoteResources"].is_null());
    assert!(
        model["builtCssCascade"]["unknownSheets"]
            .to_string()
            .contains("offline"),
        "the unknown sheet keeps the offline reason: {}",
        model["builtCssCascade"]["unknownSheets"]
    );
}

#[test]
fn same_origin_and_inline_remote_fonts_replay_bind_and_measure_offline() {
    use sha2::{Digest, Sha256};
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    let linked_css = format!(
        "@font-face{{font-family:\"Linked Remote\";src:url(\"{LINKED_REMOTE_FONT}\") format(\"truetype\")}}\n.linked-remote{{font-family:\"Linked Remote\",sans-serif;font-size:10px}}"
    );
    let inline_css = format!(
        "@font-face{{font-family:\"Inline Remote\";src:url(\"{INLINE_REMOTE_FONT}\") format(\"truetype\")}}\n.inline-remote{{font-family:\"Inline Remote\",sans-serif;font-size:10px}}"
    );
    write_fixture(
        root,
        &runtime_style_script(
            r#"
const target = document.createElement('div');
const linked = document.createElement('span');
linked.setAttribute('class', 'linked-remote');
linked.textContent = 'linked remote text';
const inline = document.createElement('span');
inline.setAttribute('class', 'inline-remote');
inline.textContent = 'inline remote text';
target.appendChild(linked);
target.appendChild(inline);
window.__duiTarget = target;
"#,
        ),
    );
    fs::write(root.join("project/dist/assets/linked.css"), &linked_css).expect("linked css");
    insert_head_fixture_markup(
        root,
        &format!(
            "<link rel=\"stylesheet\" href=\"/assets/linked.css\"><style>{inline_css}</style>"
        ),
    );

    let cache = root.join("remote-cache");
    let linked_font = generated_sfnt(300);
    let inline_font = generated_sfnt(400);
    let linked_sha = seed_remote_cache(&cache, LINKED_REMOTE_FONT, "font/ttf", &linked_font);
    let inline_sha = seed_remote_cache(&cache, INLINE_REMOTE_FONT, "font/ttf", &inline_font);
    let linked_sheet_sha = format!("{:x}", Sha256::digest(linked_css.as_bytes()));
    let inline_sheet_sha = format!("{:x}", Sha256::digest(inline_css.as_bytes()));
    let model_path = root.join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("source model")).expect("model json");
    let location =
        serde_json::json!({"file":"src/routes/login.tsx","line":1,"column":1,"start":0,"end":1});
    let face = |family: &str,
                url: &str,
                stylesheet: &str,
                stylesheet_sha: &str,
                sha256: &str,
                bytes: usize| {
        serde_json::json!({
            "id": format!("{stylesheet}#font-face-0"),
            "family": family,
            "stylesheet": stylesheet,
            "stylesheetSha256": stylesheet_sha,
            "sources": [{
                "kind":"external",
                "url": url,
                "format":"truetype",
                "asset": format!("asset-{sha256}.ttf"),
                "sha256": sha256,
                "bytes": bytes,
                "retrievedUrl": url
            }],
            "origin":"syntax",
            "location": location,
        })
    };
    model["documentStyle"] = serde_json::json!({
        "fontFaces": [
            face(
                "Linked Remote",
                LINKED_REMOTE_FONT,
                "dist/assets/linked.css",
                &linked_sheet_sha,
                &linked_sha,
                linked_font.len(),
            ),
            face(
                "Inline Remote",
                INLINE_REMOTE_FONT,
                "inline",
                &inline_sheet_sha,
                &inline_sha,
                inline_font.len(),
            ),
        ]
    });
    fs::write(&model_path, serde_json::to_vec(&model).expect("model json"))
        .expect("source model with font faces");

    let out = root.join("same-output/expanded.json");
    let (response, stderr) = run_expand_offline(root, &out, &cache, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let expanded = read_expanded(&out);
    let resources = expanded["executedDocument"]["remoteResources"]
        .as_array()
        .expect("remote resources");
    for (url, sha) in [
        (LINKED_REMOTE_FONT, &linked_sha),
        (INLINE_REMOTE_FONT, &inline_sha),
    ] {
        assert!(
            resources.iter().any(|resource| {
                resource["kind"] == "font"
                    && resource["url"] == url
                    && resource["sha256"] == sha.as_str()
                    && resource["finalUrl"] == url
            }),
            "missing provenance for {url}: {resources:?}"
        );
    }
    assert!(
        diagnostics_with_code(&expanded, "remote-resource-unavailable").is_empty(),
        "{}",
        expanded["diagnostics"]
    );
    for (family, sha, bytes) in [
        ("Linked Remote", &linked_sha, linked_font.len()),
        ("Inline Remote", &inline_sha, inline_font.len()),
    ] {
        let face = expanded["documentStyle"]["fontFaces"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|face| face["family"] == family)
            .expect("font face");
        assert_eq!(face["screenEvidence"]["status"], "applies", "{face}");
        assert_eq!(face["sources"][0]["sha256"], sha.as_str(), "{face}");
        assert_eq!(face["sources"][0]["bytes"], bytes as u64, "{face}");
        assert_eq!(
            face["sources"][0]["retrievedUrl"],
            face["sources"][0]["url"]
        );
        let asset = face["sources"][0]["asset"].as_str().expect("asset");
        let expected: &[u8] = if family == "Linked Remote" {
            &linked_font
        } else {
            &inline_font
        };
        assert_eq!(
            fs::read(out.parent().expect("output directory").join(asset))
                .expect("materialized font")
                .as_slice(),
            expected
        );
    }

    let tree = root.join("same-output/tree.json");
    let layout = Command::new(env!("CARGO_BIN_EXE_dui"))
        .env("DUI_REMOTE_CACHE", &cache)
        .arg("layout-boxes")
        .arg(&out)
        .arg("--component")
        .arg("src/routes/login.tsx#LoginCard")
        .arg("--tree-out")
        .arg(&tree)
        .output()
        .expect("layout boxes runs");
    assert!(
        layout.status.success(),
        "layout failed: {}",
        String::from_utf8_lossy(&layout.stderr)
    );
    let layout: Value = serde_json::from_slice(&layout.stdout).expect("layout json");
    assert!(
        layout["fontAdvances"]["archivedRuns"]
            .as_u64()
            .is_some_and(|count| count > 0),
        "{layout}"
    );
    assert!(
        layout["fontAdvances"]["estimatedByReason"]
            .get("unavailable-asset")
            .is_none(),
        "{layout}"
    );
}

#[test]
fn remote_non_css_response_is_refused_as_a_stylesheet() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_remote_stylesheet_fixture(directory.path());
    let cache = directory.path().join("remote-cache");
    seed_remote_cache(
        &cache,
        REMOTE_SHEET,
        "text/plain",
        b".runtime-order-target { font-size: 31px; }",
    );
    let out = directory.path().join("refused-remote.json");
    let (response, stderr) = run_expand_offline(directory.path(), &out, &cache, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["unknownSheetCount"], 0, "{response}");
    // A cross-origin text/plain response is never a stylesheet, in any document mode.
    assert_eq!(runtime_order_font_size(&out), Some(11.0));
    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let failed = diagnostics_with_code(&model, "stylesheet-load-failed");
    assert!(
        failed
            .iter()
            .any(|message| message.contains(REMOTE_SHEET) && message.contains("not text/css")),
        "{failed:?}"
    );
}

#[test]
fn remote_untyped_stylesheet_stays_unknown_on_executed_path() {
    for (label, content_type, expected_description) in [
        ("absent", None, "no content type"),
        ("empty", Some(""), "empty content type"),
        (
            "x-unknown",
            Some("application/x-unknown-content-type"),
            "application/x-unknown-content-type",
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_remote_stylesheet_fixture(directory.path());
        let cache = directory.path().join("remote-cache");
        seed_remote_cache_typed(
            &cache,
            REMOTE_SHEET,
            content_type,
            b".runtime-order-target { font-size: 31px; }",
        );
        let out = directory.path().join(format!("untyped-{label}.json"));
        let (response, stderr) = run_expand_offline(directory.path(), &out, &cache, &[]);
        assert_eq!(response["status"], "ok", "{label}: {stderr} {response}");
        assert_eq!(response["unknownSheetCount"], 1, "{label}: {response}");
        // Chrome still applies an untyped stylesheet, so dui must neither prove the
        // earlier local winner nor guess rules from the untyped sheet.
        assert_eq!(runtime_order_font_size(&out), None, "{label}");
        let model: Value = serde_json::from_slice(&fs::read(&out).expect("expanded output"))
            .expect("expanded json");
        assert!(
            diagnostics_with_code(&model, "stylesheet-load-failed").is_empty(),
            "{label}: untyped response is not a proven refusal: {}",
            model["diagnostics"]
        );
        let unknown = model["builtCssCascade"]["unknownSheets"]
            .as_array()
            .expect("unknownSheets array");
        assert!(
            unknown.iter().any(|sheet| {
                sheet["href"] == REMOTE_SHEET
                    && sheet["reason"].as_str().is_some_and(|reason| {
                        reason.contains("content type is not proven")
                            && reason.contains(expected_description)
                    })
            }),
            "{label}: {unknown:?}"
        );
        assert!(
            model["executedDocument"]["remoteResources"]
                .as_array()
                .is_some_and(|resources| resources
                    .iter()
                    .any(|resource| resource["url"] == REMOTE_SHEET)),
            "{label}: provenance recorded: {}",
            model["executedDocument"]
        );
    }
}

#[test]
fn remote_untyped_import_leaves_owning_sheet_unknown_while_text_plain_is_refused() {
    let write_import_fixture = |root: &Path| {
        write_fixture(root, &runtime_target_script(""));
        fs::write(
            root.join("project/dist/assets/first.css"),
            format!(
                r#"@import url("{REMOTE_SHEET}");
.runtime-order-target {{ font-size: 11px; }}"#
            ),
        )
        .expect("first css with remote import");
        insert_head_fixture_markup(root, r#"<link rel="stylesheet" href="/assets/first.css">"#);
    };

    for (label, content_type, expected_description) in [
        ("absent", None, "no content type"),
        ("empty", Some(""), "empty content type"),
        (
            "x-unknown",
            Some("application/x-unknown-content-type"),
            "application/x-unknown-content-type",
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_import_fixture(directory.path());
        let cache = directory.path().join("remote-cache");
        seed_remote_cache_typed(
            &cache,
            REMOTE_SHEET,
            content_type,
            b".runtime-order-target { font-size: 31px; }",
        );
        let out = directory
            .path()
            .join(format!("untyped-import-{label}.json"));
        let (response, stderr) = run_expand_offline(directory.path(), &out, &cache, &[]);
        assert_eq!(response["status"], "ok", "{label}: {stderr} {response}");
        assert_eq!(response["unknownSheetCount"], 1, "{label}: {response}");
        assert_eq!(runtime_order_font_size(&out), None, "{label}");
        let model: Value = serde_json::from_slice(&fs::read(&out).expect("expanded output"))
            .expect("expanded json");
        assert!(
            diagnostics_with_code(&model, "stylesheet-load-failed").is_empty(),
            "{label}: {}",
            model["diagnostics"]
        );
        let unknown = model["builtCssCascade"]["unknownSheets"]
            .as_array()
            .expect("unknownSheets array");
        assert!(
            unknown.iter().any(|sheet| {
                sheet["href"]
                    .as_str()
                    .is_some_and(|href| href.ends_with("/assets/first.css"))
                    && sheet["reason"].as_str().is_some_and(|reason| {
                        reason.contains(REMOTE_SHEET)
                            && reason.contains("content type is not proven")
                            && reason.contains(expected_description)
                    })
            }),
            "{label}: {unknown:?}"
        );
    }

    let directory = tempfile::tempdir().expect("tempdir");
    write_import_fixture(directory.path());
    let cache = directory.path().join("remote-cache");
    seed_remote_cache(
        &cache,
        REMOTE_SHEET,
        "text/plain",
        b".runtime-order-target { font-size: 31px; }",
    );
    let out = directory.path().join("refused-import.json");
    let (response, stderr) = run_expand_offline(directory.path(), &out, &cache, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["unknownSheetCount"], 0, "{response}");
    assert_eq!(runtime_order_font_size(&out), Some(11.0));
}
