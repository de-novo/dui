//! Font files that pages load.

use super::*;
use crate::extraction::extract;

#[test]
fn local_font_face_records_descriptors_and_archive_source() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp");
    let cache = tempfile::tempdir().expect("cache");
    remote_env(cache.path());
    fs::write(dir.path().join("fixture-sans.woff2"), font_bytes()).expect("font");
    write_font_page(
        dir.path(),
        r#"@font-face { font-family: "Fixture Sans"; src: url("./fixture-sans.woff2") format("woff2"), url("https://fonts.example.com/demo.woff2") format("woff2"); font-weight: 400; font-style: normal; unicode-range: U+0000-00FF; }
html, body { background: #112233; color: #abcdef; font-family: "Fixture Sans", sans-serif; font-size: 16px; }
"#,
    );
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    let document = model.document_style.clone().expect("document");
    assert_eq!(document.font_faces.len(), 1, "{:#?}", document.font_faces);
    let face = &document.font_faces[0];
    assert_eq!(face.family, "Fixture Sans");
    assert_eq!(face.weight.as_deref(), Some("400"));
    assert_eq!(face.style.as_deref(), Some("normal"));
    assert_eq!(face.unicode_range.as_deref(), Some("U+0000-00FF"));
    assert_eq!(face.stylesheet.as_deref(), Some("style.css"));
    assert_eq!(face.sources.len(), 2);
    match &face.sources[0] {
        m::FontSource::Asset {
            path,
            asset,
            sha256,
            bytes,
            format,
            license,
        } => {
            assert_eq!(path, "fixture-sans.woff2");
            assert_eq!(asset, &format!("asset-{sha256}.woff2"));
            assert_eq!(*bytes, 36);
            assert_eq!(format.as_deref(), Some("woff2"));
            assert!(license.is_none());
        }
        other => panic!("local source first: {other:?}"),
    }
    assert!(matches!(
        &face.sources[1],
        m::FontSource::External { url, asset: None, .. } if url == "https://fonts.example.com/demo.woff2"
    ));
    assert!(
        model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "unsupported-font-resource"
                && diagnostic
                    .message
                    .contains("offline: the remote resource cache has no copy")
        }),
        "{:#?}",
        model.diagnostics
    );
    let again = extract(dir.path(), Path::new("index.html")).expect("fresh");
    clear_remote_env();
    assert_eq!(model, again);
}

#[test]
fn static_font_face_screen_evidence_comes_from_owner_facts() {
    let css = r#"@font-face{font-family:"Evidence Sans";src:url("./fixture-sans.woff2") format("woff2")}"#;
    let case = |head: &str| {
        let dir = tempfile::tempdir().expect("temp");
        fs::write(dir.path().join("fixture-sans.woff2"), font_bytes()).expect("font");
        fs::write(dir.path().join("style.css"), css).expect("css");
        fs::write(
            dir.path().join("index.html"),
            format!(
                r#"<!doctype html><html><head>{head}</head><body><p>Evidence text</p></body></html>"#
            ),
        )
        .expect("html");
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        let face = model
            .document_style
            .as_ref()
            .and_then(|document| document.font_faces.first())
            .expect("font face")
            .clone();
        (face, model)
    };

    let (inline, _) = case(&format!("<style>{css}</style>"));
    assert_eq!(
        inline.screen_evidence.as_ref().map(|e| e.status),
        Some(m::FontFaceScreenApplicability::Applies),
        "{inline:#?}"
    );
    assert_eq!(
        inline
            .screen_evidence
            .as_ref()
            .and_then(|e| e.owner_has_event_handler),
        Some(false)
    );

    let (print, _) = case(r#"<link rel="stylesheet" href="./style.css" media="print">"#);
    assert_eq!(
        print.screen_evidence.as_ref().map(|e| e.status),
        Some(m::FontFaceScreenApplicability::DoesNotApply),
        "{print:#?}"
    );
    assert!(
        print
            .screen_evidence
            .as_ref()
            .and_then(|e| e.reason.as_deref())
            .is_some_and(|reason| reason.contains("screen medium"))
    );

    let (gated, model) = case(
        r#"<link rel="stylesheet" href="./style.css" media="print" onload="this.removeAttribute('media')">"#,
    );
    let evidence = gated.screen_evidence.as_ref().expect("screen evidence");
    assert_eq!(
        evidence.status,
        m::FontFaceScreenApplicability::Unknown,
        "{gated:#?}"
    );
    assert_eq!(evidence.owner_has_event_handler, Some(true));
    assert!(
        evidence
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("event handler")),
        "{evidence:#?}"
    );
    assert!(
        !model
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("event handler")),
        "the owner fact is carried on the face, not guessed as a diagnostic: {model:#?}"
    );
}

