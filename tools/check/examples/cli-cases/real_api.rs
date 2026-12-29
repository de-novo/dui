//! Capture against a real API (#56): which answers are live, mocked or blocked (#450), the
//! digest of each response body (#451), and that neither the authorization header nor a private
//! body reaches the archive.
use super::{Case, Path, PathBuf, Result, Value, array, copy, env, fs, hosts, json, path, string};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering::SeqCst},
    },
    thread,
    time::{Duration, Instant},
};

const TOKEN: &str = "Bearer dui-ephemeral-secret-998123";
const PRIVATE: &str = "dui-private-response-body-sentinel-451";
const FIXTURE: &str = r#"{"marker":"fixture-exact-response","rune":"live-rune"}"#;
const FIXTURE_DIGEST: &str = "56ad503573a8c60ce794aaaba3975e63513784c595e1d2b4e796e2294b579d73";
const READY: &str = "[data-testid=live-api-ready]";
const HASHES_READY: &str = "[data-testid=hash-evidence-ready]";
const SAME_ORIGIN_READY: &str = "[data-testid=same-origin-ready]";

/// What the API server has seen.
#[derive(Default)]
struct Seen {
    mutations: AtomicU32,
    shelves: AtomicU32,
    slow: AtomicU32,
    slow_peak: AtomicU32,
    cookies: Mutex<Vec<String>>,
}

fn answer(seen: &Seen, request: &hosts::Request) -> hosts::Page {
    use hosts::Page;
    let get = request.method == "GET";
    let page = match request.path.as_str() {
        _ if request.method == "OPTIONS" => Page::new(204, "text/plain", ""),
        "/api/mutate" if request.method == "POST" => {
            seen.mutations.fetch_add(1, SeqCst);
            Page::json(200, &json!({"mutated":true}))
        }
        "/api/shelf" if get && request.header("authorization") != TOKEN => {
            Page::json(401, &json!({"error":"unauthorized"}))
        }
        "/api/shelf" if get => {
            seen.shelves.fetch_add(1, SeqCst);
            Page::json(200, &live_shelf())
        }
        // The page sends its own token here. No manifest header supplies it.
        slow if slow.starts_with("/api/slow/") => {
            if request.header("authorization") == "Bearer page-token" {
                let running = seen.slow.fetch_add(1, SeqCst) + 1;
                seen.slow_peak.fetch_max(running, SeqCst);
                thread::sleep(Duration::from_millis(1500));
                seen.slow.fetch_sub(1, SeqCst);
                Page::json(200, &json!({"part":slow["/api/slow/".len()..]}))
            } else {
                Page::json(401, &json!({}))
            }
        }
        "/api/session" if get => {
            Page::json(200, &json!({"ok":true})).with("set-cookie", "sid=from-api; Path=/")
        }
        "/api/whoami" if get => {
            let cookie = request.header("cookie");
            if let Ok(mut cookies) = seen.cookies.lock() {
                cookies.push(cookie.to_owned());
            }
            Page::json(200, &json!({"cookie":cookie}))
        }
        // This request never gets an answer.
        "/api/hang" => loop {
            thread::park();
        },
        "/api/banner" if get => Page::json(200, &live_banner()),
        "/api/live-shelf" if get => Page::new(200, "application/json", FIXTURE),
        "/api/private" if get => Page::json(200, &private_body()),
        "/api/redirect" if get => {
            Page::new(302, "text/plain", "redirecting").with("location", "/api/live-shelf")
        }
        "/api/no-content" if get => Page::new(204, "text/plain", ""),
        _ => Page::new(404, "text/plain", ""),
    };
    page.with("access-control-allow-origin", "*").with(
        "access-control-allow-headers",
        "Authorization, Content-Type",
    )
}
fn live_shelf() -> Value {
    json!({"title":"Live Shelf From Server"})
}
fn live_banner() -> Value {
    json!({"banner":"Live Banner"})
}
fn private_body() -> Value {
    json!({"ok":true,"secret":PRIVATE})
}

/// The evidence of an answered request.
fn evidence(origin: &str, body: &str) -> Value {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(body);
    let hash: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    json!({"status":200,"provenance":origin,"sha256":hash,"bytes":body.len()})
}
fn blocked() -> Value {
    json!({"provenance":"blocked-mutation"})
}

