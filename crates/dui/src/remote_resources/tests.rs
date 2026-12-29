use super::document::*;
use super::intake::*;
use super::runtime::*;
use super::*;

#[test]
fn attribute_references_decode_only_url_safe_entities() {
    assert_eq!(
        decode_attribute("css?family=A&amp;display=swap&copy=1&#38;x&#x26;y"),
        "css?family=A&display=swap&copy=1&x&y"
    );
}

#[test]
fn initial_styles_keep_document_order_and_skip_templates() {
    let base = url::Url::parse("https://app.example.test/route").expect("base");
    let styles = initial_styles(
        r#"<!doctype html><html><head>
<link rel="preconnect" href="https://fonts.example.test">
<link rel="stylesheet" href="https://fonts.example.test/css?family=A&amp;display=swap#frag" media="print">
<style>@import url("https://cdn.example.test/x.css");</style>
<template><link rel="stylesheet" href="https://hidden.example.test/y.css"></template>
<link rel="alternate stylesheet" href="/local.css">
</head><body></body></html>"#,
        &base,
    );
    let described: Vec<String> = styles
        .iter()
        .map(|style| match style {
            InitialStyle::Link(url) => format!("link {url}"),
            InitialStyle::Inline(_, text) => format!("style {}", text.trim()),
        })
        .collect();
    assert_eq!(
        described,
        vec![
            "link https://fonts.example.test/css?family=A&display=swap".to_owned(),
            r#"style @import url("https://cdn.example.test/x.css");"#.to_owned(),
            "link https://app.example.test/local.css".to_owned(),
        ]
    );
}

