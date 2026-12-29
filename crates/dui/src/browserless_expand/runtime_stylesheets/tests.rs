use super::{
    apply_runtime_stylesheet_cascade, runtime_sheet_import_gap, runtime_stylesheet_cascade,
};
use crate::browserless_expand::{
    font_faces::annotate_screen_font_face_evidence, hashing::sha256_hex,
};
use dui_core::source_model::{self as sm, SourceModel};
use serde_json::{Map, json};

#[test]
fn a_bracketed_unquoted_font_url_does_not_hide_later_sheets() {
    let execution = json!({
        "stylesheets":[
            {"kind":"style","status":"readable",
             "cssText":"@font-face{src:url(/f/G[wght].ttf) format('truetype');font-family:G}"},
            {"kind":"style","status":"readable","cssText":".a{text-align:center}"}
        ]
    });
    let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
        panic!("sheets create the execution cascade")
    };
    assert!(
        table.unknown_sheets.is_empty(),
        "{:?}",
        table.unknown_sheets
    );
    assert_eq!(table.rules.len(), 1);
    assert_eq!(table.rules[0].selector, ".a");
    assert!(table.rules[0].match_limits.is_empty());
    assert_eq!(
        table.rules[0].declarations[0].from.location.file,
        "browserless-runtime-stylesheet/0001-style.css"
    );
}

#[test]
fn a_property_name_with_a_space_costs_only_its_own_declaration() {
    let execution = json!({
        "stylesheets":[
            {"kind":"link","status":"readable","href":"/a.css","cssText":".a{color:red}"},
            {"kind":"style","status":"readable",
             "cssText":" [data-chart=c] {\n\t--color-Organic Search: red;\n\t--color-Direct: blue;\n}\n.dark [data-chart=c] {\n\t--color-Organic Search: red;\n\t--color-Direct: blue;\n}"}
        ]
    });
    let Some((table, drops)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
        panic!("sheets create the execution cascade")
    };
    assert!(
        table.unknown_sheets.is_empty(),
        "{:?}",
        table.unknown_sheets
    );
    let read: Vec<_> = table
        .rules
        .iter()
        .map(|rule| {
            assert!(rule.match_limits.is_empty(), "{:?}", rule.match_limits);
            let names = rule
                .declarations
                .iter()
                .map(|one| one.css_property.as_str());
            (rule.selector.as_str(), names.collect::<Vec<_>>())
        })
        .collect();
    assert_eq!(
        read,
        [
            (".a", vec!["color"]),
            ("[data-chart=c]", vec!["--color-Direct"]),
            (".dark [data-chart=c]", vec!["--color-Direct"]),
        ]
    );
    assert_eq!(drops.len(), 2, "{drops:?}");
    assert!(
        drops[0].message.starts_with(
            "browserless-runtime-stylesheet/0001-style.css:2:2: --color-Organic Search: red"
        ),
        "{}",
        drops[0].message
    );
}

#[test]
fn a_sheet_that_ends_inside_something_open_is_unknown_and_leaves_the_next_ones_alone() {
    for first in [".a{color:red", "/* open", "@media print{.a{color:red}"] {
        let execution = json!({
            "stylesheets":[
                {"kind":"style","status":"readable","cssText":first},
                {"kind":"link","status":"readable","href":"/b.css","cssText":".b{text-align:center}"},
                {"kind":"style","status":"readable","cssText":".c{color:blue}"}
            ]
        });
        let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
            panic!("sheets create the execution cascade")
        };
        let positions: Vec<_> = table.unknown_sheets.iter().map(|s| s.position).collect();
        assert_eq!(positions, [0], "{first}");
        assert!(table.unknown_sheets[0].reason.starts_with("css-parse:"));
        for selector in [".b", ".c"] {
            let rule = table.rules.iter().find(|rule| rule.selector == selector);
            assert!(
                rule.is_some_and(|rule| rule.match_limits.is_empty()),
                "{first}: {selector}"
            );
        }
    }
    let balanced = json!({
        "stylesheets":[
            {"kind":"style","status":"readable","cssText":".a{color:red}"},
            {"kind":"style","status":"readable","cssText":".b{text-align:center}"}
        ]
    });
    let Some((table, _)) = runtime_stylesheet_cascade(&balanced, &Map::new()) else {
        panic!("sheets create the execution cascade")
    };
    assert!(table.unknown_sheets.is_empty());
}