struct App<'a> {
    c: &'a Case,
    api: String,
    dir: PathBuf,
}
struct Capture {
    cell: Value,
    output: PathBuf,
    home: String,
}
impl Capture {
    fn seen(&self) -> &Value {
        &self.cell["observation"]
    }
    fn response(&self, route: &str) -> &Value {
        &self.seen()["apiResponses"][route]
    }
    fn shows(&self, text: &str) {
        let seen = string(&self.seen()["text"]);
        assert!(seen.contains(text), "missing {text}: {seen}");
    }
    /// None of these values is in the archive or the database.
    fn omits(&self, secrets: &[&str]) -> Result {
        let mut files: Vec<_> = [
            "report.json",
            "manifest.json",
            "facts.json",
            "snapshot.json",
        ]
        .map(|name| self.output.join(name))
        .into_iter()
        .filter(|file| file.exists())
        .collect();
        ensure!(!files.is_empty(), "empty archive {}", self.output.display());
        files.push(Path::new(&self.home).join(".dui/dui.db"));
        for file in files {
            let bytes = fs::read(&file)?;
            for secret in secrets {
                let secret = secret.as_bytes();
                ensure!(
                    !bytes.windows(secret.len()).any(|part| part == secret),
                    "a secret value is in {}",
                    file.display()
                );
            }
        }
        Ok(())
    }
}
impl App<'_> {
    /// Capture a project whose manifest has these fields.
    fn capture(&self, project: &Path, name: &str, home: &str, fields: Value) -> Result<Capture> {
        let mut manifest = json!({"path":"/","widths":[768]});
        let target = manifest.as_object_mut().ok_or("invalid manifest")?;
        target.extend(fields.as_object().ok_or("invalid fields")?.clone());
        let file = project.join(format!("dui.{name}.json"));
        fs::write(&file, manifest.to_string())?;
        let home = self.c.home(home);
        let mut env = vec![
            ("HOME", home.as_str()),
            ("DUI_TEST_AUTH_HEADER", TOKEN),
            ("DUI_TEST_API_BASE", &self.api),
        ];
        // The same-origin server asks for the header only where the manifest supplies it.
        if manifest.get("apiHeaderEnv").is_some() {
            env.push(("DUI_EXPECTED_AUTH", TOKEN));
        }
        let args = ["run", path(project), path(&file)];
        let mut report = self.c.execute(&env, &args)?.json()?;
        let output = report["output"]
            .as_str()
            .ok_or_else(|| format!("{name}: {report}"))?
            .into();
        let cell = report["cells"][0].take();
        assert_eq!(cell["status"], "verified", "{name}: {cell}");
        Ok(Capture { cell, output, home })
    }
    fn toggle(&self, name: &str, home: &str, ready: &str, fields: Value) -> Result<Capture> {
        let mut all = json!({"tsconfig":"tsconfig.json","readySelector":ready});
        let target = all.as_object_mut().ok_or("invalid manifest")?;
        target.extend(fields.as_object().ok_or("invalid fields")?.clone());
        self.capture(&self.dir, name, home, all)
    }
    fn source(&self, text: &str) -> Result {
        Ok(fs::write(self.dir.join("main.tsx"), text)?)
    }
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let fixture = evidence("mock", FIXTURE);
    assert_eq!(fixture["sha256"], FIXTURE_DIGEST);
    assert_eq!(fixture["bytes"], 54);
    let seen = Arc::new(Seen::default());
    let api = hosts::origin({
        let seen = Arc::clone(&seen);
        move |request| answer(&seen, request)
    })?;
    let app = App {
        c,
        api,
        dir: c.app("toggle", "real-api-app")?,
    };
    let [live, hybrid] = live_and_hybrid(&app, &seen)?;
    let slow = slow_requests(&app, &seen)?;
    let origins = same_origin(&app)?;
    let hashes = body_digests(&app)?;
    let cookies = seen.cookies.lock().map_err(|_| "test server failed")?;
    Ok(json!({
        "ok": true,
        "liveShelfHits": seen.shelves.load(SeqCst),
        "mutationHits": seen.mutations.load(SeqCst),
        "liveProvenance": live.seen()["apiProvenance"],
        "hybridProvenance": hybrid.seen()["apiProvenance"],
        "sameOriginProvenance": origins,
        "responseBodyHashes": hashes,
        "secretRedacted": true,
        "privateBodyNotPersisted": true,
        "slowPeak": seen.slow_peak.load(SeqCst),
        "slowMs": slow.as_millis(),
        "cookiesSeen": *cookies,
    }))
}