#[test]
fn sheet_references_resolve_against_the_sheet_and_pick_supported_font_sources() {
    let sheet = url::Url::parse("https://fonts.example.test/css/main.css").expect("sheet");
    let (imports, faces) = sheet_references(
        &sheet,
        r#"@import "more.css";
@font-face { font-family: A; src: local(A), url(a.eot) format("embedded-opentype"), url(../f/a.woff2) format("woff2"), url(https://cdn.example.test/a.ttf); }
@font-face { font-family: B; src: url(data:font/woff2;base64,AA==) format("woff2"); }"#,
    );
    assert_eq!(
        imports.iter().map(url::Url::as_str).collect::<Vec<_>>(),
        vec!["https://fonts.example.test/css/more.css"]
    );
    assert_eq!(
        faces
            .iter()
            .map(|sources| sources.iter().map(url::Url::as_str).collect::<Vec<_>>())
            .collect::<Vec<_>>(),
        vec![vec![
            "https://fonts.example.test/f/a.woff2",
            "https://cdn.example.test/a.ttf"
        ]]
    );
}

fn seed_remote(cache: &Path, url: &str, content_type: &str, body: &[u8]) {
    use sha2::{Digest, Sha256};
    let sha256 = format!("{:x}", Sha256::digest(body));
    // The seeded entries are font responses; a font fetch is CORS-mode, so the entry
    // is the response to a request carrying the document origin, keyed as such.
    remote::store(
        cache,
        &remote::RemoteResource {
            url: url.to_owned(),
            final_url: url.to_owned(),
            status: 200,
            content_type: Some(content_type.to_owned()),
            access_control_allow_origin: Some("*".to_owned()),
            request_origin: Some(remote::DOCUMENT_ORIGIN.to_owned()),
            sha256,
            bytes: body.to_vec(),
            fetched_at: "2026-12-08T00:00:00Z".to_owned(),
            replayed: false,
        },
    )
    .expect("seed remote cache");
}

static REMOTE_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct RemoteEnv {
    cache: Option<std::ffi::OsString>,
    offline: Option<std::ffi::OsString>,
}

impl RemoteEnv {
    fn set(cache: &Path) -> Self {
        let prior = Self {
            cache: std::env::var_os("DUI_REMOTE_CACHE"),
            offline: std::env::var_os("DUI_OFFLINE"),
        };
        // SAFETY: tests mutate these process-wide variables only under REMOTE_ENV_LOCK,
        // and RemoteEnv restores them before the guard is released.
        unsafe {
            std::env::set_var("DUI_REMOTE_CACHE", cache);
            std::env::set_var("DUI_OFFLINE", "1");
        }
        prior
    }
}

impl Drop for RemoteEnv {
    fn drop(&mut self) {
        // SAFETY: the lock is still held by the test dropping this guard.
        unsafe {
            match &self.cache {
                Some(value) => std::env::set_var("DUI_REMOTE_CACHE", value),
                None => std::env::remove_var("DUI_REMOTE_CACHE"),
            }
            match &self.offline {
                Some(value) => std::env::set_var("DUI_OFFLINE", value),
                None => std::env::remove_var("DUI_OFFLINE"),
            }
        }
    }
}

fn font_fixture(root: &Path) -> (PathBuf, PathBuf) {
    let artifact = root.join("artifact");
    fs::create_dir_all(artifact.join("assets")).expect("assets");
    fs::write(
        artifact.join("index.html"),
        r#"<!doctype html><html><head><link rel="stylesheet" href="/assets/linked.css"><style>
@font-face{font-family:Inline;src:url("https://cdn.example.test/fonts/inline.ttf") format("truetype")}
@font-face{font-family:DocumentLocal;src:url("https://app.example.test/assets/document.ttf")}
</style></head><body></body></html>"#,
    )
    .expect("html");
    fs::write(
        artifact.join("assets/linked.css"),
        r#"@font-face{font-family:LocalOnly;src:url("/assets/local.ttf")}
@font-face{font-family:Linked;src:url("/assets/local.ttf"),url("https://cdn.example.test/fonts/linked.ttf") format("truetype")}"#,
    )
    .expect("css");
    (artifact.join("index.html"), artifact)
}

#[test]
fn same_origin_and_inline_css_remote_fonts_replay_offline_with_provenance() {
    let _lock = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("tempdir");
    let cache = dir.path().join("cache");
    let font = [b"\0\x01\0\0".as_slice(), &[7u8; 64]].concat();
    for name in ["linked", "inline"] {
        seed_remote(
            &cache,
            &format!("https://cdn.example.test/fonts/{name}.ttf"),
            "font/ttf",
            &font,
        );
    }
    let (html, artifact) = font_fixture(dir.path());
    let _env = RemoteEnv::set(&cache);
    let intake = read_document_resources(&html, &artifact, "https://app.example.test/");
    assert!(intake.unavailable.is_empty(), "{:?}", intake.unavailable);
    assert_eq!(intake.records.len(), 2, "{:?}", intake.records);
    assert!(
        intake
            .records
            .iter()
            .all(|record| record.kind == sm::RemoteResourceKind::Font)
    );
    for name in ["linked", "inline"] {
        let url = format!("https://cdn.example.test/fonts/{name}.ttf");
        assert!(
            intake.records.iter().any(|record| record.url == url),
            "missing {url}: {:?}",
            intake.records
        );
        assert!(
            intake.font_inputs.iter().any(|record| record.url == url),
            "unbound {url}: {:?}",
            intake.font_inputs
        );
    }
    assert!(
        intake
            .records
            .iter()
            .all(|record| !record.url.contains("local.ttf")
                && !record.url.contains("document.ttf")),
        "same-origin font URLs are local evidence, not remote fetches: {:?}",
        intake.records
    );
}

#[test]
fn offline_cache_miss_and_ineligible_fonts_keep_their_reasons() {
    let _lock = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("tempdir");
    let cache = dir.path().join("cache");
    let ttf = [b"\0\x01\0\0".as_slice(), &[7u8; 64]].concat();
    seed_remote(
        &cache,
        "http://cdn.example.test/fonts/insecure.ttf",
        "font/ttf",
        &ttf,
    );
    seed_remote(
        &cache,
        "https://cdn.example.test/fonts/mismatched.woff2",
        "font/woff2",
        &ttf,
    );
    let artifact = dir.path().join("artifact");
    fs::create_dir_all(&artifact).expect("artifact");
    let html = artifact.join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><html><head><style>
@font-face{font-family:Missing;src:url("https://cdn.example.test/fonts/missing.ttf")}
@font-face{font-family:Insecure;src:url("http://cdn.example.test/fonts/insecure.ttf")}
@font-face{font-family:Mismatched;src:url("https://cdn.example.test/fonts/mismatched.woff2") format("woff2")}
</style></head><body></body></html>"#,
    )
    .expect("html");
    let _env = RemoteEnv::set(&cache);
    let intake = read_document_resources(&html, &artifact, "https://app.example.test/");
    assert!(intake.font_inputs.is_empty(), "{:?}", intake.font_inputs);
    assert_eq!(intake.records.len(), 2, "{:?}", intake.records);
    for (url, reason) in [
        (
            "https://cdn.example.test/fonts/missing.ttf",
            "offline: the remote resource cache has no copy",
        ),
        (
            "http://cdn.example.test/fonts/insecure.ttf",
            "only public HTTPS font resources are materialized",
        ),
        (
            "https://cdn.example.test/fonts/mismatched.woff2",
            "font bytes are empty or do not match their content type",
        ),
    ] {
        assert!(
            intake
                .unavailable
                .iter()
                .any(|message| message == &format!("{url}: {reason}")),
            "missing {url} reason {reason}: {:?}",
            intake.unavailable
        );
    }
}

fn runtime_output(entries: Vec<Value>) -> Value {
    json!({"network": {"pending": entries, "answered": [], "failed": []}})
}

fn runtime_request(url: &str) -> Value {
    json!({
        "type": "img",
        "url": url,
        "method": "GET",
        "mode": "no-cors",
        "credentials": "include",
        "explicitCredentials": false,
        "headers": [],
        "hasBody": false,
    })
}

fn runtime_state(resources: Value) -> Value {
    json!({"environment": {"resources": resources, "remoteResources": {}}})
}

fn runtime_record(url: &str, bytes: u64) -> sm::RemoteResource {
    sm::RemoteResource {
        url: url.into(),
        final_url: url.into(),
        kind: sm::RemoteResourceKind::Img,
        content_type: Some("image/png".into()),
        access_control_allow_origin: None,
        request_origin: None,
        sha256: "0".repeat(64),
        bytes,
        fetched_at: "2026-12-09T00:00:00Z".into(),
        asset: format!("remote-{}", "0".repeat(64)),
    }
}

#[test]
fn runtime_request_fact_refusals_are_exact() {
    let base = url::Url::parse("https://app.example/").expect("base");
    let eligible = |entry: &Value| eligible_runtime_request(entry, &base, None);
    assert!(eligible(&runtime_request("https://cdn.example/image.png")).is_some());

    for (name, entry) in [
        (
            "post",
            json!({"type":"img","url":"https://cdn.example/x","method":"POST"}),
        ),
        (
            "body",
            json!({"type":"img","url":"https://cdn.example/x","method":"GET","hasBody":true}),
        ),
        (
            "private header facts",
            json!({"type":"fetch","url":"https://cdn.example/x","hasAuthorHeaders":true}),
        ),
        (
            "invalid header facts",
            json!({"type":"XMLHttpRequest","url":"https://cdn.example/x","hasAuthorHeaders":"false"}),
        ),
        (
            "conflicting header facts",
            json!({"type":"fetch","url":"https://cdn.example/x","hasAuthorHeaders":false,"headers":[{}]}),
        ),
        (
            "embedded credentials",
            runtime_request("https://user:private@cdn.example/x"),
        ),
        ("same origin", runtime_request("https://app.example/x")),
        (
            "explicit credentials include",
            json!({"type":"fetch","url":"https://cdn.example/x","method":"GET","credentials":"include","explicitCredentials":true}),
        ),
        (
            "xhr withCredentials",
            json!({"type":"XMLHttpRequest","url":"https://cdn.example/x","method":"GET","withCredentials":true}),
        ),
        (
            "crossorigin use-credentials",
            json!({"type":"img","url":"https://cdn.example/x","method":"GET","credentials":"include","explicitCredentials":true,"mode":"cors"}),
        ),
        (
            "authorization header",
            json!({"type":"fetch","url":"https://cdn.example/x","method":"GET","headers":[{"name":"Authorization","value":"Bearer x"}]}),
        ),
        (
            "cookie header",
            json!({"type":"fetch","url":"https://cdn.example/x","method":"GET","headers":[{"name":"cookie","value":"a=b"}]}),
        ),
        (
            "author header the fixed replay request does not carry",
            json!({"type":"fetch","url":"https://cdn.example/x","method":"GET","headers":[{"name":"X-Requested-With","value":"XMLHttpRequest"}]}),
        ),
        (
            "safelisted-looking accept header still changes the request shape",
            json!({"type":"XMLHttpRequest","url":"https://cdn.example/x","method":"GET","headers":[{"name":"Accept","value":"application/json"}]}),
        ),
    ] {
        assert!(eligible(&entry).is_none(), "{name} must be ineligible");
    }
}

#[test]
fn declared_runtime_mock_wins_over_remote_intake() {
    let url = "https://cdn.example/data.json";
    let output = runtime_output(vec![json!({
        "type":"fetch","url":url,"method":"GET","mode":"cors","credentials":"same-origin","headers":[],"hasBody":false
    })]);
    let state = runtime_state(json!({url: {"body":"{}","contentType":"application/json"}}));
    let intake = read_runtime_resources(&output, false, "https://app.example/", &state, &[], &[]);
    assert!(intake.worker.is_empty(), "a declared mock is never fetched");
    assert!(intake.records.is_empty());
}

#[test]
fn private_and_reserved_runtime_addresses_are_refused_before_network() {
    for url in [
        "http://127.0.0.1/image.png",
        "https://10.0.0.2/image.png",
        "https://[::1]/image.png",
        "https://localhost/image.png",
    ] {
        let output = runtime_output(vec![runtime_request(url)]);
        let state = runtime_state(json!({}));
        let intake =
            read_runtime_resources(&output, false, "https://app.example/", &state, &[], &[]);
        let reason = intake.worker[url]["reason"].as_str().unwrap_or_default();
        assert!(
            reason.contains("private or reserved") || reason.contains("local resource hosts"),
            "{url}: {reason}"
        );
    }
}

#[test]
fn runtime_resource_count_and_byte_bounds_are_enforced_before_network() {
    let base = "https://app.example/";
    let state = runtime_state(json!({}));
    let url = "https://cdn.example/new.png";
    let output = runtime_output(vec![runtime_request(url)]);

    let many = (0..MAX_RUNTIME_RESOURCES)
        .map(|index| runtime_record(&format!("https://cdn.example/{index}.png"), 1))
        .collect::<Vec<_>>();
    let intake = read_runtime_resources(&output, false, base, &state, &many, &[]);
    assert!(
        intake.worker[url]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("bound was exceeded")),
        "{}",
        intake.worker[url]
    );

    let full = vec![runtime_record(
        "https://cdn.example/existing.png",
        MAX_TOTAL_RUNTIME_RESOURCE_BYTES,
    )];
    let intake = read_runtime_resources(&output, false, base, &state, &full, &[]);
    assert!(
        intake.worker[url]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("bound was exceeded")),
        "{}",
        intake.worker[url]
    );
}

