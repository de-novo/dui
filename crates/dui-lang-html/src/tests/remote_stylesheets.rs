//! Stylesheets from the web, answered from the cache or not at all.

use super::*;
use crate::extraction::extract;

fn remote_page(root: &Path, url: &str) {
    fs::write(root.join("local.css"), ".card { color: #00ff00; }").expect("local css");
    fs::write(
        root.join("index.html"),
        format!(
            r#"<!doctype html><html><head><style>.inline{{color:#000000}}</style><link rel="stylesheet" href="{url}"><link rel="stylesheet" href="./local.css"></head><body><main class="card">Hello</main></body></html>"#
        ),
    )
    .expect("html");
}

#[test]
fn cached_remote_stylesheet_enters_the_html_cascade_and_records_provenance() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp");
    let cache = tempfile::tempdir().expect("cache");
    let url = "https://cdn.example.test/site.css";
    remote_page(dir.path(), url);
    seed_remote(cache.path(), url, "text/css", b".card { color: #0000ff; }");
    remote_env(cache.path());
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    clear_remote_env();
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    assert!(
        cascade.unknown_sheets.is_empty(),
        "{:#?}",
        cascade.unknown_sheets
    );
    assert!(
        cascade.rules.iter().any(|rule| {
            rule.declarations.iter().any(|declaration| {
                declaration
                    .from
                    .location
                    .file
                    .starts_with("remote-stylesheet/")
            })
        }),
        "remote rules participate in the shared cascade"
    );
    let document = model.document_style.as_ref().expect("document");
    let resource = document
        .remote_resources
        .iter()
        .find(|resource| resource.url == url)
        .expect("stylesheet provenance");
    assert_eq!(resource.final_url, url);
    assert_eq!(resource.content_type.as_deref(), Some("text/css"));
    assert!(document.style_evidence.iter().any(|evidence| {
        evidence.readable_stylesheets.iter().any(|sheet| {
            sheet.href.as_deref() == Some(url)
                && sheet
                    .cascade_file
                    .as_deref()
                    .is_some_and(|path| path.starts_with("remote-stylesheet/"))
        })
    }));
}

#[test]
fn uncached_offline_remote_stylesheet_keeps_html_position_and_reason() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp");
    let cache = tempfile::tempdir().expect("cache");
    let url = "https://cdn.example.test/missing.css";
    remote_page(dir.path(), url);
    remote_env(cache.path());
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    clear_remote_env();
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    let sheet = cascade
        .unknown_sheets
        .iter()
        .find(|sheet| sheet.href.as_deref() == Some(url))
        .expect("unknown remote sheet");
    assert_eq!(sheet.position, 1, "the inline style owner is position zero");
    assert!(
        sheet
            .reason
            .contains("offline: the remote resource cache has no copy")
    );
}

#[test]
fn cached_non_css_remote_stylesheet_is_a_known_failed_html_load() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp");
    let cache = tempfile::tempdir().expect("cache");
    let url = "https://cdn.example.test/not-css.css";
    remote_page(dir.path(), url);
    seed_remote(cache.path(), url, "text/plain", b"not css");
    remote_env(cache.path());
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    clear_remote_env();
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    assert!(
        cascade
            .unknown_sheets
            .iter()
            .all(|sheet| sheet.href.as_deref() != Some(url)),
        "a browser certainly refuses the sheet, so it adds no unknown rules"
    );
    assert!(
        model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stylesheet-load-failed"
                && diagnostic.message.contains(url)
                && diagnostic.message.contains("not text/css: text/plain")
        }),
        "{:#?}",
        model.diagnostics
    );
    let document = model.document_style.as_ref().expect("document");
    assert_eq!(
        document
            .remote_resources
            .iter()
            .find(|resource| resource.url == url)
            .and_then(|resource| resource.content_type.as_deref()),
        Some("text/plain")
    );
}

#[test]
fn cached_remote_import_with_rules_keeps_html_owner_unknown_and_provenance() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp");
    let cache = tempfile::tempdir().expect("cache");
    let url = "https://cdn.example.test/owner.css";
    let import = "https://cdn.example.test/imported.css";
    remote_page(dir.path(), url);
    seed_remote(
        cache.path(),
        url,
        "text/css",
        format!("@import url(\"{import}\");\n.card{{color:#0000ff}}").as_bytes(),
    );
    seed_remote(
        cache.path(),
        import,
        "text/css",
        b".imported{color:#ff0000}",
    );
    remote_env(cache.path());
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    clear_remote_env();
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    let sheet = cascade
        .unknown_sheets
        .iter()
        .find(|sheet| sheet.href.as_deref() == Some(url))
        .expect("owner unknown sheet");
    assert_eq!(sheet.position, 1);
    assert!(sheet.reason.contains("remote @import") && sheet.reason.contains(import));
    let document = model.document_style.as_ref().expect("document");
    for wanted in [url, import] {
        assert!(
            document
                .remote_resources
                .iter()
                .any(|resource| resource.url == wanted
                    && resource.final_url == wanted
                    && resource.sha256.len() == 64),
            "missing provenance for {wanted}: {:#?}",
            document.remote_resources
        );
    }
}

#[test]
fn remote_import_without_a_cache_copy_stays_external_evidence() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp");
    let cache = tempfile::tempdir().expect("cache");
    remote_env(cache.path());
    write_font_page(
        dir.path(),
        r#"@import url("https://cdn.example.test/example/fonts.css");
html, body { background: #112233; }
"#,
    );
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    clear_remote_env();
    let document = model.document_style.clone().expect("document");
    assert!(document.font_faces.is_empty());
    assert_eq!(
        document.external_stylesheets,
        vec!["https://cdn.example.test/example/fonts.css".to_owned()]
    );
    assert!(
        model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "unsupported-font-resource"
                && diagnostic.message.contains("cdn.example.test")
                && diagnostic
                    .message
                    .contains("offline: the remote resource cache has no copy")
        }),
        "{:#?}",
        model.diagnostics
    );
}
