//! Remote stylesheets from the cache.

use super::{color, extract_fixture, project, write};
use dui_core::source_model::StyleValue as V;
use std::path::Path;
use std::sync::Mutex;

static REMOTE_ENV_LOCK: Mutex<()> = Mutex::new(());

fn seed_remote(cache: &Path, url: &str, content_type: &str, body: &[u8]) {
    seed_remote_typed(cache, url, Some(content_type), body);
}

fn seed_remote_typed(cache: &Path, url: &str, content_type: Option<&str>, body: &[u8]) {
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
            content_type: content_type.map(str::to_owned),
            access_control_allow_origin: Some("*".into()),
            request_origin: font_url.then(|| dui_built_css::remote::DOCUMENT_ORIGIN.to_owned()),
            sha256: format!("{:x}", Sha256::digest(body)),
            bytes: body.to_vec(),
            fetched_at: "2026-12-08T00:00:00Z".into(),
            replayed: false,
        },
    )
    .expect("remote cache entry");
}

fn remote_fixture(root: &Path, remote_url: &str) {
    project(root);
    write(
        root,
        "dist/index.html",
        &format!(
            r#"<!doctype html><html><head>
<style>.inline{{color:#000000}}</style>
<link rel="stylesheet" href="{remote_url}">
<link rel="stylesheet" href="/assets/local.css">
</head><body></body></html>"#
        ),
    );
    write(root, "dist/assets/local.css", ".card{color:#00ff00}\n");
}

fn remote_env(cache: &Path, offline: bool) {
    // SAFETY: these tests are the only extraction fixtures in this binary that read remote
    // stylesheets; other extraction fixtures either have no remote link or tolerate a miss.
    unsafe {
        std::env::set_var("DUI_REMOTE_CACHE", cache);
        std::env::set_var("DUI_OFFLINE", if offline { "1" } else { "0" });
    }
}

fn clear_remote_env() {
    // SAFETY: paired with remote_env in the same test.
    unsafe {
        std::env::remove_var("DUI_REMOTE_CACHE");
        std::env::remove_var("DUI_OFFLINE");
    }
}

#[test]
fn cached_remote_stylesheet_enters_the_static_cascade_in_document_order() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp project");
    let cache = tempfile::tempdir().expect("remote cache");
    let url = "https://styles.example.test/remote.css";
    remote_fixture(dir.path(), url);
    seed_remote(cache.path(), url, "text/css", b".card{color:#0000ff}\n");
    remote_env(cache.path(), true);
    let model = extract_fixture(dir.path());
    clear_remote_env();
    assert_eq!(
        color(&model).value,
        V::Color {
            value: "#00ff00".into(),
            css: None,
        },
        "the later local stylesheet must outrank the earlier remote sheet"
    );
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    assert!(
        cascade.unknown_sheets.is_empty(),
        "cached readable sheet must not stay unknown: {:#?}",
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
        "remote rules must carry the synthetic model-file location"
    );
    let document = model.document_style.as_ref().expect("document style");
    assert!(
        document.style_evidence.iter().any(|evidence| {
            evidence.readable_stylesheets.iter().any(|sheet| {
                sheet.href.as_deref() == Some(url)
                    && sheet
                        .cascade_file
                        .as_deref()
                        .is_some_and(|path| path.starts_with("remote-stylesheet/"))
            })
        }),
        "remote sheet must be recorded as readable evidence"
    );
    let resource = document
        .remote_resources
        .iter()
        .find(|resource| resource.url == url)
        .expect("remote stylesheet provenance");
    assert_eq!(resource.final_url, url);
    assert_eq!(resource.content_type.as_deref(), Some("text/css"));
    assert_eq!(resource.sha256.len(), 64);
    assert!(
        model.files.iter().any(|file| {
            file.path.starts_with("remote-stylesheet/") && file.sha256 == resource.sha256
        }),
        "the synthetic cascade file carries the fetched body hash"
    );
}

#[test]
fn uncached_offline_remote_stylesheet_stays_unknown_with_the_offline_reason() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp project");
    let cache = tempfile::tempdir().expect("remote cache");
    let url = "https://styles.example.test/missing.css";
    remote_fixture(dir.path(), url);
    remote_env(cache.path(), true);
    let model = extract_fixture(dir.path());
    clear_remote_env();
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    let sheet = cascade
        .unknown_sheets
        .iter()
        .find(|sheet| sheet.href.as_deref() == Some(url))
        .expect("unknown remote sheet");
    assert_eq!(
        sheet.position, 1,
        "the inline style owner is position zero, so the remote link is position one"
    );
    assert!(
        sheet
            .reason
            .contains("offline: the remote resource cache has no copy"),
        "precise offline reason: {}",
        sheet.reason
    );
    let document = model.document_style.as_ref().expect("document style");
    assert!(
        document.style_evidence.iter().any(|evidence| {
            evidence
                .unreadable_stylesheets
                .iter()
                .any(|entry| entry.href == url && entry.reason.contains("offline"))
        }),
        "document evidence must keep the precise offline reason"
    );
}

