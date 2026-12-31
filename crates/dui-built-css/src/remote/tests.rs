//! Tests of the remote intake: the cache, the policy and the request shape.

use super::network::{follow, get_request, rfc3339};
use super::*;
use std::{fs, path::Path};

fn resource(url: &str, body: &[u8]) -> RemoteResource {
    RemoteResource {
        url: url.to_owned(),
        final_url: format!("{url}?final"),
        status: 200,
        content_type: Some("text/css; charset=utf-8".into()),
        access_control_allow_origin: Some("*".into()),
        request_origin: None,
        sha256: sha256_hex(body),
        bytes: body.to_vec(),
        fetched_at: "2026-12-08T00:00:00Z".into(),
        replayed: false,
    }
}

fn cors_resource(url: &str, body: &[u8]) -> RemoteResource {
    RemoteResource {
        request_origin: Some(DOCUMENT_ORIGIN.to_owned()),
        ..resource(url, body)
    }
}

/// Process-global cache and offline state guarded so parallel tests never observe
/// it. The returned guard restores the previous environment when dropped.
fn offline_cache_guard(cache: &Path) -> impl Drop {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    struct Guard {
        _lock: std::sync::MutexGuard<'static, ()>,
        cache_before: Option<std::ffi::OsString>,
    }
    impl Drop for Guard {
        fn drop(&mut self) {
            // SAFETY: the lock is held for the guard's whole lifetime, so no other
            // test in this process observes these variables concurrently.
            unsafe {
                match self.cache_before.as_ref() {
                    Some(before) => std::env::set_var("DUI_REMOTE_CACHE", before),
                    None => std::env::remove_var("DUI_REMOTE_CACHE"),
                }
                std::env::remove_var("DUI_OFFLINE");
            }
        }
    }
    let lock = LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let cache_before = std::env::var_os("DUI_REMOTE_CACHE");
    // SAFETY: paired with the drop restoration under the same lock.
    unsafe {
        std::env::set_var("DUI_REMOTE_CACHE", cache);
        std::env::set_var("DUI_OFFLINE", "1");
    }
    Guard {
        _lock: lock,
        cache_before,
    }
}

#[test]
fn stored_entries_replay_with_provenance_and_reject_tampered_blobs() {
    let dir = tempfile::tempdir().expect("tempdir");
    let url = "https://fonts.example.test/sheet.css";
    let original = resource(url, b"@font-face{font-family:A;src:url(a.woff2)}");
    store(dir.path(), &original).expect("store");
    let hit = cached(dir.path(), url, RequestMode::NoCors).expect("replayed");
    assert!(hit.replayed);
    assert_eq!(hit.bytes, original.bytes);
    assert_eq!(hit.final_url, original.final_url);
    assert_eq!(hit.content_type, original.content_type);
    assert_eq!(
        hit.access_control_allow_origin,
        original.access_control_allow_origin
    );
    assert_eq!(hit.fetched_at, original.fetched_at);
    assert_eq!(hit.mime_essence().as_deref(), Some("text/css"));
    fs::write(dir.path().join("blobs").join(&original.sha256), b"changed").expect("tamper");
    assert!(
        cached(dir.path(), url, RequestMode::NoCors).is_none(),
        "a tampered blob is a miss"
    );
}

#[test]
fn the_first_entry_for_an_unchanged_response_keeps_its_provenance() {
    let dir = tempfile::tempdir().expect("tempdir");
    let url = "https://fonts.example.test/font.woff2";
    let first = resource(url, b"wOF2 same body");
    let mut again = resource(url, b"wOF2 same body");
    again.fetched_at = "2026-12-08T00:00:01Z".into();
    assert_eq!(
        store(dir.path(), &first).expect("store").fetched_at,
        first.fetched_at
    );
    let kept = store(dir.path(), &again).expect("store again");
    assert_eq!(kept.fetched_at, first.fetched_at);
    assert!(!kept.replayed);
    let hit = cached(dir.path(), url, RequestMode::NoCors).expect("replayed");
    assert_eq!(hit.fetched_at, first.fetched_at);
    let mut changed = resource(url, b"wOF2 new body");
    changed.fetched_at = "2026-12-08T00:00:02Z".into();
    assert_eq!(
        store(dir.path(), &changed).expect("store changed").sha256,
        changed.sha256
    );
    let hit = cached(dir.path(), url, RequestMode::NoCors).expect("replayed");
    assert_eq!(hit.sha256, changed.sha256);
    assert_eq!(hit.fetched_at, changed.fetched_at);
}