#[test]
fn cached_remote_font_faces_bind_with_provenance_offline() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp");
    let cache = tempfile::tempdir().expect("cache");
    let sheet_url = "https://cdn.example.test/fonts/sheet.css";
    let font_url = "https://cdn.example.test/fonts/face.woff2";
    let sheet = r#"@font-face { font-family: "Remote Sans"; src: url("./face.woff2") format("woff2"); font-weight: 400; }"#;
    seed_remote(cache.path(), sheet_url, "text/css", sheet.as_bytes());
    seed_remote(cache.path(), font_url, "font/woff2", &font_bytes());
    remote_env(cache.path());
    fs::write(
        dir.path().join("index.html"),
        format!(
            r#"<!doctype html><html><head><link rel="stylesheet" href="{sheet_url}"><style>
@font-face {{ font-family: "Inline Remote"; src: url("{font_url}") format("woff2"); }}
</style></head><body><main><p>Mark</p></main></body></html>"#
        ),
    )
    .expect("html");
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    let again = extract(dir.path(), Path::new("index.html")).expect("fresh");
    clear_remote_env();
    assert_eq!(model, again, "cache replay is deterministic");
    let document = model.document_style.clone().expect("document");
    assert_eq!(document.font_faces.len(), 2, "{:#?}", document.font_faces);
    let font_sha = sha256(&font_bytes());
    for family in ["Remote Sans", "Inline Remote"] {
        let face = document
            .font_faces
            .iter()
            .find(|face| face.family == family)
            .expect("face");
        let m::FontSource::External {
            url,
            asset,
            sha256: source_sha,
            bytes,
            retrieved_url,
            ..
        } = &face.sources[0]
        else {
            panic!("materialized external source: {face:#?}")
        };
        assert_eq!(url, font_url);
        assert_eq!(
            asset.as_deref(),
            Some(format!("asset-{font_sha}.woff2").as_str())
        );
        assert_eq!(source_sha.as_deref(), Some(font_sha.as_str()));
        assert_eq!(*bytes, Some(font_bytes().len() as u64));
        assert_eq!(retrieved_url.as_deref(), Some(font_url));
        assert_eq!(
            face.screen_evidence.as_ref().map(|e| e.status),
            Some(m::FontFaceScreenApplicability::Applies),
            "{face:#?}"
        );
    }
    let linked = document
        .font_faces
        .iter()
        .find(|face| face.family == "Remote Sans")
        .expect("linked face");
    assert_eq!(linked.stylesheet.as_deref(), Some(sheet_url));
    assert_eq!(
        linked.stylesheet_sha256.as_deref(),
        Some(sha256(sheet.as_bytes()).as_str())
    );
    for (url, kind) in [
        (sheet_url, m::RemoteResourceKind::Stylesheet),
        (font_url, m::RemoteResourceKind::Font),
    ] {
        assert!(
            document
                .remote_resources
                .iter()
                .any(|record| record.url == url && record.kind == kind),
            "missing {kind:?} provenance for {url}: {:#?}",
            document.remote_resources
        );
    }
    assert!(
        !model
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "unsupported-font-resource"),
        "{:#?}",
        model.diagnostics
    );
}