#[test]
fn unmodified_initial_style_uses_exact_document_text() {
    let execution = json!({
        "stylesheets":[{
            "kind":"style",
            "status":"readable",
            "initial":true,
            "runtimeModified":false,
            "cssText":".x { font-size: 12px; }",
            "initialText":".x { font-size:   12px; }"
        }]
    });
    let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
        panic!("initial sheet creates the execution cascade")
    };
    assert_eq!(table.rules.len(), 1);
    assert_eq!(
        table.rules[0].declarations[0].from.text,
        "font-size:   12px;"
    );
}

#[test]
fn a_read_remote_sheet_replaces_the_map_time_unread_marker() {
    let directory = tempfile::tempdir().expect("tempdir");
    let project = directory.path();
    std::fs::create_dir_all(project.join("dist")).expect("dist");
    std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
    let remote = "https://fonts.example.invalid/f.css";
    let mut model: SourceModel = serde_json::from_value(json!({
        "schemaVersion":1,
        "extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax",
            "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
        "components":[{
            "id":"root","name":"root",
            "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
            "root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}
        }],
        "documentStyle":{
            "externalStylesheets":[remote],
            "styleEvidence":[{
                "screen":"route:/",
                "observed":["stylesheet-link"],
                "unreadableStylesheets":[{"href":remote,"reason":"external stylesheet rules are unavailable without fetching"}]
            }]
        }
    }))
    .expect("valid test source model");
    let execution = json!({
        "stylesheets":[
            {"kind":"link","status":"readable","initial":true,"media":"",
             "href":remote,"resolvedHref":remote,"source":"remote-resource",
             "cssText":"@font-face{font-family:A;src:url(a.woff2)}"}
        ]
    });
    apply_runtime_stylesheet_cascade(
        &mut model,
        &execution,
        project,
        &project.join("dist/index.html"),
        runtime_stylesheet_cascade(&execution, &Map::new()),
        1440.0,
        Some(920.0),
    );
    let document = model.document_style.as_ref().expect("document style");
    assert!(document.external_stylesheets.is_empty());
    let evidence = &document.style_evidence[0];
    assert!(evidence.unreadable_stylesheets.is_empty(), "{evidence:?}");
    assert_eq!(evidence.readable_stylesheets.len(), 1);
    assert_eq!(
        evidence.readable_stylesheets[0].href.as_deref(),
        Some(remote)
    );
    let table = model.built_css_cascade.as_ref().expect("runtime cascade");
    assert!(table.unknown_sheets.is_empty());
}

#[test]
fn executed_sheets_replace_static_readable_evidence_and_report_failed_loads() {
    let directory = tempfile::tempdir().expect("tempdir");
    let project = directory.path();
    std::fs::create_dir_all(project.join("dist/assets")).expect("assets");
    std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
    std::fs::write(project.join("dist/assets/app.css"), ".x{}").expect("css");
    let mut model: SourceModel = serde_json::from_value(json!({
        "schemaVersion":1,
        "extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax",
            "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
        "components":[{
            "id":"root","name":"root",
            "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
            "root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}
        }],
        "documentStyle":{"styleEvidence":[{
            "screen":"route:/",
            "observed":["stylesheet-link"],
            "readableStylesheets":[{"file":"assets/app.css"}]
        }]}
    }))
    .expect("valid test source model");
    let execution = json!({
        "stylesheets":[
            {"kind":"link","status":"readable","initial":true,"media":"",
             "href":"/assets/app.css","resolvedHref":"https://dui.local/assets/app.css",
             "file":project.join("dist/assets/app.css").to_string_lossy(),
             "cssText":".x{}"},
            {"kind":"link","status":"failed","initial":true,"media":"print",
             "href":"/assets/face.ttf","resolvedHref":"https://dui.local/assets/face.ttf",
             "contentType":"font/ttf",
             "reason":"stylesheet https://dui.local/assets/face.ttf is served as font/ttf, not text/css"}
        ]
    });
    apply_runtime_stylesheet_cascade(
        &mut model,
        &execution,
        project,
        &project.join("dist/index.html"),
        runtime_stylesheet_cascade(&execution, &Map::new()),
        1440.0,
        Some(920.0),
    );
    let document = model.document_style.as_ref().expect("document style");
    let evidence = &document.style_evidence[0];
    assert_eq!(
        evidence.readable_stylesheets,
        vec![sm::ReadableStylesheet {
            href: Some("https://dui.local/assets/app.css".into()),
            file: Some("dist/assets/app.css".into()),
            cascade_file: Some("browserless-runtime-stylesheet/0000-link.css".into()),
            source_start: None,
            source_end: None,
        }],
        "the executed document's sheet replaces the static entry"
    );
    assert!(
        evidence.unreadable_stylesheets.is_empty(),
        "a failed load is not incomplete evidence: {evidence:?}"
    );
    let table = model.built_css_cascade.as_ref().expect("runtime cascade");
    assert!(table.unknown_sheets.is_empty());
    let failed: Vec<_> = model
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "stylesheet-load-failed")
        .collect();
    assert_eq!(failed.len(), 1);
    assert!(
        failed[0]
            .message
            .contains("https://dui.local/assets/face.ttf")
    );
    assert!(failed[0].message.contains("font/ttf"));
}