#[test]
fn policy_refuses_private_hosts_credentials_and_other_schemes() {
    for raw in [
        "http://127.0.0.1/a.css",
        "https://localhost/a.css",
        "https://10.0.0.2/a.css",
        "https://[::1]/a.css",
        "https://user:pw@fonts.example.test/a.css",
        "https://intranet/a.css",
    ] {
        let url = url::Url::parse(raw).expect("url");
        assert!(check_url_policy(&url).is_err(), "{raw} must be refused");
    }
    assert!(normalize_url("ftp://fonts.example.test/a.css").is_err());
    assert_eq!(
        normalize_url("https://fonts.example.test/a.css#x").expect("normalized"),
        "https://fonts.example.test/a.css"
    );
    assert!(
        check_url_policy(&url::Url::parse("https://fonts.example.test/a.css").expect("url"))
            .is_ok()
    );
}

#[test]
fn only_a_declared_non_css_content_type_is_a_proven_stylesheet_refusal() {
    let typed = |content_type: Option<&str>| RemoteResource {
        content_type: content_type.map(str::to_owned),
        ..resource("https://styles.example.test/a.css", b".a{}")
    };
    assert!(!typed(Some("text/css; charset=utf-8")).stylesheet_refused());
    assert!(!typed(Some("Text/CSS")).stylesheet_refused());
    assert!(typed(Some("text/plain")).stylesheet_refused());
    assert!(typed(Some("text/html; charset=utf-8")).stylesheet_refused());
    // A browser still applies these, so their rules stay unknown rather than absent.
    assert!(!typed(None).stylesheet_refused());
    assert!(!typed(Some("")).stylesheet_refused());
    assert!(!typed(Some("   ")).stylesheet_refused());
    assert!(!typed(Some("application/x-unknown-content-type")).stylesheet_refused());
    assert!(!typed(Some("application/x-unknown-content-type; charset=utf-8")).stylesheet_refused());
    assert!(stylesheet_content_type_refused(Some("text/plain")));
    assert!(!stylesheet_content_type_refused(None));
    assert!(!stylesheet_content_type_refused(Some("")));
    assert!(!stylesheet_content_type_refused(Some(
        "application/x-unknown-content-type"
    )));
    assert_eq!(describe_content_type(None), "no content type");
    assert_eq!(describe_content_type(Some("")), "empty content type");
    assert_eq!(describe_content_type(Some("   ")), "empty content type");
    assert_eq!(
        describe_content_type(Some("application/x-unknown-content-type")),
        "application/x-unknown-content-type"
    );
}

#[test]
fn cors_and_no_cors_entries_key_separately_and_replay_their_own_mode() {
    let dir = tempfile::tempdir().expect("tempdir");
    let url = "https://cdn.example.test/face.ttf";
    let plain = resource(url, b"without origin");
    let cors = cors_resource(url, b"with origin");
    store(dir.path(), &plain).expect("store no-cors");
    store(dir.path(), &cors).expect("store cors");
    let plain_hit = cached(dir.path(), url, RequestMode::NoCors).expect("no-cors hit");
    assert_eq!(plain_hit.bytes, b"without origin");
    assert_eq!(plain_hit.request_origin, None);
    let cors_hit = cached(dir.path(), url, RequestMode::Cors).expect("cors hit");
    assert_eq!(cors_hit.bytes, b"with origin");
    assert_eq!(cors_hit.request_origin.as_deref(), Some(DOCUMENT_ORIGIN));
}

#[test]
fn a_legacy_entry_without_an_origin_is_a_cors_miss_even_offline() {
    // An entry written before modes existed (no `requestOrigin`, original key shape)
    // recorded the response to a request without `Origin`. A server that varies on
    // `Origin` may answer a CORS-mode request differently, so the entry must not be
    // replayed for one: the CORS-mode fetch is a cache miss.
    let dir = tempfile::tempdir().expect("tempdir");
    let url = "https://cdn.example.test/face.ttf";
    store(dir.path(), &resource(url, b"legacy body")).expect("store legacy");
    assert!(
        cached(dir.path(), url, RequestMode::Cors).is_none(),
        "the legacy no-Origin entry is not a CORS hit"
    );
    let _guard = offline_cache_guard(dir.path());
    let miss = fetch(url, MAX_FONT_BYTES, RequestMode::Cors).expect_err("cors miss");
    assert_eq!(miss, "offline: the remote resource cache has no copy");
    // The same entry still serves the no-cors requests it was fetched with.
    let hit = fetch(url, MAX_FONT_BYTES, RequestMode::NoCors).expect("no-cors replay");
    assert_eq!(hit.bytes, b"legacy body");
}

