//! A followed page asks for files that its project ships as they are: they come from the disk.
use super::{BrowserlessExecutionJob, BrowserlessRenderer, Renderer, Server, Value, fs, json};

const PAGE: &str = "<!doctype html><p></p><script type=\"module\" src=\"/main.js\"></script>";

fn run(script: &str, public: &std::path::Path) -> (Value, Vec<String>) {
    let server = Server::new(PAGE, &[("/main.js", "text/javascript", script)]);
    let root = tempfile::tempdir().expect("served scratch");
    let html = root.path().join("index.html");
    fs::write(&html, "").expect("input");
    let job = BrowserlessExecutionJob {
        served: true,
        served_address: Some(server.address.ip()),
        base_url: format!("http://{}/", server.address),
        artifact_root: root.path().into(),
        html,
        state: json!({"_duiPublicFolder": public}),
        ..BrowserlessExecutionJob::default()
    };
    let result = BrowserlessRenderer::new().execute_browserless(&job);
    let mut asked = server.asked();
    asked.sort();
    (result.expect("served worker").output, asked)
}

#[test]
fn a_page_reads_the_public_files_of_its_project_without_the_server() {
    let project = tempfile::tempdir().expect("project");
    let public = project.path().join("public");
    fs::create_dir_all(public.join("locales/en us")).expect("folders");
    fs::write(
        public.join("locales/en us/common.json"),
        r#"{"word":"one"}"#,
    )
    .expect("file");
    fs::write(public.join("two.txt"), "two").expect("file");
    let (report, asked) = run(
        "const answer = await fetch('/locales/en%20us/common.json?v=1');
const { word } = await answer.json();
const request = new XMLHttpRequest(); request.open('GET', '/two.txt');
await new Promise((done) => { request.onload = done; request.send(); });
document.querySelector('p').textContent =
  [word, request.responseText, answer.headers.get('content-type'), new URL(answer.url).pathname]
    .join(' ');",
        &public,
    );
    let html = report["html"].as_str().expect("html");
    let shown = "<p>one two application/json /locales/en%20us/common.json</p>";
    assert!(html.contains(shown), "{html}");
    assert_eq!(asked, ["/", "/main.js"]);
    // The caller finds out from these whether the picture is still the newest.
    let inputs = report["served"]["inputs"].as_array().expect("inputs");
    let files: Vec<_> = inputs
        .iter()
        .filter(|input| input["destination"] == "empty")
        .map(|input| input["url"].as_str().expect("address"))
        .collect();
    assert_eq!(files.len(), 2, "{inputs:?}");
    assert!(files.iter().all(|url| url.starts_with("file:///")));
    assert!(files[0].ends_with("/public/locales/en%20us/common.json"));
}

#[test]
fn a_request_without_a_public_file_still_waits() {
    let project = tempfile::tempdir().expect("project");
    let public = project.path().join("public");
    fs::create_dir_all(public.join("folder")).expect("folder");
    fs::write(project.path().join("secret.txt"), "secret").expect("file");
    fs::write(public.join("file.txt"), "file").expect("file");
    #[cfg(unix)]
    std::os::unix::fs::symlink("../secret.txt", public.join("link.txt")).expect("link");
    let addresses = [
        "/api/user",
        "/folder",
        "/link.txt",
        "/%2e%2e%2fsecret.txt",
        "http://127.0.0.1:1/file.txt",
    ];
    let script = format!(
        "for (const url of {}) fetch(url).then(() => document.querySelector('p').append(url));
fetch('/file.txt', {{ method: 'POST' }}).then(() => document.querySelector('p').append('sent'));",
        json!(addresses)
    );
    let (report, asked) = run(&script, &public);
    let html = report["html"].as_str().expect("html");
    assert!(html.contains("<p></p>"), "{html}");
    let pending = report["network"]["pending"].as_array().expect("requests");
    assert_eq!(pending.len(), addresses.len() + 1, "{pending:?}");
    assert_eq!(asked, ["/", "/main.js"]);
}
