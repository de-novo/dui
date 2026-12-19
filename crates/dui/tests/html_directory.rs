//! The directory scope is part of the archived map, including after restart.
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

#[test]
fn direct_only_archives_the_selected_level_and_preserves_the_default() {
    let dir = tempfile::tempdir().expect("fixture");
    let project = dir.path().join("site");
    let home = dir.path().join("home");
    fs::create_dir_all(project.join("section/sub")).expect("folders");
    fs::create_dir(&home).expect("home");
    for path in [
        "index.html",
        "section/index.html",
        "section/sub/nested.html",
    ] {
        fs::write(
            project.join(path),
            "<html><head><title>Page</title></head><body><main>Content</main></body></html>",
        )
        .expect("document");
    }
    let map = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .current_dir(&project)
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env("DUI_OFFLINE", "1")
            .arg("map")
            .args(args)
            .output()
            .expect("map");
        let report = serde_json::from_slice::<Value>(&output.stdout).expect("report");
        (output.status.code(), report)
    };
    let (status, direct) = map(&[".", "--html-dir", "section", "--direct-only"]);
    assert_eq!(status, Some(0), "{direct}");
    assert_eq!(direct["browser"], Value::Null);
    assert_eq!(direct["sourceEntries"], json!(["section/index.html"]));
    assert_eq!(direct["screenDiscovery"]["htmlDirectory"], "section");
    assert_eq!(direct["screenDiscovery"]["htmlDirectoryScope"], "direct");
    let out = Path::new(direct["output"].as_str().expect("run"));
    for file in ["graph.json", "report.json"] {
        let stored: Value =
            serde_json::from_slice(&fs::read(out.join(file)).expect("read")).expect("archive");
        assert_eq!(stored["sourceEntries"], direct["sourceEntries"]);
        assert_eq!(stored["screenDiscovery"], direct["screenDiscovery"]);
    }
    let (status, recursive) = map(&["--html-dir", "section"]);
    assert_eq!(status, Some(0), "{recursive}");
    assert_eq!(
        recursive["sourceEntries"],
        json!(["section/index.html", "section/sub/nested.html"])
    );
    assert!(
        recursive["screenDiscovery"]
            .get("htmlDirectoryScope")
            .is_none()
    );
    let (status, root) = map(&["--html-dir", ".", "--direct-only"]);
    assert_eq!(status, Some(0), "{root}");
    assert_eq!(root["sourceEntries"], json!(["index.html"]));
    for args in [
        &["--direct-only"][..],
        &["--html-dir", ".", "--direct-only", "--capture"],
        &["--entry", "index.html", "--direct-only"],
        &["--html-dir", ".", "--direct-only", "--direct-only"],
    ] {
        assert_eq!(map(args).0, Some(2), "{args:?}");
    }
    assert!(!project.join(".dui").exists());
}

// Two glyphs, 1000 units per em, printable ASCII mapped to one glyph with the given advance.
fn generated_sfnt(advance: u16) -> Vec<u8> {
    let mut cmap = vec![0, 0, 0, 1, 0, 3, 0, 1, 0, 0, 0, 12, 0, 0, 1, 6, 0, 0];
    cmap.extend((0..256).map(|v| u8::from((32..127).contains(&v))));
    let [high, low] = advance.to_be_bytes();
    let mut head = vec![0; 54];
    head[18..20].copy_from_slice(&1000u16.to_be_bytes());
    let mut hhea = vec![0; 36];
    hhea[35] = 2;
    let tables = [
        (b"cmap", cmap),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", vec![0, 0, 0, 0, high, low, 0, 0]),
        (b"maxp", vec![0, 0, 80, 0, 0, 2]),
    ];
    let mut data = vec![0; 12 + 16 * tables.len()];
    data[1] = 1;
    data[5] = tables.len() as u8;
    for (i, (tag, table)) in tables.into_iter().enumerate() {
        let start = 12 + 16 * i;
        let offset = data.len() as u32;
        data[start..start + 4].copy_from_slice(tag);
        data[start + 8..start + 12].copy_from_slice(&offset.to_be_bytes());
        data[start + 12..start + 16].copy_from_slice(&(table.len() as u32).to_be_bytes());
        data.extend(table);
    }
    data
}

