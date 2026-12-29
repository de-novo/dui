//! Black-box tests for the offline viewer script packager.

mod shipped;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256, Sha384};
use tempfile::TempDir;

const PAGE: &str = "https://example.org/demo/";
const URL: &str = "https://cdn.example/pkg.js?v=1";
const BODY: &str = r#"throw Error("must never execute during packaging")"#;
const HEADERS: &str = concat!(
    "HTTP/2 200\r\n",
    "Access-Control-Allow-Origin: *\r\n",
    "Content-Type: text/javascript; charset=utf-8\r\n",
    "X-Ignored: private\r\n\r\n",
);

const CHILD_ARGS: &str = "DUI_PACKAGE_VIEWER_SCRIPTS_TEST_ARGS";

#[test]
fn run_child() {
    let Ok(encoded) = std::env::var(CHILD_ARGS) else {
        return;
    };
    let args: Vec<String> = serde_json::from_str(&encoded).expect("child arguments");
    if let Err(error) = crate::viewer_package::run(&args) {
        eprintln!("{error}");
        std::process::exit(1);
    }
    std::io::stdout().flush().expect("flush summary");
    std::process::exit(0);
}

fn summary(result: &Output) -> Value {
    let stdout = std::str::from_utf8(&result.stdout).expect("UTF-8 stdout");
    let line = stdout.lines().last().expect("summary line");
    let start = line.find('{').expect("summary after test harness prefix");
    serde_json::from_str(&line[start..]).expect("summary JSON")
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn script() -> String {
    let sri = STANDARD.encode(Sha384::digest(BODY.as_bytes()));
    format!(r#"<script src="{URL}" crossorigin="anonymous" integrity="sha384-{sri}"></script>"#)
}

struct Fixture {
    root: TempDir,
    output: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().expect("temporary capture directory");
        let output = root.path().join("dui-scripts");
        let fixture = Self { root, output };
        fixture.reset();
        fixture
    }

    fn capture(&self, extension: &str) -> PathBuf {
        self.root
            .path()
            .join(format!("{}.{extension}", digest(URL.as_bytes())))
    }

    fn reset(&self) {
        for (extension, data) in [("url", URL), ("headers", HEADERS), ("body", BODY)] {
            fs::write(self.capture(extension), data).expect("write capture");
        }
    }

    fn page(&self, html: &[u8]) -> PathBuf {
        let path = self.root.path().join(format!("{}.html", digest(html)));
        fs::write(&path, html).expect("write HTML");
        path
    }

    fn run(&self, pages: &[(&str, &Path)]) -> Output {
        let path = |p: &Path| p.to_str().expect("UTF-8 fixture path").to_owned();
        let mut args = vec![path(self.root.path()), path(&self.output)];
        for &(url, html) in pages {
            args.extend([url.to_owned(), path(html)]);
        }
        Command::new(std::env::current_exe().expect("example test executable"))
            .args(["--exact", "cli_tests::run_child", "--nocapture"])
            .env(
                CHILD_ARGS,
                serde_json::to_string(&args).expect("encode child arguments"),
            )
            .output()
            .expect("run package-viewer-scripts")
    }

    fn reject(&self, pages: &[(&str, &Path)], case: &str) {
        let result = self.run(pages);
        assert!(!result.status.success(), "{case} unexpectedly succeeded");
        assert!(
            !result.stderr.is_empty(),
            "{case} failed without a diagnostic"
        );
        assert_eq!(
            fs::symlink_metadata(&self.output)
                .expect_err("failed batch must leave no destination")
                .kind(),
            std::io::ErrorKind::NotFound,
            "{case}"
        );
    }
}

#[test]
fn walks_noscript_contents_when_packaging_an_inert_document() {
    let fixture = Fixture::new();
    let html = format!("<body><noscript>{}</noscript>", script());
    let page = fixture.page(html.as_bytes());
    let result = fixture.run(&[(PAGE, &page)]);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(summary(&result)["requests"], 1);
}

#[test]
fn follows_document_insertion_and_namespace_boundaries() {
    let visible = script();
    let missing = r#"<script src="https://other.example/missing.js"></script>"#;
    for html in [
        format!("<head><noscript>{visible}</noscript></head>"),
        format!("<head>{visible}</head><frameset>{missing}</frameset>{missing}"),
        format!("<body><p>page</p><frameset>{visible}</frameset>"),
        format!("<svg><template>{visible}</template></svg>"),
        format!("<math><template>{visible}</template></math>"),
        format!(
            "<svg><foreignObject><template>{missing}</template></foreignObject></svg>{visible}"
        ),
        format!("<template><div>text{missing}</div></template>{visible}"),
        format!("<head><template><span>{missing}</span></template></head><body>{visible}"),
    ] {
        let fixture = Fixture::new();
        let page = fixture.page(html.as_bytes());
        let result = fixture.run(&[(PAGE, &page)]);
        assert!(result.status.success(), "{html}: {result:?}");
        assert_eq!(summary(&result)["requests"], 1, "{html}");
    }
    for html in [
        format!("<frameset>{visible}</frameset>"),
        format!("<frameset></frameset>{visible}"),
    ] {
        let fixture = Fixture::new();
        let page = fixture.page(html.as_bytes());
        fixture.reject(&[(PAGE, &page)], &html);
    }
}

#[test]
fn binds_exact_html_shares_verified_bodies_and_omits_unrelated_headers() {
    let fixture = Fixture::new();
    let script = script();
    let first = format!(
        r#"<script src="/local.js"></script><base href="https://cdn.example/"><script src="pkg.js?v=1" crossorigin="anonymous"></script>{script}"#
    );
    let second = format!(
        "<template><script src=\"https://other.example/x\"></script></template>\r\n{script}\r\n"
    );
    let a = fixture.page(first.as_bytes());
    let b = fixture.page(second.as_bytes());
    let pages = [(PAGE, a.as_path()), (PAGE, b.as_path())];
    let result = fixture.run(&pages);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        summary(&result),
        json!({
            "documents": 2,
            "requests": 3,
            "withIntegrity": 2,
            "distinctUrls": 1,
            "files": 3
        })
    );

    let body_hash = digest(BODY.as_bytes());
    let body = fixture.output.join(format!("{body_hash}.js"));
    assert_eq!(fs::read(&body).expect("shared body"), BODY.as_bytes());
    assert_eq!(fs::read_dir(&fixture.output).expect("package").count(), 3);

    for html in [&first, &second] {
        let hash = digest(html.as_bytes());
        let path = fixture.output.join(format!("{hash}.json"));
        let expected = format!(
            concat!(
                r#"{{"version":1,"htmlSha256":"{}","responses":["#,
                r#"{{"url":"{}","finalUrl":"{}","redirected":false,"status":200,"#,
                r#""contentType":"text/javascript; charset=utf-8","#,
                r#""accessControlAllowOrigin":"*","sha256":"{}"}}]}}"#
            ),
            hash, URL, URL, body_hash
        );
        let bytes = fs::read(path).expect("HTML-bound manifest");
        assert_eq!(bytes, expected.as_bytes());
    }

    fs::write(&body, b"existing build").expect("mark existing package");
    assert!(!fixture.run(&pages).status.success());
    assert_eq!(fs::read(body).expect("preserved body"), b"existing build");
    assert_eq!(fs::read_dir(&fixture.output).expect("package").count(), 3);
}