#[test]
fn unreadable_sheets_become_positioned_unknown_candidates() {
    let execution = json!({
        "stylesheets":[
            {"kind":"link","status":"unreadable","media":"print",
             "href":"https://styles.example.invalid/a.css",
             "reason":"stylesheet link does not resolve"},
            {"kind":"link","status":"failed","media":"",
             "href":"https://styles.example.invalid/b.css"},
            {"kind":"link","status":"unreadable","disabled":true,"media":"",
             "href":"https://styles.example.invalid/c.css"},
            {"kind":"style","status":"unreadable","media":"(max-width: 600px)",
             "reason":"no CSSOM sheet"},
            {"kind":"style","status":"readable","cssText":".x { color: red; }"},
            {"kind":"style","status":"readable",
             "unsupportedReason":"@import in a runtime stylesheet cannot be resolved",
             "media":"(min-width: 10px)",
             "cssText":".y { color: blue; }"}
        ]
    });
    let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
        panic!("sheets create the execution cascade")
    };
    // Readable rules still enter the table, including the readable part of a sheet
    // whose import is unknown.
    assert_eq!(table.rules.len(), 2);
    let unknown: Vec<_> = table
        .unknown_sheets
        .iter()
        .map(|sheet| (sheet.position, sheet.when.len()))
        .collect();
    // The failed and the disabled sheet contribute no rules. A link whose load is
    // still pending and a sheet with a pending import are not bounded by `media`.
    assert_eq!(unknown, vec![(0, 0), (3, 1), (5, 0)]);
    assert_eq!(
        table.unknown_sheets[0].href.as_deref(),
        Some("https://styles.example.invalid/a.css")
    );
    assert!(table.match_limits.is_empty());
}

#[test]
fn stylesheet_imports_resolve_through_the_remote_resources_the_executor_received() {
    let sheet = url::Url::parse("https://dui.local/assets/app.css").expect("sheet url");
    let remote = json!({
        "https://fonts.example.invalid/fonts.css": {
            "status": "fetched", "contentType": "text/css; charset=utf-8",
            "finalUrl": "https://fonts.example.invalid/v2/fonts.css",
            "body": "@import \"nested.css\";@font-face{font-family:A;src:url(a.woff2)}"
        },
        "https://fonts.example.invalid/v2/nested.css": {
            "status": "fetched", "contentType": "text/css",
            "body": "@font-face{font-family:B;src:url(b.woff2)}"
        },
        "https://cdn.example.invalid/rules.css": {
            "status": "fetched", "contentType": "text/css", "body": ".x{color:red}"
        },
        "https://cdn.example.invalid/image.css": {
            "status": "fetched", "contentType": "image/png", "body": ""
        },
        "https://cdn.example.invalid/plain.css": {
            "status": "fetched", "contentType": "text/plain", "body": "", "stylesheetRefused": true
        },
        "https://cdn.example.invalid/absent.css": {
            "status": "fetched", "contentType": null, "body": "", "stylesheetRefused": false
        },
        "https://cdn.example.invalid/empty.css": {
            "status": "fetched", "contentType": "", "body": "", "stylesheetRefused": false
        },
        "https://cdn.example.invalid/unknown.css": {
            "status": "fetched", "contentType": "application/x-unknown-content-type", "body": "", "stylesheetRefused": false
        },
        "https://cdn.example.invalid/offline.css": {
            "status": "unavailable", "reason": "offline: the remote resource cache has no copy"
        }
    });
    let remote = remote.as_object().expect("remote map");
    let gap =
        |css: &str| runtime_sheet_import_gap(Some(&sheet), "sheet.css", css, remote, 0, &mut false);
    // A fetched font-only import (and its own import, resolved against its final URL)
    // contributes no cascade rule.
    assert_eq!(
        gap("@import \"https://fonts.example.invalid/fonts.css\";.x{color:red}"),
        None
    );
    // A browser refuses a declared cross-origin non-CSS response: no rules.
    assert_eq!(
        gap("@import url(https://cdn.example.invalid/image.css);"),
        None
    );
    assert_eq!(
        gap("@import url(https://cdn.example.invalid/plain.css);"),
        None
    );
    // Untyped responses are not proven refusals because Chrome still applies them,
    // so they leave the owning sheet unknown with their precise reason.
    for (url, expected_label) in [
        ("https://cdn.example.invalid/absent.css", "no content type"),
        (
            "https://cdn.example.invalid/empty.css",
            "empty content type",
        ),
        (
            "https://cdn.example.invalid/unknown.css",
            "application/x-unknown-content-type",
        ),
    ] {
        let reason = gap(&format!("@import url({url});"))
            .unwrap_or_else(|| panic!("{url} must leave the owning sheet unknown"));
        assert!(
            reason.contains("content type is not proven") && reason.contains(expected_label),
            "{url}: {reason}"
        );
    }
    assert!(
        gap("@import \"https://cdn.example.invalid/rules.css\";")
            .is_some_and(|reason| reason.contains("does not place"))
    );
    assert!(
        gap("@import \"https://cdn.example.invalid/offline.css\";")
            .is_some_and(|reason| reason.contains("offline"))
    );
    // Unread imports, remote or local, stay unresolved.
    assert!(gap("@import \"https://elsewhere.example.invalid/x.css\";").is_some());
    assert!(gap("@import \"./missing.css\";.x{color:red}").is_some());
    assert_eq!(
        gap("/* @import is not a statement here */.x{color:red}"),
        None
    );
}