fn seed_remote(cache: &Path, url: &str, content_type: &str, body: &[u8]) {
    use sha2::{Digest, Sha256};
    // A font fetch is CORS-mode, so a font URL seeds the response to a request carrying
    // the document origin; offline replay finds it under the CORS cache key.
    let font_url = [".ttf", ".otf", ".woff", ".woff2"]
        .iter()
        .any(|ext| url.ends_with(ext));
    dui_built_css::remote::store(
        cache,
        &dui_built_css::remote::RemoteResource {
            url: url.to_owned(),
            final_url: url.to_owned(),
            status: 200,
            content_type: Some(content_type.to_owned()),
            access_control_allow_origin: Some("*".to_owned()),
            request_origin: font_url.then(|| dui_built_css::remote::DOCUMENT_ORIGIN.to_owned()),
            sha256: format!("{:x}", Sha256::digest(body)),
            bytes: body.to_vec(),
            fetched_at: "2026-12-08T00:00:00Z".to_owned(),
            replayed: false,
        },
    )
    .expect("seed remote cache");
}

/// Static HTML intake fetches remote font URLs declared by a local stylesheet and by inline
/// CSS through the bounded cache, binds the materialized bytes, and measures with them
/// offline. A URL without a cache copy stays evidence with the cache-miss reason.
#[test]
fn remote_font_faces_replay_offline_bind_and_measure() {
    let dir = tempfile::tempdir().expect("fixture");
    let project = dir.path().join("site");
    let home = dir.path().join("home");
    let cache = dir.path().join("cache");
    fs::create_dir_all(&project).expect("project");
    fs::create_dir(&home).expect("home");
    let linked_font = generated_sfnt(300);
    let inline_font = generated_sfnt(400);
    let linked_url = "https://cdn.example.test/fonts/linked.ttf";
    let inline_url = "https://cdn.example.test/fonts/inline.ttf";
    let missing_url = "https://cdn.example.test/fonts/missing.ttf";
    seed_remote(&cache, linked_url, "font/ttf", &linked_font);
    seed_remote(&cache, inline_url, "font/ttf", &inline_font);
    fs::write(
        project.join("style.css"),
        format!(
            r#"@font-face{{font-family:"Linked Remote";src:url("{linked_url}") format("truetype")}}
@font-face{{font-family:"Missing Remote";src:url("{missing_url}") format("truetype")}}
p{{font-family:"Linked Remote";font-size:10px}}"#
        ),
    )
    .expect("css");
    fs::write(
        project.join("index.html"),
        format!(
            r#"<!doctype html><html><head><link rel="stylesheet" href="./style.css"><style>
@font-face{{font-family:"Inline Remote";src:url("{inline_url}") format("truetype")}}
</style></head><body><main><p>mark</p></main></body></html>"#
        ),
    )
    .expect("html");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .current_dir(&project)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("DUI_OFFLINE", "1")
        .env("DUI_REMOTE_CACHE", &cache)
        .arg("map")
        .arg(".")
        .output()
        .expect("map");
    let report: Value = serde_json::from_slice(&output.stdout).expect("report");
    assert_eq!(output.status.code(), Some(0), "{report}");
    let out = Path::new(report["output"].as_str().expect("output"));
    let model: Value =
        serde_json::from_slice(&fs::read(out.join("source-model.json")).expect("model"))
            .expect("model json");
    let faces = model["documentStyle"]["fontFaces"]
        .as_array()
        .expect("faces");
    assert_eq!(faces.len(), 3, "{faces:#?}");
    for (family, url, font) in [
        ("Linked Remote", linked_url, &linked_font),
        ("Inline Remote", inline_url, &inline_font),
    ] {
        let face = faces
            .iter()
            .find(|face| face["family"] == family)
            .expect("face");
        assert_eq!(face["screenEvidence"]["status"], "applies", "{face}");
        use sha2::{Digest, Sha256};
        let sha = format!("{:x}", Sha256::digest(font));
        let source = &face["sources"][0];
        assert_eq!(source["kind"], "external", "{face}");
        assert_eq!(source["url"], url, "{face}");
        assert_eq!(source["asset"], format!("asset-{sha}.ttf"), "{face}");
        assert_eq!(source["sha256"], sha, "{face}");
        assert_eq!(source["bytes"], font.len() as u64, "{face}");
        assert_eq!(source["retrievedUrl"], url, "{face}");
        assert_eq!(
            fs::read(out.join(format!("asset-{sha}.ttf"))).expect("materialized font"),
            *font,
            "font bytes are copied beside the model"
        );
        assert!(
            model["documentStyle"]["remoteResources"]
                .as_array()
                .expect("records")
                .iter()
                .any(|record| record["kind"] == "font"
                    && record["url"] == url
                    && record["sha256"] == sha
                    && record["finalUrl"] == url),
            "font provenance for {url}: {}",
            model["documentStyle"]["remoteResources"]
        );
    }
    let missing = faces
        .iter()
        .find(|face| face["family"] == "Missing Remote")
        .expect("missing face");
    assert_eq!(missing["sources"][0]["kind"], "external", "{missing}");
    assert!(
        missing["sources"][0].get("asset").is_none(),
        "a cache miss never materializes: {missing}"
    );
    let messages: Vec<&str> = model["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|diagnostic| diagnostic["code"] == "unsupported-font-resource")
        .filter_map(|diagnostic| diagnostic["message"].as_str())
        .collect();
    assert!(
        messages.iter().any(|message| message.contains(missing_url)
            && message.contains("offline: the remote resource cache has no copy")),
        "cache-miss reason: {messages:#?}"
    );

    // Expansion applies the cascade to the document's elements; layout then measures the
    // text with the archived font bytes verified against the document style's provenance.
    let expanded = dir.path().join("expanded.json");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .env("DUI_OFFLINE", "1")
        .env("DUI_REMOTE_CACHE", &cache)
        .arg("expand")
        .arg(out.join("source-model.json"))
        .arg("--component")
        .arg("index.html#document")
        .arg("--width")
        .arg("390")
        .arg("--height")
        .arg("844")
        .arg("--out")
        .arg(&expanded)
        .output()
        .expect("expand");
    let expansion: Value = serde_json::from_slice(&output.stdout).expect("expand report");
    assert_eq!(output.status.code(), Some(0), "{expansion}");
    let tree = dir.path().join("tree.json");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .env("DUI_OFFLINE", "1")
        .env("DUI_REMOTE_CACHE", &cache)
        .arg("layout-boxes")
        .arg(&expanded)
        .arg("--component")
        .arg("index.html#document")
        .arg("--tree-out")
        .arg(&tree)
        .output()
        .expect("layout-boxes");
    let layout: Value = serde_json::from_slice(&output.stdout).expect("layout report");
    assert_eq!(output.status.code(), Some(0), "{layout}");
    assert!(
        layout["fontAdvances"]["archivedRuns"]
            .as_u64()
            .expect("archived")
            > 0,
        "the materialized font measures real advances: {layout}"
    );
    assert!(
        layout["fontAdvances"]["estimatedByReason"]
            .as_object()
            .is_none_or(|reasons| !reasons.contains_key("unavailable-asset")),
        "no unavailable-asset estimation: {layout}"
    );
}

/// Without a cache copy every remote font stays evidence, measurement falls back with the
/// reason recorded, and no bytes appear beside the model.
#[test]
fn remote_font_faces_cache_miss_stays_unknown_offline() {
    let dir = tempfile::tempdir().expect("fixture");
    let project = dir.path().join("site");
    let home = dir.path().join("home");
    let cache = dir.path().join("cache");
    fs::create_dir_all(&project).expect("project");
    fs::create_dir(&home).expect("home");
    let url = "https://cdn.example.test/fonts/face.ttf";
    fs::write(
        project.join("style.css"),
        format!(
            r#"@font-face{{font-family:"Remote";src:url("{url}") format("truetype")}}
p{{font-family:"Remote";font-size:10px}}"#
        ),
    )
    .expect("css");
    fs::write(
        project.join("index.html"),
        r#"<!doctype html><html><head><link rel="stylesheet" href="./style.css"></head><body><main><p>mark</p></main></body></html>"#,
    )
    .expect("html");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .current_dir(&project)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("DUI_OFFLINE", "1")
        .env("DUI_REMOTE_CACHE", &cache)
        .arg("map")
        .arg(".")
        .output()
        .expect("map");
    let report: Value = serde_json::from_slice(&output.stdout).expect("report");
    assert_eq!(output.status.code(), Some(0), "{report}");
    let out = Path::new(report["output"].as_str().expect("output"));
    let model: Value =
        serde_json::from_slice(&fs::read(out.join("source-model.json")).expect("model"))
            .expect("model json");
    let face = &model["documentStyle"]["fontFaces"][0];
    assert!(
        face["sources"][0].get("asset").is_none(),
        "evidence only: {face}"
    );
    assert!(
        model["diagnostics"]
            .as_array()
            .into_iter()
            .flatten()
            .any(
                |diagnostic| diagnostic["code"] == "unsupported-font-resource"
                    && diagnostic["message"].as_str().is_some_and(|message| message
                        .contains("offline: the remote resource cache has no copy"))
            ),
        "{}",
        model["diagnostics"]
    );
    assert!(
        !fs::read_dir(out)
            .expect("out")
            .filter_map(|entry| entry.ok())
            .any(|entry| entry.file_name().to_string_lossy().starts_with("asset-")),
        "no font bytes without a cache copy"
    );
}

/// An entry written before fetch modes existed recorded the response to a request without
/// an `Origin` header. A server that varies on `Origin` may answer the CORS-mode font
/// fetch differently, so the legacy entry is a cache miss for it and the face stays
/// unknown with the cache-miss reason rather than binding bytes a browser would not get.
#[test]
fn remote_font_faces_legacy_entry_without_origin_is_a_cache_miss() {
    let dir = tempfile::tempdir().expect("fixture");
    let project = dir.path().join("site");
    let home = dir.path().join("home");
    let cache = dir.path().join("cache");
    fs::create_dir_all(&project).expect("project");
    fs::create_dir(&home).expect("home");
    let url = "https://cdn.example.test/fonts/face.ttf";
    // The legacy shape: a response recorded before modes existed carries no requestOrigin
    // and keys as a no-cors entry, exactly what pre-mode dui wrote for fonts.
    dui_built_css::remote::store(
        &cache,
        &dui_built_css::remote::RemoteResource {
            url: url.to_owned(),
            final_url: url.to_owned(),
            status: 200,
            content_type: Some("font/ttf".to_owned()),
            access_control_allow_origin: None,
            request_origin: None,
            sha256: {
                use sha2::{Digest, Sha256};
                format!("{:x}", Sha256::digest(b"legacy font bytes"))
            },
            bytes: b"legacy font bytes".to_vec(),
            fetched_at: "2026-12-08T00:00:00Z".to_owned(),
            replayed: false,
        },
    )
    .expect("legacy cache entry");
    fs::write(
        project.join("style.css"),
        format!(
            r#"@font-face{{font-family:"Remote";src:url("{url}") format("truetype")}}
p{{font-family:"Remote";font-size:10px}}"#
        ),
    )
    .expect("css");
    fs::write(
        project.join("index.html"),
        r#"<!doctype html><html><head><link rel="stylesheet" href="./style.css"></head><body><main><p>mark</p></main></body></html>"#,
    )
    .expect("html");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .current_dir(&project)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("DUI_OFFLINE", "1")
        .env("DUI_REMOTE_CACHE", &cache)
        .arg("map")
        .arg(".")
        .output()
        .expect("map");
    let report: Value = serde_json::from_slice(&output.stdout).expect("report");
    assert_eq!(output.status.code(), Some(0), "{report}");
    let out = Path::new(report["output"].as_str().expect("output"));
    let model: Value =
        serde_json::from_slice(&fs::read(out.join("source-model.json")).expect("model"))
            .expect("model json");
    let face = &model["documentStyle"]["fontFaces"][0];
    assert!(
        face["sources"][0].get("asset").is_none(),
        "the legacy entry must not bind: {face}"
    );
    assert!(
        model["diagnostics"]
            .as_array()
            .into_iter()
            .flatten()
            .any(
                |diagnostic| diagnostic["code"] == "unsupported-font-resource"
                    && diagnostic["message"].as_str().is_some_and(|message| message
                        .contains("offline: the remote resource cache has no copy"))
            ),
        "the CORS-mode lookup misses offline with the exact reason: {}",
        model["diagnostics"]
    );
}
