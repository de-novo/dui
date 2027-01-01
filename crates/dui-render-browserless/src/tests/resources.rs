//! Modules, stylesheets, links and requests answered from the build or the state.

use super::*;

#[test]
fn client_modules_resolve_assets_against_web_urls_without_exposing_local_files() {
    let directory = tempfile::tempdir().expect("fixture");
    let build = directory.path().join("build");
    fs::create_dir_all(build.join("assets")).expect("build");
    let html = build.join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><html><body>
<script type="module">document.body.dataset.inline = import.meta.url;</script>
<script type="module" src="/assets/Main.js"></script></body></html>"#,
    )
    .expect("html");
    fs::write(
        build.join("assets/Main.js"),
        r#"
document.body.dataset.image = new URL('./My Icon.SVG', import.meta.url).href;
const chunk = await import(new URL('./chunk.js', import.meta.url).href);
document.body.dataset.chunk = chunk.url;
try { await import('https://elsewhere.example/assets/chunk.js') }
catch { document.body.dataset.external = 'blocked' }
"#,
    )
    .expect("module");
    fs::write(
        build.join("assets/chunk.js"),
        "export const url = import.meta.url",
    )
    .expect("chunk");
    let job = BrowserlessExecutionJob {
        served: false,
        served_address: None,
        time_zone: dui_ports::TimeZone::Utc,
        fixed_now: None,
        artifact_root: build.clone(),
        html,
        module: None,
        project_root: None,
        base_url: "https://site.example/catalog/start/".into(),
        width: 800,
        height: 600,
        state: serde_json::json!({"environment":{"resources":{}}}),
        bootstrap_js: None,
        measurement_feedback: None,
        probe_global: None,
        document_scripts: true,
        shell_classic_scripts: false,
        timeout: Duration::from_secs(10),
        wall_backstop: None,
        memory_cap_bytes: 512 * 1024 * 1024,
        output_size_cap_bytes: 64 * 1024 * 1024,
        opened_with: None,
        cancellation: None,
    };
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer.execute_browserless(&job).expect("execution");
    assert_eq!(output.output["settled"], true, "{}", output.output);
    let document = output.output["html"].as_str().expect("html");
    for expected in [
        "data-inline=\"https://site.example/catalog/start/\"",
        "data-image=\"https://site.example/assets/My%20Icon.SVG\"",
        "data-chunk=\"https://site.example/assets/chunk.js\"",
        "data-external=\"blocked\"",
    ] {
        assert!(document.contains(expected), "{document}");
    }
    assert!(!document.contains("file://"));
}