#[test]
fn screen_font_evidence_follows_settled_media_and_load_outcome() {
    let cases = [
        (
            "selected dark preference applies",
            "readable",
            "(prefers-color-scheme:dark)",
            sm::FontFaceScreenApplicability::Applies,
        ),
        (
            "opposite preference excludes the sheet",
            "readable",
            "(prefers-color-scheme:light)",
            sm::FontFaceScreenApplicability::DoesNotApply,
        ),
        (
            "a print sheet whose executed load handler made it screen-applicable",
            "readable",
            "",
            sm::FontFaceScreenApplicability::Applies,
        ),
        (
            "a print-only sheet with no handler",
            "readable",
            "print",
            sm::FontFaceScreenApplicability::DoesNotApply,
        ),
        (
            "a sheet whose load outcome is unknown",
            "unreadable",
            "",
            sm::FontFaceScreenApplicability::Unknown,
        ),
    ];
    for (label, status, media, applicability) in cases {
        let directory = tempfile::tempdir().expect("tempdir");
        let project = directory.path();
        std::fs::create_dir_all(project.join("dist")).expect("dist");
        std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
        let remote = "https://styles.example.invalid/face.css";
        let mut model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
            "components":[{
                "id":"root","name":"root",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                "root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}
            }],
            "documentStyle":{"fontFaces":[{
                "id":format!("{remote}#font-face-0"),
                "family":"Evidence Face",
                "stylesheet":remote,
                "sources":[{"kind":"external","url":"https://styles.example.invalid/face.woff2"}],
                "origin":"syntax",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}
            }]}
        }))
        .expect("valid test source model");
        let execution = json!({
            "preferredColorScheme":"dark",
            "stylesheets":[{
                "kind":"link","status":status,"initial":true,"media":media,
                "href":remote,"resolvedHref":remote,
                "reason":"offline: the remote resource cache has no copy",
                "cssText":"@font-face{font-family:Evidence Face;src:url(face.woff2)}"
            }]
        });
        apply_runtime_stylesheet_cascade(
            &mut model,
            &execution,
            project,
            &project.join("dist/index.html"),
            runtime_stylesheet_cascade(&execution, &Map::new()),
            1440.0,
            Some(920.0),
        );
        let faces = &model
            .document_style
            .as_ref()
            .expect("document style")
            .font_faces;
        assert_eq!(faces.len(), 1, "{label}: the font fact stays in the model");
        assert_eq!(
            faces[0]
                .screen_evidence
                .as_ref()
                .map(|evidence| evidence.status),
            Some(applicability),
            "{label}"
        );
        assert_eq!(
            model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "screen-font-evidence-unknown"),
            applicability == sm::FontFaceScreenApplicability::Unknown,
            "{label}: diagnostic state"
        );
        let table = model.built_css_cascade.as_ref().expect("runtime cascade");
        if status == "unreadable" {
            assert_eq!(table.unknown_sheets.len(), 1, "{label}");
        } else {
            assert!(table.unknown_sheets.is_empty(), "{label}");
        }
    }
}