#[test]
fn runtime_provenance_lists_only_responses_the_execution_consumed() {
    let primary = "https://cdn.example/primary.json";
    let fallback = "https://cdn.example/fallback.json";
    let mut primary_record = runtime_record(primary, 2);
    primary_record.kind = sm::RemoteResourceKind::Fetch;
    primary_record.sha256 = "1".repeat(64);
    let mut fallback_record = runtime_record(fallback, 2);
    fallback_record.kind = sm::RemoteResourceKind::Fetch;
    fallback_record.sha256 = "2".repeat(64);
    let execution = json!({"network": {
        "pending": [],
        "answered": [{"url": primary, "type": "fetch", "source": "remote-resource", "sha256": "1".repeat(64)}],
        "failed": []
    }});
    let records = records_read_by_execution(&[primary_record, fallback_record], &execution, &[]);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].url, primary);
}

fn seed_remote_stylesheet(cache: &Path, url: &str, content_type: Option<&str>, body: &[u8]) {
    use sha2::{Digest, Sha256};
    let sha256 = format!("{:x}", Sha256::digest(body));
    remote::store(
        cache,
        &remote::RemoteResource {
            url: url.to_owned(),
            final_url: url.to_owned(),
            status: 200,
            content_type: content_type.map(str::to_owned),
            access_control_allow_origin: Some("*".to_owned()),
            request_origin: None,
            sha256,
            bytes: body.to_vec(),
            fetched_at: "2026-12-08T00:00:00Z".to_owned(),
            replayed: false,
        },
    )
    .expect("seed remote stylesheet");
}