#[test]
fn stylesheet_load_and_error_handlers_execute_and_settle_media() {
    let directory = tempfile::tempdir().expect("fixture");
    let build = directory.path().join("build");
    fs::create_dir_all(&build).expect("build");
    fs::write(build.join("print-load.css"), "body { color: red; }").expect("sheet");
    fs::write(build.join("print-plain.css"), "body { color: blue; }").expect("sheet");
    fs::write(build.join("dynamic.css"), "body { color: green; }").expect("sheet");
    let html = build.join("index.html");
    fs::write(
            &html,
            r#"<!doctype html><html><head>
<link rel="stylesheet" href="/print-load.css" media="print" onload="this.onload=null;this.removeAttribute('media')">
<link rel="stylesheet" href="/print-plain.css" media="print">
<link rel="stylesheet" href="/missing.css" media="print" onerror="this.setAttribute('data-error-ran','yes')">
<script type="module">
const link = document.createElement('link');
link.rel = 'stylesheet';
link.href = '/dynamic.css';
link.media = 'print';
link.setAttribute('onload', "this.media='all'");
document.head.appendChild(link);
</script>
</head><body><main>fixture</main></body></html>"#,
        )
        .expect("html");
    let job = BrowserlessExecutionJob {
        served: false,
        served_address: None,
        time_zone: dui_ports::TimeZone::Utc,
        fixed_now: None,
        artifact_root: build.clone(),
        html,
        module: None,
        project_root: None,
        base_url: "https://dui.local/".into(),
        width: 800,
        height: 600,
        state: serde_json::json!({"environment":{"resources":{}}}),
        bootstrap_js: None,
        measurement_feedback: None,
        probe_global: None,
        document_scripts: true,
        shell_classic_scripts: false,
        timeout: Duration::from_secs(10),
        wall_backstop: None,
        memory_cap_bytes: 512 * 1024 * 1024,
        output_size_cap_bytes: 64 * 1024 * 1024,
        opened_with: None,
        cancellation: None,
    };
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer.execute_browserless(&job).expect("execution");
    assert_eq!(output.output["settled"], true, "{}", output.output);
    let sheets = output.output["stylesheets"]
        .as_array()
        .expect("stylesheets");
    let media = |href: &str| {
        sheets
            .iter()
            .find(|sheet| sheet["href"] == href)
            .map(|sheet| (sheet["status"].clone(), sheet["media"].clone()))
    };
    assert_eq!(
        media("/print-load.css"),
        Some((serde_json::json!("readable"), serde_json::json!(""))),
        "{sheets:?}"
    );
    assert_eq!(
        media("/print-plain.css"),
        Some((serde_json::json!("readable"), serde_json::json!("print"))),
        "{sheets:?}"
    );
    assert_eq!(
        media("/dynamic.css"),
        Some((serde_json::json!("readable"), serde_json::json!("all"))),
        "{sheets:?}"
    );
    assert_eq!(
        media("/missing.css").map(|(status, _)| status),
        Some(serde_json::json!("unreadable")),
        "{sheets:?}"
    );
    assert!(
        output.output["html"]
            .as_str()
            .expect("html")
            .contains("data-error-ran=\"yes\""),
        "{}",
        output.output["html"]
    );
}

#[test]
fn xhr_preserves_response_types_bytes_and_resource_boundaries() {
    let result = run_resource_fixture(
        r#"
function request(path, kind) {
  return new Promise(resolve => {
    const x = new XMLHttpRequest();
    x.open("GET", path);
    x.responseType = kind;
    x.onload = () => resolve(x);
    x.onerror = () => resolve(null);
    x.send();
  });
}
const [local, buffer, declared, remote, denied, json, bad, empty, plain] = await Promise.all([
  request('/raw.png','blob'), request('/raw.png','arraybuffer'),
  request('/label','blob'), request('https://assets.example/raw','arraybuffer'),
  request('https://assets.example/denied','blob'), request('/valid','json'),
  request('/malformed','json'), request('/empty','json'), request('/label',''),
]);
let guard = '';
try { void local.responseText; } catch (e) { guard = e.name; }
const bytes = b => new Uint8Array(b).join(',');
const checks = [
  local.response instanceof Blob, local.response?.type === 'image/png',
  local.response instanceof Blob && bytes(await local.response.arrayBuffer()) === '0,255,254,117',
  buffer.response instanceof ArrayBuffer && bytes(buffer.response) === '0,255,254,117',
  declared.response instanceof Blob && await declared.response.text() === '안녕',
  declared.response?.type === 'text/plain',
  remote.response instanceof ArrayBuffer && bytes(remote.response) === '255,0,128',
  denied === null, json.response?.count === 7, bad.response === null, empty.response === null,
  plain.response === '안녕' && plain.responseText === plain.response,
  guard === 'InvalidStateError',
];
document.body.textContent = checks.every(Boolean) ? 'verified responses' : checks.join(',');
request('/unknown','blob');
"#,
        serde_json::json!({
            "resources":{
                "/label":{"body":"안녕","contentType":"text/plain"},
                "/valid":{"body":{"count":7}},
                "/malformed":{"body":"{"},
                "/empty":{"body":""}
            },
            "remoteResources":{
                "https://assets.example/raw":{"status":"fetched","bodyBase64":"/wCA","contentType":"application/octet-stream","accessControlAllowOrigin":"*"},
                "https://assets.example/denied":{"status":"fetched","body":"hidden","contentType":"text/plain"}
            }
        }),
        &[("raw.png", &[0, 255, 254, 117])],
    );
    assert!(
        result["html"]
            .as_str()
            .is_some_and(|h| h.contains("<body>verified responses</body>")),
        "{} {}",
        result["html"],
        result["errors"]
    );
    assert_eq!(
        result["network"]["answered"]
            .as_array()
            .expect("answered")
            .len(),
        8
    );
    assert_eq!(
        result["network"]["failed"][0]["url"],
        "https://assets.example/denied"
    );
    assert_eq!(
        result["network"]["pending"][0]["url"],
        "https://dui.local/unknown"
    );
}