#[test]
fn rejects_uncertain_inputs_before_publishing_any_document() {
    let fixture = Fixture::new();
    let script = script();
    let ok = fixture.page(script.as_bytes());
    let pages = [(PAGE, ok.as_path())];
    let sri = STANDARD.encode(Sha384::digest(BODY.as_bytes()));

    for bad in [
        script.replace("anonymous", "use-credentials"),
        script.replace("v=1", "v=2"),
        script.replace(&sri, "AQ=="),
        script.replace("src=", "async src="),
        script.replace("src=", "defer src="),
        script.replace(URL, "https://[invalid"),
        script.repeat(33),
        "<script src=\"/local.js\"></script>".to_owned(),
    ] {
        let other = fixture.page(bad.as_bytes());
        fixture.reject(&[(PAGE, &ok), (PAGE, &other)], &bad);
    }
    for url in [
        "https://[invalid",
        "file:///demo/",
        "https://user@example.org/",
    ] {
        fixture.reject(&[(PAGE, &ok), (url, &ok)], url);
    }
    fixture.reject(&[], "no documents");
    let invalid = fixture.page(b"\xff");
    fixture.reject(&[(PAGE, &ok), (PAGE, &invalid)], "invalid HTML UTF-8");

    for headers in [
        HEADERS.replace("200", "404"),
        HEADERS.replace('*', "https://example.org"),
        HEADERS.replace("Access-Control-Allow-Origin: *\r\n", ""),
        HEADERS.replace("text/javascript", "text/plain"),
        format!("HTTP/2 302\r\n\r\n{HEADERS}"),
        HEADERS.replace("X-Ignored", "Content-Type"),
        HEADERS.replace("X-Ignored", "Set-Cookie"),
        HEADERS.replace("X-Ignored", "Location"),
        HEADERS.replace("X-Ignored", "Content-Range"),
        HEADERS.replace("X-Ignored", "Content-Encoding"),
        HEADERS.replace("X-Ignored: private", "Content-Length: 1"),
        HEADERS.trim().to_owned(),
    ] {
        fs::write(fixture.capture("headers"), &headers).expect("alter headers");
        fixture.reject(&pages, &headers);
    }
    fixture.reset();
    fs::write(fixture.capture("body"), "modified").expect("alter body");
    fixture.reject(&pages, "integrity mismatch");
    fixture.reset();
    fs::write(fixture.capture("url"), "https://other.example").expect("alter URL");
    fixture.reject(&pages, "capture URL mismatch");
    fixture.reset();

    let large = fixture.page(format!("{script} ").as_bytes());
    for (path, limit) in [
        (fixture.capture("url"), 8192),
        (fixture.capture("headers"), 65536),
        (fixture.capture("body"), 2 * 1024 * 1024),
        (large.clone(), 16 * 1024 * 1024),
    ] {
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .expect("open input")
            .set_len(limit + 1)
            .expect("extend input");
        fixture.reject(&[(PAGE, &large)], "oversized input");
        fixture.reset();
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;

        for path in [
            fixture.capture("url"),
            fixture.capture("headers"),
            fixture.capture("body"),
            ok.clone(),
        ] {
            let target = path.with_extension("saved");
            fs::rename(&path, &target).expect("save regular input");
            symlink(&target, &path).expect("link input");
            fixture.reject(&pages, "linked input");
            fs::remove_file(&path).expect("remove link");
            fs::rename(target, path).expect("restore input");
        }

        let target = fixture.root.path().join("existing");
        fs::create_dir(&target).expect("existing directory");
        symlink(&target, &fixture.output).expect("link destination");
        assert!(!fixture.run(&pages).status.success());
        assert_eq!(
            fs::read_link(&fixture.output).expect("preserved link"),
            target
        );
        assert_eq!(fs::read_dir(target).expect("untouched target").count(), 0);
    }
}