/// A loopback HTTP server that answers one request and reports the exact request head
/// it received. `get_request` is exercised directly because `fetch` rightly refuses
/// loopback hosts as a server-side request forgery guard; the request shape this
/// builds is the one the guarded path sends.
fn serve_once(
    answer: impl Fn(&str) -> String + Send + 'static,
) -> (u16, std::sync::mpsc::Receiver<String>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            use std::io::{Read, Write};
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") && head.len() < 8192 {
                if stream.read(&mut byte).unwrap_or(0) == 0 {
                    break;
                }
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head).into_owned();
            let response = answer(&head);
            let _ = stream.write_all(response.as_bytes());
            let _ = tx.send(head);
        }
    });
    (port, rx)
}

fn test_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(false)
        .max_redirects(0)
        .http_status_as_error(false)
        .accept_encoding("")
        .proxy(None)
        .build()
        .into()
}

#[test]
fn cors_requests_carry_the_document_origin_and_no_cors_requests_do_not() {
    // The loopback server answers `Access-Control-Allow-Origin: *` only when the
    // request carries an `Origin` header, the object-store CDN behavior this mode
    // exists for. The CORS-mode request observes `*`; the no-cors request observes
    // no header at all.
    for (mode, origin_expected, acao_expected) in [
        (RequestMode::Cors, Some(DOCUMENT_ORIGIN), Some("*")),
        (RequestMode::NoCors, None, None),
    ] {
        let (port, rx) = serve_once(|head| {
            let acao = if head.lines().any(|line| {
                line.eq_ignore_ascii_case("origin: https://dui.local")
                    || line.to_ascii_lowercase().starts_with("origin:")
            }) {
                "access-control-allow-origin: *\r\n"
            } else {
                ""
            };
            format!("HTTP/1.1 200 OK\r\ncontent-type: font/ttf\r\ncontent-length: 4\r\n{acao}\r\n",)
        });
        let url = format!("http://127.0.0.1:{port}/face.ttf");
        let agent = test_agent();
        let request = get_request(&agent, &url, mode, AskAs::Browser);
        let headers = request.headers_ref().expect("headers");
        assert_eq!(
            headers.get("origin").and_then(|value| value.to_str().ok()),
            origin_expected,
            "the built request carries the mode's origin shape"
        );
        let mut response = request.call().expect("loopback call");
        let head = rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("request head");
        let response_head = response
            .headers()
            .iter()
            .map(|(name, value)| format!("{name}: {}", value.to_str().unwrap_or("<binary>")))
            .collect::<Vec<_>>()
            .join("\n");
        eprintln!(
            "{mode:?} exchange — request head as received by the server:\n{head}response status {} with headers:\n{response_head}",
            response.status()
        );
        match mode {
            RequestMode::Cors => assert!(
                head.lines()
                    .any(|line| line.to_ascii_lowercase().starts_with("origin:")),
                "the wire request carries an Origin header: {head}"
            ),
            RequestMode::NoCors => assert!(
                !head
                    .lines()
                    .any(|line| line.to_ascii_lowercase().starts_with("origin:")),
                "the wire request carries no Origin header: {head}"
            ),
        }
        assert_eq!(
            response
                .headers()
                .get("access-control-allow-origin")
                .and_then(|value| value.to_str().ok()),
            acao_expected,
            "the conditional server answers the two modes differently: {head}"
        );
        let _ = response.body_mut().read_to_vec();
    }
}

/// The heads of the requests that `ask` sends to a server of the test, which gives `answers` in
/// turn, and what `ask` says.
fn asked<T>(answers: &[&str], ask: impl FnOnce(&str) -> T) -> (Vec<String>, T) {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let base = format!("http://{}", listener.local_addr().expect("an address"));
    std::thread::scope(|scope| {
        let server = scope.spawn(|| {
            let mut heads = Vec::new();
            let mut answers = answers.iter();
            loop {
                let (mut stream, _) = listener.accept().expect("a request");
                let lines = BufReader::new(&stream).lines().map_while(Result::ok);
                let head: Vec<_> = lines.take_while(|line| !line.is_empty()).collect();
                if head.is_empty() {
                    return heads;
                }
                heads.push(head.join("\n").to_ascii_lowercase());
                let answer = answers.next().unwrap_or(&"500 Asked too often\r\n");
                let head =
                    format!("HTTP/1.1 {answer}connection: close\r\ncontent-length: 0\r\n\r\n");
                stream.write_all(head.as_bytes()).expect("an answer");
            }
        });
        let said = ask(&base);
        // A connection without a request ends the server.
        drop(std::net::TcpStream::connect(
            base.trim_start_matches("http://"),
        ));
        (server.join().expect("the server"), said)
    })
}