#[test]
fn link_relations_answer_the_reference_engine_supported_tokens() {
    let result = run_timer_fixture(
        r#"
const link = document.createElement('link').relList;
const anchor = document.createElement('a').relList;
const area = document.createElement('area').relList;
const supported = ['alternate', 'apple-touch-icon', 'apple-touch-icon-precomposed', 'canonical',
  'compression-dictionary', 'dns-prefetch', 'icon', 'manifest', 'modulepreload', 'next', 'preconnect',
  'prefetch', 'preload', 'prerender', 'stylesheet', 'STYLESHEET', 'Prefetch'];
const unsupported = ['author', 'bookmark', 'expect', 'help', 'license', 'nofollow', 'noopener', 'prev',
  'search', 'shortcut', 'mask-icon', 'serviceworker', ''];
let thrown = '';
try { document.createElement('div').classList.supports('x'); } catch (error) { thrown = error.name; }
const checks = [
  supported.every(token => link.supports(token)),
  unsupported.every(token => !link.supports(token)),
  ['noopener', 'noreferrer', 'opener', 'NoOpener'].every(token => anchor.supports(token) && area.supports(token)),
  !anchor.supports('prefetch') && !area.supports('stylesheet'),
  thrown === 'TypeError',
];
document.body.textContent = checks.every(Boolean) ? 'reference tokens' : checks.join(',');
"#,
    );
    assert!(
        result["html"]
            .as_str()
            .is_some_and(|h| h.contains("<body>reference tokens</body>")),
        "{} {}",
        result["html"],
        result["errors"]
    );
}

#[test]
fn prefetch_links_load_build_files_and_keep_other_targets_pending() {
    let result = run_resource_fixture(
        r#"
const events = [];
function link(rel, href) {
  const element = document.createElement('link');
  element.rel = rel;
  element.href = href;
  element.onload = () => events.push('load ' + href);
  element.onerror = () => events.push('error ' + href);
  document.head.appendChild(element);
}
link('prefetch', '/page.html');
link('prefetch', '/docs');
link('prefetch', '/missing.html');
link('prefetch', 'https://cdn.example/next.html');
link('next prefetch', '/second.html');
setTimeout(() => { document.body.dataset.events = events.join('|') || 'none'; }, 50);
"#,
        serde_json::json!({"resources": {}}),
        &[
            ("page.html", b"<p>page</p>"),
            ("second.html", b"<p>second</p>"),
            ("docs/index.html", b"<p>docs</p>"),
        ],
    );
    assert!(
        result["html"]
            .as_str()
            .is_some_and(|h| h.contains("data-events=\"load /page.html|load /second.html\"")),
        "{} {}",
        result["html"],
        result["errors"]
    );
    let pending: Vec<&str> = result["network"]["pending"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["type"] == "prefetch")
        .filter_map(|entry| entry["url"].as_str())
        .collect();
    assert_eq!(
        pending,
        vec![
            "https://dui.local/docs",
            "https://dui.local/missing.html",
            "https://cdn.example/next.html"
        ],
        "{}",
        result["network"]
    );
    let answered: Vec<&str> = result["network"]["answered"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["type"] == "prefetch" && entry["source"] == "local-file")
        .filter_map(|entry| entry["url"].as_str())
        .collect();
    assert_eq!(
        answered,
        vec![
            "https://dui.local/page.html",
            "https://dui.local/second.html"
        ],
        "{}",
        result["network"]
    );
}