#[test]
fn preserves_first_request_order_per_document_across_shared_captures() {
    let fixture = Fixture::new();
    let other = "https://cdn.example/a.js?v=2&lang=en";
    let key = digest(other.as_bytes());
    for (extension, data) in [("url", other), ("headers", HEADERS), ("body", BODY)] {
        fs::write(fixture.root.path().join(format!("{key}.{extension}")), data).expect("capture");
    }
    let z = script();
    let a = z.replace(URL, &other.replace('&', "&amp;"));
    let first = fixture.page(format!("<!doctype html><head>{z}{a}{z}</head>").as_bytes());
    let second = fixture.page(format!("<!doctype html><body>{a}{a}{z}</body>").as_bytes());
    let result = fixture.run(&[(PAGE, &first), ("https://example.org/other/", &second)]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        summary(&result),
        json!({"documents":2,"requests":6,"withIntegrity":6,"distinctUrls":2,"files":3})
    );
    let hash = digest(BODY.as_bytes());
    assert_eq!(fs::read_dir(&fixture.output).expect("package").count(), 3);
    assert_eq!(
        fs::read(fixture.output.join(format!("{hash}.js"))).expect("body"),
        BODY.as_bytes()
    );
    for (page, urls) in [(first, [URL, other]), (second, [other, URL])] {
        let html = digest(&fs::read(page).expect("HTML"));
        let bytes = fs::read(fixture.output.join(format!("{html}.json"))).expect("manifest");
        let records = urls.map(|url| json!({
            "url":url,"finalUrl":url,"redirected":false,"status":200,
            "contentType":"text/javascript; charset=utf-8","accessControlAllowOrigin":"*","sha256":hash
        }));
        assert_eq!(
            serde_json::from_slice::<Value>(&bytes).expect("JSON"),
            json!({"version":1,"htmlSha256":html,"responses":records})
        );
    }
}

#[test]
fn checks_strongest_integrity_alternatives_and_counts_repeated_requests() {
    let fixture = Fixture::new();
    let weak = STANDARD.encode(Sha256::digest(BODY.as_bytes()));
    let wrong = STANDARD.encode(Sha384::digest(b"other"));
    let alternatives = format!("sha256-{weak} sha384-{wrong}");
    let valid = script().replace("sha384-", &format!("{alternatives} sha384-"));
    let invalid = script().replace(
        &format!(
            "sha384-{}",
            STANDARD.encode(Sha384::digest(BODY.as_bytes()))
        ),
        &alternatives,
    );
    let mixed = fixture.page(format!("{valid}{invalid}").as_bytes());
    fixture.reject(&[(PAGE, &mixed)], "only weaker digest matches on repeat");
    let over = fixture.page(valid.repeat(33).as_bytes());
    fixture.reject(&[(PAGE, &over)], "33 requests");
    let limit = fixture.page(valid.repeat(32).as_bytes());
    let result = fixture.run(&[(PAGE, &limit)]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        summary(&result),
        json!({"documents":1,"requests":32,"withIntegrity":32,"distinctUrls":1,"files":2})
    );
}