fn user_agents(heads: &[String]) -> Vec<&str> {
    let lines = heads.iter().flat_map(|head| head.lines());
    lines
        .filter_map(|line| line.strip_prefix("user-agent: "))
        .collect()
}

#[test]
fn a_picture_is_asked_for_as_dui_and_a_stylesheet_and_a_font_as_a_browser() {
    let dui = format!(
        "dui/{} (+https://github.com/de-novo/dui)",
        env!("CARGO_PKG_VERSION")
    );
    let browser = USER_AGENT.to_ascii_lowercase();
    for (file, mode, name, expected) in [
        ("a.png", RequestMode::NoCors, AskAs::Dui, dui.as_str()),
        ("a.css", RequestMode::NoCors, AskAs::Browser, &browser),
        ("a.woff2", RequestMode::Cors, AskAs::Browser, &browser),
    ] {
        // The name stays the same where a redirect leads.
        let moved = format!("302 Found\r\nlocation: /moved/{file}\r\n");
        let (heads, said) = asked(&[&moved, "200 OK\r\n"], |base| {
            follow(&format!("{base}/{file}"), 9, mode, name, &|_| Ok(()))
        });
        assert!(said.is_ok(), "{said:?}");
        assert_eq!(user_agents(&heads), [expected, expected]);
        for head in &heads {
            let mut names: Vec<_> = head
                .lines()
                .skip(1)
                .filter_map(|line| line.split(':').next())
                .collect();
            names.sort_unstable();
            // Nothing else is said, such as the page that shows the file.
            let origin = (mode == RequestMode::Cors).then_some("origin");
            let expected = ["accept", "host"]
                .into_iter()
                .chain(origin)
                .chain(["user-agent"]);
            assert_eq!(names, expected.collect::<Vec<_>>(), "{head}");
        }
    }
}

#[test]
fn a_picture_that_a_server_refuses_to_dui_is_not_asked_for_again() {
    for refusal in ["401 Unauthorized", "403 Forbidden", "429 Too Many Requests"] {
        let (heads, said) = asked(&[&format!("{refusal}\r\n"), "200 OK\r\n"], |base| {
            let url = format!("{base}/a.png");
            follow(&url, 9, RequestMode::NoCors, AskAs::Dui, &|_| Ok(()))
        });
        assert_eq!(heads.len(), 1, "{heads:?}");
        assert_eq!(said.err(), Some(format!("HTTP {}", &refusal[..3])));
    }
}

#[test]
fn rfc3339_formats_unix_seconds() {
    assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
    assert_eq!(rfc3339(1_735_689_600), "2025-01-01T00:00:00Z");
    assert_eq!(rfc3339(1_796_256_000 + 3_723), "2026-12-03T01:02:03Z");
}

/// Puts a file of `size` bytes among the blobs, last used `minutes` ago. It takes no real space.
fn blob_used(cache: &Path, name: &str, size: u64, minutes: u64) -> std::path::PathBuf {
    let path = cache.join("blobs").join(sha256_hex(name.as_bytes()));
    fs::create_dir_all(cache.join("blobs")).expect("blobs");
    let file = fs::File::create(&path).expect("blob");
    file.set_len(size).expect("size");
    let used = std::time::SystemTime::now() - std::time::Duration::from_secs(minutes * 60);
    file.set_modified(used).expect("time");
    path
}

#[test]
fn a_full_cache_gives_up_what_was_not_used_for_the_longest_time() {
    let cache = tempfile::tempdir().expect("tempdir");
    let _guard = offline_cache_guard(cache.path());
    let third = MAX_CACHE_BYTES / 3;
    let newer = blob_used(cache.path(), "newer", third, 120);
    let oldest = blob_used(cache.path(), "oldest", third, 300);
    let in_use = blob_used(cache.path(), "in use", MAX_CACHE_BYTES - 2 * third, 5);
    let picture = sha256_hex(b"picture");
    store_blob(&picture, b"picture").expect("room for a new picture");
    assert!(!oldest.exists());
    assert!(newer.exists() && in_use.exists());
    assert_eq!(cached_blob(&picture), Ok(Some(b"picture".to_vec())));
}