#[test]
fn icon_links_are_not_page_resources() {
    let result = run_resource_fixture(
        r#"
const events = [];
function icon(rel, href) {
  const link = document.createElement('link');
  link.rel = rel;
  link.href = href;
  link.onload = () => events.push('load ' + href);
  link.onerror = () => events.push('error ' + href);
  link.addEventListener('load', () => events.push('listener load ' + href));
  link.addEventListener('error', () => events.push('listener error ' + href));
  document.head.appendChild(link);
  return link;
}
icon('icon', '/favicon.svg');
icon('icon', '/missing.ico');
icon('shortcut icon', 'https://assets.example/favicon.png');
const later = icon('help', '/missing-later.ico');
const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
const image = document.createElementNS('http://www.w3.org/2000/svg', 'image');
image.setAttribute('href', '/missing-image.svg');
svg.appendChild(image);
document.body.appendChild(svg);
setTimeout(() => {
  later.rel = 'icon';
  later.href = '/favicon.svg';
  setTimeout(() => { document.body.dataset.events = events.join('|') || 'none'; }, 50);
}, 10);
"#,
        serde_json::json!({"resources": {}}),
        &[(
            "favicon.svg",
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        )],
    );
    assert!(
        result["html"]
            .as_str()
            .is_some_and(|h| h.contains("data-events=\"none\"")),
        "{} {}",
        result["html"],
        result["errors"]
    );
    let entries: Vec<&serde_json::Value> = ["answered", "failed", "pending"]
        .iter()
        .flat_map(|status| result["network"][*status].as_array().into_iter().flatten())
        .collect();
    assert!(
        entries.iter().all(|entry| entry["type"] != "icon"
            && !entry["url"]
                .as_str()
                .is_some_and(|url| url.contains(".ico") || url.contains("favicon"))),
        "{}",
        result["network"]
    );
    // SVG external references are still document requests.
    assert!(
        entries.iter().any(|entry| entry["type"] == "svg-image"
            && entry["url"] == "https://dui.local/missing-image.svg"),
        "{}",
        result["network"]
    );
}

#[test]
fn replacing_a_shared_image_releases_only_that_consumers_request() {
    for keep_second in [true, false] {
        let output = run_resource_fixture(
            &format!(
                r#"
const a = document.body.appendChild(new Image());
const b = document.body.appendChild(new Image());
a.src = b.src = 'https://media.example/stale.png';
setTimeout(() => {{
  a.src = '/ok.svg';
  if (!{keep_second}) b.removeAttribute('src');
}},10);
"#
            ),
            serde_json::json!({"resources":{}}),
            &[(
                "ok.svg",
                br#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="3"></svg>"#,
            )],
        );
        assert_eq!(output["errors"], serde_json::json!([]), "{output}");
        let network = &output["network"];
        let count = |bucket: &str, path: &str| {
            network[bucket]
                .as_array()
                .expect("requests")
                .iter()
                .filter(|r| r["url"].as_str().is_some_and(|url| url.ends_with(path)))
                .count()
        };
        assert_eq!(
            count("pending", "/stale.png"),
            usize::from(keep_second),
            "{network}"
        );
        assert_eq!(count("answered", "/ok.svg"), 1, "{network}");
    }
}

#[test]
fn a_unique_query_answer_wins_and_ambiguous_or_foreign_paths_stay_pending() {
    let result = run_resource_fixture(
        r#"
const req = query => ({ method: "POST", body: JSON.stringify({query, operationName:"Show"}) });
const response = await fetch("/api", req("query Show { item }"));
document.body.textContent = await response.clone().text();
fetch("/duplicate");
fetch("https://outside.invalid/api", req("query Show { item }"));
fetch("https://other.invalid/data?query=a&query=b&extensions=bad");
"#,
        serde_json::json!({"resources":{
            "/api":[
                {"request":{"method":"GET"},"body":"wrong method"},
                {"request":{"graphql":{"query":"query Show { item }","operationName":"Hide"}},"body":"wrong operation"},
                {"request":{"method":"post","graphql":{"query":"query Show { item }","operationName":"Show"}},"body":"selected"}
            ],
            "/duplicate":[{"body":"one"},{"body":"two"}]
        }}),
        &[],
    );
    assert!(
        result["html"]
            .as_str()
            .expect("html")
            .contains("<body>selected</body>"),
        "{result}"
    );
    let ledger = &result["network"];
    assert_eq!(
        ledger["answered"].as_array().expect("answered").len(),
        1,
        "{ledger}"
    );
    let pending = ledger["pending"].as_array().expect("pending");
    assert_eq!(pending.len(), 3, "{ledger}");
    assert!(
        pending
            .iter()
            .any(|entry| entry["url"] == "https://dui.local/duplicate")
    );
    assert!(
        pending
            .iter()
            .any(|entry| entry["url"] == "https://outside.invalid/api"
                && entry["reason"] == "the request method is not GET")
    );
    assert!(
        pending
            .iter()
            .any(|entry| entry["graphqlBody"] == "duplicate-query-parameter")
    );
}