#[test]
fn settled_media_from_executed_sheet_events_is_a_fact_not_an_unknown() {
    let execution = json!({
        "stylesheets": [
            {"kind":"link","status":"readable","media":"",
             "href":"https://fonts.example.invalid/f.css",
             "cssText":"@font-face{font-family:A;src:url(a.woff2)}"},
            {"kind":"link","status":"readable","media":"print",
             "href":"https://cdn.example.invalid/r.css",
             "cssText":".x{color:red}"},
            {"kind":"style","status":"readable","cssText":".y{color:blue}"}
        ]
    });
    let Some((table, _)) = runtime_stylesheet_cascade(&execution, &Map::new()) else {
        panic!("sheets create the execution cascade")
    };
    // The first link's handler ran in the worker and removed `media`; the second stayed
    // print-only. Neither fact is an unknown sheet. The cascade still contains the
    // print-bound rule so media evaluation can answer no without guessing.
    assert!(
        table.unknown_sheets.is_empty(),
        "{:?}",
        table.unknown_sheets
    );
    assert_eq!(table.rules.len(), 2);
}

#[test]
fn a_proven_constituent_is_represented_by_its_exact_executed_container() {
    let directory = tempfile::tempdir().expect("tempdir");
    let project = directory.path();
    std::fs::create_dir_all(project.join("dist")).expect("dist");
    std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
    let part = "@font-face{font-family:Contained;src:url(face.woff2)}\n";
    let rest = ".x{color:red}\n";
    let combined = format!("{part}{rest}");
    let part_sha = sha256_hex(part.as_bytes());
    let combined_sha = sha256_hex(combined.as_bytes());
    let mut model: SourceModel = serde_json::from_value(json!({
        "schemaVersion":1,
        "extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax",
            "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
        "components":[{
            "id":"root","name":"root",
            "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
            "root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}
        }],
        "documentStyle":{
            "stylesheetContainers":[{
                "stylesheet":"dist/assets/part.css",
                "stylesheetSha256":part_sha,
                "artifact":"dist/assets/combined.css",
                "artifactSha256":combined_sha
            }],
            "fontFaces":[{
                "id":"dist/assets/part.css#font-face-0",
                "family":"Contained",
                "stylesheet":"dist/assets/part.css",
                "sources":[{"kind":"external","url":"https://fonts.example.test/contained.woff2"}],
                "origin":"syntax",
                "location":{"file":"dist/assets/part.css","line":1,"column":1,"start":0,"end":10}
            }]
        }
    }))
    .expect("valid test source model");
    let execution = json!({
        "stylesheets":[{
            "kind":"link","status":"readable","initial":true,"media":"",
            "href":"/assets/combined.css","resolvedHref":"https://dui.local/assets/combined.css",
            "cssText":combined
        }]
    });
    apply_runtime_stylesheet_cascade(
        &mut model,
        &execution,
        project,
        &project.join("dist/index.html"),
        runtime_stylesheet_cascade(&execution, &Map::new()),
        1440.0,
        Some(920.0),
    );
    let face = &model
        .document_style
        .as_ref()
        .expect("document style")
        .font_faces[0];
    assert_eq!(
        face.screen_evidence
            .as_ref()
            .map(|evidence| &evidence.status),
        Some(&sm::FontFaceScreenApplicability::Applies),
        "exact container bytes represent the proven constituent"
    );
}