#[test]
fn remote_stylesheets_distinguish_untyped_from_declared_non_css_refusal() {
    let _lock = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("tempdir");
    let cache = dir.path().join("cache");
    let artifact = dir.path().join("artifact");
    fs::create_dir_all(&artifact).expect("artifact");
    let cases = [
        ("https://cdn.example.test/absent.css", None, false),
        ("https://cdn.example.test/empty.css", Some(""), false),
        (
            "https://cdn.example.test/unknown.css",
            Some("application/x-unknown-content-type"),
            false,
        ),
        (
            "https://cdn.example.test/plain.css",
            Some("text/plain"),
            true,
        ),
    ];
    for (url, content_type, _) in cases {
        seed_remote_stylesheet(&cache, url, content_type, b".target { font-size: 31px; }");
    }
    let links: String = cases
        .iter()
        .map(|(url, _, _)| format!(r#"<link rel="stylesheet" href="{url}">"#))
        .collect();
    let html = artifact.join("index.html");
    fs::write(
        &html,
        format!("<!doctype html><html><head>{links}</head><body></body></html>"),
    )
    .expect("html");
    let _env = RemoteEnv::set(&cache);
    let intake = read_document_resources(&html, &artifact, "https://app.example.test/");
    assert!(intake.unavailable.is_empty(), "{:?}", intake.unavailable);
    assert_eq!(intake.records.len(), cases.len());
    for (url, content_type, expected_refused) in cases {
        let entry = &intake.worker[url];
        assert_eq!(entry["status"], "fetched", "{url}: {entry}");
        assert_eq!(entry["body"], "", "{url}: {entry}");
        assert_eq!(
            entry["stylesheetRefused"].as_bool(),
            Some(expected_refused),
            "{url}: {entry}"
        );
        assert_eq!(
            entry["contentType"].as_str(),
            content_type,
            "{url}: {entry}"
        );
    }
}

#[test]
fn served_limits_keep_script_requests_out_of_remote_intake() {
    // Reserved addresses give a refusal in intake without touching the network.
    let state = runtime_state(json!({}));
    let base = "http://localhost:3000/";
    for kind in [
        "fetch",
        "XMLHttpRequest",
        "img",
        "svg-image",
        "icon",
        "font",
    ] {
        let url = "https://127.0.0.1/resource";
        let output = runtime_output(vec![json!({"type": kind, "url": url, "method": "GET"})]);
        for served in [false, true] {
            let intake = read_runtime_resources(&output, served, base, &state, &[], &[]);
            let skipped = served && matches!(kind, "fetch" | "XMLHttpRequest");
            assert_eq!(
                intake.unavailable.is_empty(),
                skipped,
                "{kind}, served={served}"
            );
        }
    }
}

#[test]
fn local_imports_use_their_own_base_and_discover_cached_remote_dependencies_once() {
    let _lock = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("tempdir");
    let cache = dir.path().join("cache");
    let root = dir.path().join("dist");
    fs::create_dir_all(root.join("assets/theme")).expect("mkdir");
    let html = root.join("index.html");
    fs::write(
        &html,
        r#"<base href="/assets/"><style>@import "theme/app.css";</style>"#,
    )
    .expect("html");
    fs::write(
        root.join("assets/theme/app.css"),
        r#"@import "../fonts.css";"#,
    )
    .expect("app");
    let url = "https://cdn.example.test/inter.css";
    fs::write(
        root.join("assets/fonts.css"),
        format!(r#"@import "theme/app.css#cycle";@import "{url}";"#),
    )
    .expect("fonts");
    seed_remote_stylesheet(
        &cache,
        url,
        Some("text/css"),
        b"@font-face{font-family:A;src:local(A)}",
    );
    let _env = RemoteEnv::set(&cache);
    let intake = read_document_resources(&html, &root, "https://app.example.test/");
    assert!(intake.unavailable.is_empty(), "{:?}", intake.unavailable);
    assert_eq!(intake.records.len(), 1);
    assert_eq!(intake.worker.len(), 1);
    assert_eq!(intake.worker[url]["status"], "fetched");
}

#[test]
fn nested_local_imports_stop_at_the_depth_bound_without_inventing_a_response() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let html = root.join("index.html");
    fs::write(&html, r#"<style>@import "1.css";</style>"#).expect("html");
    for n in 1..=4 {
        fs::write(
            root.join(format!("{n}.css")),
            format!("@import \"{}.css\";", n + 1),
        )
        .expect("sheet");
    }
    let intake = read_document_resources(&html, root, "https://app.example.test/");
    assert!(intake.worker.is_empty());
    assert!(intake.records.is_empty());
    assert_eq!(
        intake.unavailable,
        ["https://app.example.test/5.css: local stylesheet import bound exceeded"]
    );
}