/// Live answers carry the header from the environment. A mutation never leaves the page. In
/// hybrid mode a mock replaces only its own request.
fn live_and_hybrid(app: &App, seen: &Seen) -> Result<[Capture; 2]> {
    app.source(include_str!("real-api/shelf.tsx"))?;
    let headers = json!({"Authorization":"DUI_TEST_AUTH_HEADER"});
    let live = app.toggle(
        "live",
        "home",
        READY,
        json!({
            "apiMode": "live",
            "apiBaseUrl": "env:DUI_TEST_API_BASE",
            "apiProxyPrefix": "/api/",
            "apiHeaderEnv": headers,
            "mockResponses": {"/api/shelf":{"title":"Mocked Shelf Ignored In Live Mode"}},
        }),
    )?;
    assert!(seen.shelves.load(SeqCst) >= 1, "no authorized request");
    assert_eq!(seen.mutations.load(SeqCst), 0, "a mutation left the page");
    live.shows("Live Shelf From Server");
    let observed = live.seen();
    assert_eq!(observed["apiMode"], "live");
    assert_eq!(observed["apiProvenance"]["/api/shelf"], "live-api");
    assert_eq!(observed["apiProvenance"]["/api/mutate"], "blocked-mutation");
    mutation_blocked(&live);
    let live_api = |body: Value| evidence("live-api", &body.to_string());
    assert_eq!(*live.response("/api/shelf"), live_api(live_shelf()));
    assert_eq!(*live.response("/api/banner"), live_api(live_banner()));
    assert_eq!(*live.response("/api/mutate"), blocked());
    live.omits(&[TOKEN])?;

    let banner = json!({"banner":"Hybrid Mocked Banner"});
    let hybrid = app.toggle(
        "hybrid",
        "home",
        READY,
        json!({
            "apiMode": "hybrid",
            "apiBaseUrl": app.api,
            "apiProxyPrefix": "/api/",
            "apiHeaderEnv": headers,
            "mockResponses": {"/api/banner":banner},
        }),
    )?;
    hybrid.shows("Live Shelf From Server");
    hybrid.shows("Hybrid Mocked Banner");
    let origins = &hybrid.seen()["apiProvenance"];
    assert_eq!(origins["/api/shelf"], "live-api");
    assert_eq!(origins["/api/banner"], "mock");
    assert_eq!(*hybrid.response("/api/shelf"), live_api(live_shelf()));
    assert_eq!(
        *hybrid.response("/api/banner"),
        evidence("mock", &banner.to_string())
    );
    assert_eq!(*hybrid.response("/api/mutate"), blocked());
    Ok([live, hybrid])
}
fn mutation_blocked(capture: &Capture) {
    let blocked = array(&capture.seen()["blockedMutations"]);
    assert!(blocked.contains(&json!("POST /api/mutate")), "{blocked:?}");
}

/// Three slow requests run together with the page's own header, a response cookie returns to
/// the page, and a request without an answer is named instead of holding the capture.
fn slow_requests(app: &App, seen: &Seen) -> Result<Duration> {
    app.source(include_str!("real-api/slow.tsx"))?;
    let started = Instant::now();
    let slow = app.toggle(
        "slow",
        "home",
        READY,
        json!({"apiMode":"live","apiBaseUrl":app.api,"apiProxyPrefix":"/api/"}),
    )?;
    let elapsed = started.elapsed();
    slow.shows("a,b,c");
    let peak = seen.slow_peak.load(SeqCst);
    assert!(peak >= 3, "at most {peak} slow requests ran together");
    let errors = slow.seen()["apiErrors"].as_object();
    assert!(
        errors.is_none_or(serde_json::Map::is_empty),
        "the page's header did not reach the API: {errors:?}"
    );
    assert_eq!(slow.seen()["apiPending"], json!(["/api/hang"]));
    assert_eq!(
        *slow.response("/api/hang"),
        json!({"provenance":"live-api"})
    );
    assert!(elapsed < Duration::from_secs(15), "waited {elapsed:?}");
    Ok(elapsed)
}