#[test]
fn an_exact_font_rule_and_asset_in_executed_output_represents_the_face() {
    let directory = tempfile::tempdir().expect("tempdir");
    let project = directory.path();
    std::fs::create_dir_all(project.join("dist")).expect("dist");
    std::fs::create_dir_all(project.join("mirror")).expect("mirror");
    std::fs::write(project.join("dist/index.html"), "<!doctype html>").expect("html");
    let font_bytes = b"wOF2fixture";
    std::fs::write(project.join("mirror/font.woff2"), font_bytes).expect("font");
    let font_sha = sha256_hex(font_bytes);
    let css = "@font-face{font-family:Transform;unicode-range:U+00-FF,U+100-1FF;src:url(font.woff2) format(\"woff2\")}.compiled_class{color:red}";
    std::fs::write(project.join("mirror/sheet.css"), css).expect("sheet");
    let mut model: SourceModel = serde_json::from_value(json!({
        "schemaVersion":1,"extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "screens":[{"id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}],
        "components":[{"id":"root","name":"root","location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},"root":{"kind":"text","id":"root@0","parts":[{"kind":"literal","value":"test"}],"location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1}}}],
        "documentStyle":{"fontFaces":[{
            "id":"owner#font-face-0","family":"Transform","unicodeRange":"U+00-FF, U+100-1FF",
            "stylesheet":"dist/assets/owner.css",
            "sources":[{"kind":"asset","path":"dist/assets/font.woff2","asset":"asset-test.woff2","sha256":font_sha,"bytes":11,"format":"woff2"}],
            "origin":"syntax","location":{"file":"dist/assets/owner.css","line":1,"column":1,"start":0,"end":10}
        }]}
    })).expect("valid test source model");
    let execution = json!({"stylesheets":[{
        "kind":"link","status":"readable","initial":true,"media":"",
        "href":"/sheet.css","resolvedHref":"https://dui.local/sheet.css",
        "file":project.join("mirror/sheet.css").to_string_lossy(),"cssText":css
    }]});
    apply_runtime_stylesheet_cascade(
        &mut model,
        &execution,
        project,
        &project.join("dist/index.html"),
        runtime_stylesheet_cascade(&execution, &Map::new()),
        1440.0,
        Some(920.0),
    );
    let face = &model
        .document_style
        .as_ref()
        .expect("document style")
        .font_faces[0];
    assert_eq!(
        face.screen_evidence
            .as_ref()
            .map(|evidence| &evidence.status),
        Some(&sm::FontFaceScreenApplicability::Applies)
    );
    // A static match cannot carry over to another public namespace merely
    // because the sheet and file happen to be present under the old path.
    let mut mounted = execution;
    mounted["input"] = json!({"root": project.join("mirror"), "baseUrl":"https://dui.local/", "assetPrefix":"/app/"});
    for (href, expected) in [
        (
            "https://dui.local/sheet.css",
            sm::FontFaceScreenApplicability::Unknown,
        ),
        (
            "https://dui.local/app/sheet.css",
            sm::FontFaceScreenApplicability::Applies,
        ),
    ] {
        mounted["stylesheets"][0]["resolvedHref"] = json!(href);
        annotate_screen_font_face_evidence(
            &mut model,
            &mounted,
            project,
            &project.join("dist/index.html"),
            1440.0,
            Some(920.0),
        );
        let faces = &model
            .document_style
            .as_ref()
            .expect("document style")
            .font_faces;
        assert_eq!(
            faces[0].screen_evidence.as_ref().map(|ev| &ev.status),
            Some(&expected)
        );
    }
}

#[test]
fn stylesheets_that_stayed_the_same_are_not_read_again() {
    let execution = |css: &str| {
        json!({"stylesheets": [
            {"kind": "style", "status": "readable", "media": "", "cssText": css},
        ]})
    };
    let known = super::KnownStylesheets::default();
    let remote = Map::new();
    for css in [".a{color:red}", ".a{color:red}", ".a{color:blue}"] {
        let execution = execution(css);
        assert_eq!(
            known.read(&execution, &remote),
            runtime_stylesheet_cascade(&execution, &remote),
            "{css}"
        );
    }
}

/// A file addition can navigate a live map to a sibling directory. A
/// relative import is a different request, even with identical style nodes.
#[test]
fn unchanged_style_nodes_do_not_hide_a_new_import_gap() {
    let sheet = json!([{
        "kind":"style", "status":"readable",
        "cssText":"@import 'fonts.css'; .x{color:red}"
    }]);
    let original = json!({"settledUrl":"https://app.invalid/old/", "stylesheets":sheet});
    let moved = json!({"settledUrl":"https://app.invalid/new/", "stylesheets":sheet});
    let entries = json!({"https://app.invalid/old/fonts.css":{
        "status":"fetched", "contentType":"text/css", "body":"@font-face{font-family:A;src:local(A)}"
    }});
    let available = entries.as_object().expect("recorded responses");
    let missing = Map::new();
    let known = super::KnownStylesheets::default();
    for (execution, remote, gap) in [
        (&original, available, false),
        (&moved, available, true),
        (&original, available, false),
        (&original, &missing, true),
    ] {
        let fresh = runtime_stylesheet_cascade(execution, remote).expect("cascade");
        assert_eq!(!fresh.0.unknown_sheets.is_empty(), gap);
        assert_eq!(known.read(execution, remote), Some(fresh));
    }
}