#[test]
fn inline_answers_and_unavailable_connections_leave_distinct_evidence() {
    let result = run_timer_fixture(
        r#"
const socket=new WebSocket("wss://outside.invalid/socket");
const source=new EventSource("/stream");
socket.close();
source.close();
const sent=navigator.sendBeacon("/beacon","payload");
const response=await fetch("data:text/plain,hello");
document.body.textContent=[socket.readyState,source.readyState,sent,await response.text()].join("|");
fetch("data:text/plain,hidden",{method:"POST"});
"#,
    );
    assert!(
        result["html"]
            .as_str()
            .expect("html")
            .contains("<body>3|2|false|hello</body>"),
        "{result}"
    );
    let ledger = &result["network"];
    assert_eq!(ledger["answered"][0]["url"], "data:", "{ledger}");
    assert_eq!(ledger["answered"][0]["bytes"], 5);
    let pending = ledger["pending"].as_array().expect("pending");
    for kind in ["WebSocket", "EventSource", "sendBeacon", "fetch"] {
        assert_eq!(
            pending.iter().filter(|entry| entry["type"] == kind).count(),
            1,
            "{ledger}"
        );
    }
    assert!(!ledger.to_string().contains("hidden"));
}

// The page of a build can stand beside `dist/`, with its files only in there.
#[test]
fn a_file_only_below_dist_answers_and_the_root_comes_first() {
    let output = run_built_document(
        r#"<!doctype html><html><head><link rel="stylesheet" href="/only.css"></head><body><script type="module">
const read = async (path) => {
  const response = await fetch(path);
  return `${response.status} ${(await response.text()).trim()}`;
};
document.body.dataset.shown = [await read("/only.txt"), await read("/both.txt")].join();
</script></body></html>"#,
        "https://dui.local/",
        (800, 600),
        serde_json::json!({}),
        &[
            ("dist/only.css", b"p { color: red; }"),
            ("dist/only.txt", b"below dist"),
            ("dist/both.txt", b"below dist"),
            ("both.txt", b"root"),
        ],
        None,
        None,
    );
    let html = output["html"].as_str().expect("html");
    assert!(
        html.contains(r#"data-shown="200 below dist,200 root""#),
        "{html}"
    );
    let sheet = &output["stylesheets"][0];
    assert_eq!(sheet["status"], "readable", "{sheet}");
    assert_eq!(sheet["cssText"], "p { color: red; }", "{sheet}");
}

#[test]
fn a_recorded_sheet_answers_an_address_with_a_fragment() {
    let output = run_built_document(
        r#"<!doctype html><html><head><link rel="stylesheet" href="https://cdn.example/a.css?v=%23#x"></head><body></body></html>"#,
        "https://dui.local/",
        (800, 600),
        serde_json::json!({"environment": {"remoteResources": {
            "https://cdn.example/a.css?v=%23": {
                "status": "fetched",
                "body": "p { color: red; }",
                "contentType": "text/css",
                "finalUrl": "https://cdn.example/a.css?v=%23",
                "sha256": "00",
            },
        }}}),
        &[],
        None,
        None,
    );
    let sheet = &output["stylesheets"][0];
    assert_eq!(sheet["status"], "readable", "{sheet}");
    assert_eq!(sheet["cssText"], "p { color: red; }", "{sheet}");
}