/// The document, scripts, styles, fonts and images of the same server are not API requests.
fn same_origin(app: &App) -> Result<Value> {
    let project = app.c.dir.path().join("same-origin-api");
    copy(
        &env::current_dir()?.join("fixtures/same-origin-api"),
        &project,
    )?;
    let log = app.c.dir.path().join("same-origin-live.audit.jsonl");
    let headers = json!({"Authorization":"DUI_TEST_AUTH_HEADER"});
    let banner = json!({"/api/banner":{"banner":"Same-Origin Hybrid Mock"}});
    let mut origins = json!({});
    for (name, mocked, base, extra) in [
        (
            "live",
            false,
            true,
            json!({"apiMode":"live","apiHeaderEnv":headers,"env":{"DUI_AUDIT_LOG":log}}),
        ),
        (
            "prefix",
            false,
            true,
            json!({"apiMode":"live","apiProxyPrefix":"/api/","apiHeaderEnv":headers}),
        ),
        (
            "hybrid",
            true,
            true,
            json!({"apiMode":"hybrid","mockResponses":banner}),
        ),
        ("nobase", false, false, json!({"apiMode":"live"})),
    ] {
        let port = hosts::free_port()?;
        let mut fields = json!({
            "host": "command",
            "command": ["node", "server.mjs"],
            "port": port,
            "readySelector": SAME_ORIGIN_READY,
        });
        let target = fields.as_object_mut().ok_or("invalid manifest")?;
        target.extend(extra.as_object().ok_or("invalid fields")?.clone());
        if base {
            fields["apiBaseUrl"] = json!(format!("http://127.0.0.1:{port}"));
        }
        let home = format!("home-same-origin-{name}");
        let capture = app.capture(&project, name, &home, fields)?;
        let observed = capture.seen();
        assert_eq!(
            observed["apiProvenance"],
            json!({
                "/api/banner": if mocked { "mock" } else { "live-api" },
                "/api/mutate": "blocked-mutation",
                "/api/ping": "live-api",
                "/api/status": "live-api",
            }),
            "{name}"
        );
        let live: &[_] = if mocked {
            &["/api/ping", "/api/status"]
        } else {
            &["/api/banner", "/api/ping", "/api/status"]
        };
        assert_eq!(observed["liveApiRequests"], json!(live), "{name}");
        match name {
            "live" => {
                for text in [
                    "same-origin-pong",
                    "same-origin-healthy",
                    "Same-Origin Live Banner",
                ] {
                    capture.shows(text);
                }
                mutation_blocked(&capture);
                server_log(&fs::read_to_string(&log)?)?;
                capture.omits(&[TOKEN])?;
            }
            "hybrid" => capture.shows("Same-Origin Hybrid Mock"),
            _ => {}
        }
        origins[name] = observed["apiProvenance"].clone();
    }
    Ok(origins)
}
/// The browser asked for every static file without the API header, and for no mutation.
fn server_log(text: &str) -> Result {
    let entries = text
        .lines()
        .filter(|line| !line.is_empty())
        .map(serde_json::from_str)
        .collect::<std::result::Result<Vec<Value>, _>>()?;
    for file in [
        "/",
        "/_next/static/chunks/app.js",
        "/_next/static/chunks/extra.js",
        "/_next/static/css/app.css",
        "/fonts/app.woff2",
        "/images/badge.svg",
        "/favicon.ico",
    ] {
        let mut requests = entries
            .iter()
            .filter(|entry| entry["url"] == file)
            .peekable();
        ensure!(requests.peek().is_some(), "no request for {file}");
        ensure!(
            requests.all(|entry| entry["hasAuth"] == false),
            "{file} received the API header"
        );
    }
    let any = |url: &str, key: &str, value: Value| {
        entries
            .iter()
            .any(|entry| entry["url"] == url && entry[key] == value)
    };
    ensure!(
        any("/api/ping", "authMatched", json!(true)),
        "/api/ping did not receive the API header"
    );
    ensure!(
        !any("/api/mutate", "method", json!("POST")),
        "a mutation reached the server"
    );
    Ok(())
}