#[test]
fn cached_remote_stylesheet_without_content_type_stays_unknown() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp project");
    let cache = tempfile::tempdir().expect("remote cache");
    let url = "https://styles.example.test/untyped.css";
    remote_fixture(dir.path(), url);
    seed_remote_typed(cache.path(), url, None, b".card { color: #0000ff; }");
    remote_env(cache.path(), true);
    let model = extract_fixture(dir.path());
    clear_remote_env();
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    let sheet = cascade
        .unknown_sheets
        .iter()
        .find(|sheet| sheet.href.as_deref() == Some(url))
        .expect("a browser may apply an untyped response, so its rules stay unknown");
    assert!(
        sheet.reason.contains("content type is not proven"),
        "precise reason: {}",
        sheet.reason
    );
    assert!(
        model
            .diagnostics
            .iter()
            .all(|diagnostic| !(diagnostic.code == "stylesheet-load-failed"
                && diagnostic.message.contains(url))),
        "an untyped response is not a proven failed load: {:#?}",
        model.diagnostics
    );
}

#[test]
fn cached_non_css_remote_stylesheet_is_a_known_failed_load_with_provenance() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp project");
    let cache = tempfile::tempdir().expect("remote cache");
    let url = "https://styles.example.test/not-css.css";
    remote_fixture(dir.path(), url);
    seed_remote(cache.path(), url, "text/plain", b"not css\n");
    remote_env(cache.path(), true);
    let model = extract_fixture(dir.path());
    clear_remote_env();
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    assert!(
        cascade
            .unknown_sheets
            .iter()
            .all(|sheet| sheet.href.as_deref() != Some(url)),
        "a response a browser certainly refuses is known to contribute no rules: {:#?}",
        cascade.unknown_sheets
    );
    assert!(
        model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stylesheet-load-failed"
                && diagnostic.message.contains(url)
                && diagnostic.message.contains("not text/css: text/plain")
        }),
        "the failed load keeps its precise content-type reason: {:#?}",
        model.diagnostics
    );
    let document = model.document_style.as_ref().expect("document style");
    let resource = document
        .remote_resources
        .iter()
        .find(|resource| resource.url == url)
        .expect("non-CSS provenance");
    assert_eq!(resource.content_type.as_deref(), Some("text/plain"));
    assert!(
        document.style_evidence.iter().all(|evidence| {
            evidence
                .unreadable_stylesheets
                .iter()
                .all(|sheet| sheet.href != url)
        }),
        "a known refused load is not incomplete cascade evidence"
    );
}

#[test]
fn cached_remote_import_with_cascade_rules_keeps_the_owner_unknown_and_records_provenance() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp project");
    let cache = tempfile::tempdir().expect("remote cache");
    let url = "https://styles.example.test/owner.css";
    let import = "https://styles.example.test/imported.css";
    remote_fixture(dir.path(), url);
    seed_remote(
        cache.path(),
        url,
        "text/css",
        format!("@import url(\"{import}\");\n.card{{color:#0000ff}}\n").as_bytes(),
    );
    seed_remote(
        cache.path(),
        import,
        "text/css; charset=utf-8",
        b".imported{color:#ff0000}\n",
    );
    remote_env(cache.path(), true);
    let model = extract_fixture(dir.path());
    clear_remote_env();
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    let sheet = cascade
        .unknown_sheets
        .iter()
        .find(|sheet| sheet.href.as_deref() == Some(url))
        .expect("owner unknown sheet");
    assert_eq!(sheet.position, 1);
    assert!(
        sheet.reason.contains("remote @import")
            && sheet.reason.contains(import)
            && sheet.reason.contains("does not place"),
        "precise import-closure gap: {}",
        sheet.reason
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
        "the owner's readable rules still participate in the cascade"
    );
    let document = model.document_style.as_ref().expect("document style");
    for wanted in [url, import] {
        let resource = document
            .remote_resources
            .iter()
            .find(|resource| resource.url == wanted)
            .unwrap_or_else(|| panic!("missing provenance for {wanted}"));
        assert_eq!(resource.final_url, wanted);
        assert!(
            resource
                .content_type
                .as_deref()
                .is_some_and(|value| value.starts_with("text/css")),
            "{resource:#?}"
        );
        assert_eq!(resource.sha256.len(), 64);
    }
}