#[test]
fn reading_a_blob_keeps_it_when_room_is_needed() {
    let cache = tempfile::tempdir().expect("tempdir");
    let _guard = offline_cache_guard(cache.path());
    let shown = sha256_hex(b"shown");
    store_blob(&shown, b"shown").expect("stored");
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
    let path = cache.path().join("blobs").join(&shown);
    let file = fs::File::options().append(true).open(&path).expect("blob");
    file.set_modified(long_ago).expect("time");
    let other = blob_used(cache.path(), "other", MAX_CACHE_BYTES - 5, 120);
    assert!(holds_blob(&shown));
    store_blob(&sha256_hex(b"new"), b"new").expect("room");
    assert!(path.exists() && !other.exists());
}

#[test]
fn a_cache_full_of_blobs_in_use_removes_none_of_them() {
    let cache = tempfile::tempdir().expect("tempdir");
    let _guard = offline_cache_guard(cache.path());
    let in_use = blob_used(cache.path(), "in use", MAX_CACHE_BYTES - 1, 5);
    let small = blob_used(cache.path(), "small", 1, 300);
    let error = store_blob(&sha256_hex(b"picture"), b"picture").expect_err("no room");
    assert_eq!(error, "the remote resource cache is full of files in use");
    assert!(in_use.exists() && small.exists());
}

#[test]
fn the_entry_of_a_removed_blob_is_a_miss_and_can_be_stored_again() {
    let cache = tempfile::tempdir().expect("tempdir");
    let _guard = offline_cache_guard(cache.path());
    let url = "https://cdn.example/a.css";
    let sheet = resource(url, b"a{}");
    store(cache.path(), &sheet).expect("stored");
    fs::remove_file(cache.path().join("blobs").join(&sheet.sha256)).expect("removed");
    assert!(cached(cache.path(), url, RequestMode::NoCors).is_none());
    store(cache.path(), &sheet).expect("stored again");
    assert!(cached(cache.path(), url, RequestMode::NoCors).is_some());
}

/// What each of the two processes of the next test does: it stores and reads its own pictures.
#[test]
#[ignore = "run by two_processes_share_a_full_cache"]
fn a_process_that_stores_pictures() {
    let name = std::env::var("DUI_TEST_PROCESS").expect("run by the other test");
    for number in 0..200 {
        let body = format!("{name} {number}").into_bytes();
        let sha256 = sha256_hex(&body);
        store_blob(&sha256, &body).expect("room");
        assert_eq!(cached_blob(&sha256), Ok(Some(body)));
    }
    // Nothing that this process used is gone, whatever the other one removed.
    for number in 0..200 {
        assert!(holds_blob(&sha256_hex(
            format!("{name} {number}").as_bytes()
        )));
    }
}

#[test]
fn two_processes_share_a_full_cache() {
    let cache = tempfile::tempdir().expect("tempdir");
    // Full with old files, some of them small, so that both processes have to remove some.
    for number in 0..100 {
        blob_used(cache.path(), &format!("small {number}"), 20, 500 - number);
    }
    let rest = MAX_CACHE_BYTES - 100 * 20;
    blob_used(cache.path(), "shown", rest - 1000, 5);
    blob_used(cache.path(), "large", 1000, 120);
    blob_used(cache.path(), "larger", 100_000, 110);
    let process = |name: &str| {
        std::process::Command::new(std::env::current_exe().expect("tests"))
            .args(["--ignored", "--exact"])
            .arg("remote::tests::a_process_that_stores_pictures")
            .env("DUI_REMOTE_CACHE", cache.path())
            .env("DUI_TEST_PROCESS", name)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("process")
    };
    let both = [process("one"), process("two")];
    for process in both {
        let ended = process.wait_with_output().expect("end");
        let said = String::from_utf8_lossy(&ended.stdout);
        assert!(
            ended.status.success() && said.contains("1 passed"),
            "{said}"
        );
    }
    let blobs = fs::read_dir(cache.path().join("blobs")).expect("blobs");
    let held: u64 = blobs
        .map(|blob| blob.expect("blob").metadata().expect("size").len())
        .sum();
    assert!(held <= MAX_CACHE_BYTES, "{held}");
}