/// The digest and length of each body in the three modes. A redirect, an empty answer and a
/// blocked mutation have neither.
fn body_digests(app: &App) -> Result<Value> {
    app.source(include_str!("real-api/hashes.tsx"))?;
    let live = json!({
        "apiBaseUrl": app.api,
        "apiProxyPrefix": "/api/",
        "apiHeaderEnv": {"Authorization":"DUI_TEST_AUTH_HEADER"},
    });
    let capture = |mode: &str, mocks: Value| -> Result<Capture> {
        let mut fields = if mode == "mock" {
            json!({})
        } else {
            live.clone()
        };
        fields["apiMode"] = json!(mode);
        if !mocks.is_null() {
            fields["mockResponses"] = mocks;
        }
        app.toggle(
            &format!("hash-{mode}"),
            &format!("home-hash-{mode}"),
            HASHES_READY,
            fields,
        )
    };
    let fixture: Value = serde_json::from_str(FIXTURE)?;
    let banners = ["Mock Mode Banner", "Hybrid Hash Banner"].map(|text| json!({"banner":text}));
    let mock = capture(
        "mock",
        json!({"/api/live-shelf":fixture,"/api/banner":banners[0]}),
    )?;
    let hybrid = capture("hybrid", json!({"/api/banner":banners[1]}))?;
    let live = capture("live", Value::Null)?;
    let digests = [
        (&mock, "mock", "mock", banners[0].to_string()),
        (&hybrid, "live-api", "mock", banners[1].to_string()),
        (&live, "live-api", "live-api", live_banner().to_string()),
    ];
    for (capture, shelf, banner, text) in &digests {
        assert_eq!(
            *capture.response("/api/live-shelf"),
            evidence(shelf, FIXTURE)
        );
        assert_eq!(*capture.response("/api/banner"), evidence(banner, text));
    }
    assert_eq!(
        *live.response("/api/private"),
        evidence("live-api", &private_body().to_string())
    );
    let redirect = live.response("/api/redirect");
    assert_eq!(redirect["provenance"], "live-api");
    for key in ["sha256", "bytes"] {
        assert!(redirect.get(key).is_none(), "{redirect}");
    }
    assert_eq!(
        *live.response("/api/no-content"),
        json!({"status":204,"provenance":"live-api"})
    );
    assert_eq!(*live.response("/api/mutate"), blocked());
    live.omits(&[TOKEN, PRIVATE])?;
    let shelf = |capture: &Capture| capture.response("/api/live-shelf").clone();
    Ok(json!({"mock":shelf(&mock),"hybrid":shelf(&hybrid),"live":shelf(&live)}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(url: &str, method: &str, authorized: bool) -> String {
        json!({"method":method,"url":url,"hasAuth":authorized,"authMatched":authorized}).to_string()
    }

    #[test]
    fn static_files_with_the_api_header_are_errors() {
        let mut lines: Vec<_> = [
            "/",
            "/_next/static/chunks/app.js",
            "/_next/static/chunks/extra.js",
            "/_next/static/css/app.css",
            "/fonts/app.woff2",
            "/images/badge.svg",
            "/favicon.ico",
        ]
        .map(|url| log(url, "GET", false))
        .into();
        assert!(server_log(&lines.join("\n")).is_err());
        lines.push(log("/api/ping", "GET", true));
        assert!(server_log(&lines.join("\n")).is_ok());
        for line in [
            log("/favicon.ico", "GET", true),
            log("/api/mutate", "POST", false),
        ] {
            lines.push(line);
            assert!(server_log(&lines.join("\n")).is_err());
            lines.pop();
        }
        lines.remove(2);
        assert!(server_log(&lines.join("\n")).is_err());
    }

    #[test]
    fn the_shelf_needs_its_token() {
        let seen = Seen::default();
        let request = |token: &str| hosts::Request {
            method: "GET".into(),
            path: "/api/shelf".into(),
            headers: [("authorization".to_owned(), token.to_owned())].into(),
            ..Default::default()
        };
        assert_eq!(answer(&seen, &request("")).status, 401);
        assert_eq!(seen.shelves.load(SeqCst), 0);
        assert_eq!(answer(&seen, &request(TOKEN)).status, 200);
        assert_eq!(seen.shelves.load(SeqCst), 1);
    }
}
