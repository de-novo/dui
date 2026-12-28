use super::expanded::{expanded_text_by_id, report_json};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

#[test]
fn worker_navigators_share_window_facts_but_have_independent_prototypes() {
    let dir = tempfile::tempdir().expect("private session");
    let root = dir.path().canonicalize().expect("working directory");
    let app = root.join("build");
    fs::create_dir(&app).expect("build");
    let html = app.join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><main><p id="classic"></p><p id="module"></p></main>
<script src="app.js"></script>"#,
    )
    .expect("page");
    fs::write(
        app.join("app.js"),
        r#"
Navigator.prototype.owner = "window";
for (const type of ["classic", "module"]) {
  const worker = new Worker(type + ".js", {type, name: type});
  worker.onmessage = ({data}) => {
    const span = document.createElement("span");
    span.textContent = [navigator.language, isSecureContext, crossOriginIsolated,
      Object.getPrototypeOf(navigator) === Navigator.prototype, navigator.owner, ...data].join("|");
    document.getElementById(type).append(span);
  };
  worker.postMessage(navigator.language);
}"#,
    )
    .expect("controller");
    let probe = r#"
const proto = Object.getPrototypeOf(navigator);
const independent = proto === WorkerNavigator.prototype && !("owner" in proto);
proto.owner = self.name;
self.onmessage = ({data}) => postMessage([
  navigator.language, navigator.languages[0] === data, isSecureContext,
  crossOriginIsolated, independent, navigator.owner
]);"#;
    fs::write(app.join("classic.js"), "importScripts('probe.js');").expect("classic");
    fs::write(app.join("module.js"), "import './probe.js';").expect("module");
    fs::write(app.join("probe.js"), probe).expect("worker probe");

    let run = |command: &mut Command| -> Value {
        let out = command
            .env("HOME", root.join("home"))
            .env("DUI_OFFLINE", "1")
            .env("DUI_REMOTE_CACHE", "")
            .output()
            .expect("run CLI");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).expect("CLI JSON")
    };
    let map = run(Command::new(env!("CARGO_BIN_EXE_dui")).arg("map").arg(&app));
    assert!(map.get("browser").is_some_and(Value::is_null));
    let model = Path::new(map["output"].as_str().expect("map")).join("source-model.json");
    let component = "index.html#document";
    for language in ["en-US", "ko-KR"] {
        for (width, height) in [("390", "844"), ("1440", "920")] {
            let out = root.join(format!("expanded-{language}-{width}.json"));
            let report = root.join(format!("execution-{language}-{width}.json"));
            let response = run(Command::new(env!("CARGO_BIN_EXE_dui"))
                .arg("expand")
                .arg(&model)
                .args(["--component", component, "--execute", "--execute-root"])
                .arg(&app)
                .arg("--execute-html")
                .arg(&html)
                .args([
                    "--execute-route",
                    "/",
                    "--execute-base-url",
                    "https://dui.invalid/",
                ])
                .args([
                    "--language",
                    language,
                    "--width",
                    width,
                    "--height",
                    height,
                    "--out",
                ])
                .arg(&out)
                .arg("--execution-report")
                .arg(&report));
            assert_eq!(response["execution"]["status"], "executed", "{response}");
            let document = fs::read_to_string(out).expect("expanded model");
            let result = report_json(&report);
            assert_eq!(result["secondRun"]["same"], true);
            assert_eq!(result["errors"], json!([]));
            assert_eq!(result["network"]["pending"], json!([]));
            let jobs = result["network"]["workers"].as_array().expect("workers");
            assert_eq!(jobs.len(), 2);
            for (job, kind) in jobs.iter().zip(["classic", "module"]) {
                assert_eq!(job["type"], kind);
                assert_eq!(job["status"], "ready");
                assert_eq!(job["received"], 1);
                assert_eq!(job["sent"], 1);
                assert_eq!(job["errors"], 0);
                let expected = format!(
                    "{language}|true|false|true|window|{language}|true|true|false|true|{kind}"
                );
                assert_eq!(
                    expanded_text_by_id(&document, component, kind),
                    Some(expected),
                    "{width}x{height} {kind}"
                );
            }
        }
    }
}