#[test]
fn remote_font_failures_stay_evidence_with_their_reasons() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp");
    let cache = tempfile::tempdir().expect("cache");
    // One response is a successful fetch whose bytes do not match their container;
    // the other URL has no cache copy at all. Both stay evidence, each with its reason.
    let bad_url = "https://cdn.example.test/fonts/not-a-font.woff2";
    seed_remote(cache.path(), bad_url, "font/woff2", b"not-a-font");
    remote_env(cache.path());
    write_font_page(
        dir.path(),
        r#"@font-face { font-family: "Bad"; src: url("https://cdn.example.test/fonts/not-a-font.woff2") format("woff2"); }
@font-face { font-family: "Missing"; src: url("https://cdn.example.test/fonts/missing.woff2") format("woff2"); }
@font-face { font-family: "Plain"; src: url("http://cdn.example.test/fonts/http.woff2") format("woff2"); }
html { color: black; }
"#,
    );
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    clear_remote_env();
    let document = model.document_style.clone().expect("document");
    for face in &document.font_faces {
        assert!(
            face.sources
                .iter()
                .all(|source| matches!(source, m::FontSource::External { asset: None, .. })),
            "failures never materialize: {face:#?}"
        );
    }
    let messages: Vec<_> = model
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "unsupported-font-resource")
        .map(|diagnostic| diagnostic.message.as_str())
        .collect();
    for needle in [
        "font bytes are empty or do not match their content type",
        "offline: the remote resource cache has no copy",
        "only public HTTPS font resources are materialized",
    ] {
        assert!(
            messages.iter().any(|message| message.contains(needle)),
            "missing {needle}: {messages:#?}"
        );
    }
    // The successful-but-invalid response is still provenance; the cache miss is not.
    let document_style = model.document_style.as_ref().expect("document");
    assert!(
        document_style
            .remote_resources
            .iter()
            .any(|record| record.url == bad_url && record.kind == m::RemoteResourceKind::Font),
        "{:#?}",
        document_style.remote_resources
    );
    assert!(
        !document_style
            .remote_resources
            .iter()
            .any(|record| record.url.contains("missing.woff2")),
        "{:#?}",
        document_style.remote_resources
    );
}

#[test]
fn missing_escaped_bad_type_remote_and_local_sources_stay_negative() {
    let dir = tempfile::tempdir().expect("temp");
    fs::write(dir.path().join("broken.woff2"), b"not-a-font").expect("bad");
    fs::write(dir.path().join("fixture-sans.woff2"), font_bytes()).expect("font");
    write_font_page(
        dir.path(),
        r#"@font-face { font-family: "Missing"; src: url("./missing.woff2") format("woff2"); }
@font-face { font-family: "Broken"; src: url("./broken.woff2"); }
@font-face { font-family: "Outside"; src: url("../secret.woff2"); }
@font-face { font-family: "Legacy"; src: url("./mark.eot"); }
/* @font-face { font-family: "Hidden"; src: url("./missing.woff2"); } */
@font-face { font-family: "Noted"; src: local("Noted Sans"), url("./fixture-sans.woff2") format("woff2"); }
html { color: black; }
"#,
    );
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    let document = model.document_style.clone().expect("document");
    assert_eq!(document.font_faces.len(), 1, "{:#?}", document.font_faces);
    assert_eq!(document.font_faces[0].family, "Noted");
    let messages: Vec<_> = model
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "unsupported-font-resource")
        .map(|diagnostic| diagnostic.message.as_str())
        .collect();
    for needle in [
        "missing.woff2",
        "broken.woff2",
        "../secret.woff2",
        "mark.eot",
        "local()",
    ] {
        assert!(
            messages.iter().any(|message| message.contains(needle)),
            "missing {needle}: {messages:#?}"
        );
    }
    assert!(!messages.iter().any(|message| message.contains("Hidden")));
}
