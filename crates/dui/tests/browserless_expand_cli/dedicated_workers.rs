//! Use a real document build, including its assets, at the map/expand boundary.
use super::expanded::{expanded_text_by_id, report_json};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn run(root: &Path, args: &[&str]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_dui"))
        .env("HOME", root.join("home"))
        .env("DUI_OFFLINE", "1")
        .env("DUI_REMOTE_CACHE", "")
        .args(args)
        .output()
        .expect("run CLI");
    assert!(
        out.status.success(),
        "{args:?} {} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("JSON response")
}

fn write_application(app: &Path) {
    fs::create_dir_all(app.join("jobs")).expect("application directory");
    let sources = [
        (
            "index.html",
            r#"<!doctype html><meta charset="utf-8"><main>
<p id="classic"></p><p id="module"></p><p id="missing"></p>
<p id="failure"></p><p id="cancel">quiet</p>
</main><script src="./app.js"></script>"#,
        ),
        (
            "app.js",
            r#"
function start(label, file, type = "classic") {
  const output = value => {
    const result = document.createElement("span");
    result.textContent = value;
    document.getElementById(label).append(result);
  };
  const worker = new Worker("jobs/" + file, {type, name:label});
  worker.addEventListener("error", event => {
    event.preventDefault();
    output(event instanceof ErrorEvent ? "exception" : "load");
  });
  worker.onmessage = event => output(event.data);
  return worker;
}
const classic = start("classic", "classic.js");
const state = {entries:[["key","one"],["key","two"]]};
classic.postMessage(state);
state.entries[0][1] = "changed";
start("module","module.js","module").postMessage(3);
start("missing","missing.js");
start("failure","failure.js").postMessage(1);
start("cancel","cancel.js").terminate();"#,
        ),
        (
            "jobs/classic.js",
            r#"
importScripts("./label.js");
onmessage = event => {
  const params = new URLSearchParams(event.data.entries);
  postMessage(name + "-" + label + "-" + params.getAll("key").join("-"));
};"#,
        ),
        ("jobs/label.js", "self.label = 'red';"),
        (
            "jobs/module.js",
            r#"
import { double } from "./math.js";
addEventListener("message", ({data}) => postMessage(name + "-" + double(data)));"#,
        ),
        ("jobs/math.js", "export function double(n) {return 2*n}"),
        (
            "jobs/failure.js",
            "onmessage = () => {throw Error('worker listener')};",
        ),
        ("jobs/cancel.js", "postMessage('unexpected');"),
    ];
    for (name, source) in sources {
        fs::write(app.join(name), source).expect("built asset");
    }
}

fn execute(root: &Path, app: &Path, model: &Path, size: (&str, &str)) -> (String, Value) {
    let report = root.join("execution.json");
    let out = root.join("expanded.json");
    let component = "index.html#document";
    let response = run(
        root,
        &[
            "expand",
            model.to_str().expect("model"),
            "--component",
            component,
            "--execute",
            "--execute-root",
            app.to_str().expect("root"),
            "--execute-html",
            app.join("index.html").to_str().expect("html"),
            "--execute-route",
            "/",
            "--execute-base-url",
            "https://dui.invalid/",
            "--width",
            size.0,
            "--height",
            size.1,
            "--out",
            out.to_str().expect("out"),
            "--execution-report",
            report.to_str().expect("report"),
        ],
    );
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let document = fs::read_to_string(out).expect("materialized model");
    let result = report_json(&report);
    assert_eq!(result["secondRun"]["same"], true, "{}", result["secondRun"]);
    (document, result)
}

fn expand(root: &Path, app: &Path, model: &Path, size: (&str, &str), label: &str) -> String {
    let component = "index.html#document";
    let (document, result) = execute(root, app, model, size);
    for (id, text) in [
        ("classic", label),
        ("module", "module-6"),
        ("missing", "load"),
        ("failure", "exception"),
        ("cancel", "quiet"),
    ] {
        assert_eq!(
            expanded_text_by_id(&document, component, id).as_deref(),
            Some(text),
            "{id}"
        );
    }
    assert_eq!(result["errors"], json!([]));
    let network = &result["network"];
    assert_eq!(network["pending"], json!([]));
    let snapshots = network["workers"].as_array().expect("worker records");
    assert_eq!(snapshots.len(), 5);
    for (job, (state, received, sent, errors)) in snapshots.iter().zip([
        ("ready", 1, 1, 0),
        ("ready", 1, 1, 0),
        ("failed", 0, 0, 1),
        ("ready", 1, 0, 1),
        ("terminated", 0, 0, 0),
    ]) {
        assert_eq!(job["status"], state);
        assert_eq!(job["received"], received);
        assert_eq!(job["sent"], sent);
        assert_eq!(job["errors"], errors);
    }
    assert_eq!(network["failed"][0]["reason"], "worker-script-missing");
    let import = network["answered"]
        .as_array()
        .expect("loads")
        .iter()
        .find(|f| f["url"] == "https://dui.invalid/jobs/label.js")
        .expect("actual worker dependency");
    assert_eq!(import["type"], "worker-import");
    assert_eq!(import["workerId"], 1);
    let hash = import["sha256"].as_str().expect("worker artifact digest");
    assert_eq!(hash.len(), 64);
    // The CLI summarizes internal artifact reads. The seven files are
    // the document, its controller, three loaded workers and two imports.
    assert_eq!(result["metrics"]["buildEvidence"]["runtimeFiles"], 7);
    hash.to_owned()
}

#[test]
fn local_worker_replies_errors_and_cancellation_reach_the_materialized_model() {
    let dir = tempfile::tempdir().expect("private session");
    let root = dir.path().canonicalize().expect("working directory");
    let app = root.join("build");
    write_application(&app);
    let map = run(&root, &["map", app.to_str().expect("app")]);
    assert!(map.get("browser").is_some_and(Value::is_null));
    let model = Path::new(map["output"].as_str().expect("map")).join("source-model.json");
    let small = expand(&root, &app, &model, ("390", "844"), "classic-red-one-two");
    let large = expand(&root, &app, &model, ("1440", "920"), "classic-red-one-two");
    assert_eq!(small, large);
    fs::write(app.join("jobs/label.js"), "self.label = 'blue';")
        .expect("only the imported worker asset changed");
    let after = expand(&root, &app, &model, ("390", "844"), "classic-blue-one-two");
    assert_ne!(small, after);
}

#[test]
fn worker_exceptions_and_rejections_do_not_discard_the_page_or_leak_values() {
    let dir = tempfile::tempdir().expect("private session");
    let root = dir.path().canonicalize().expect("working directory");
    let app = root.join("build");
    fs::create_dir(&app).expect("built application");
    fs::write(
        app.join("index.html"),
        r#"<!doctype html><main>
      <p id="live">waiting</p><p id="outside">untouched</p>
      </main><script src="app.js"></script>"#,
    )
    .expect("page");
    fs::write(app.join("app.js"), r#"
const live = document.getElementById("live");
const owner = document.getElementById("outside");
window.onunhandledrejection = () => {owner.textContent="leaked rejection"};
window.onerror = (message, filename, line, column, error) => {
  owner.textContent = error === null && filename.endsWith("/worker.js") ? "metadata" : "leaked error";
};
const w=new Worker("worker.js",{type:"module"});
w.onmessage=e=>{
  const reply=document.createElement("span");
  reply.textContent=e.data;
  live.replaceChildren(reply);
};
w.postMessage("started");"#).expect("controller");
    fs::write(
        app.join("worker.js"),
        r#"
const first=await new Promise(done=>{onmessage=e=>done(e.data)});
Promise.reject("worker promise");
setTimeout(()=>{throw new Error("worker timer")}, 1);
setTimeout(()=>postMessage(first+"-alive"), 2);"#,
    )
    .expect("worker");
    let map = run(&root, &["map", app.to_str().expect("app")]);
    assert!(map.get("browser").is_some_and(Value::is_null));
    let model = Path::new(map["output"].as_str().expect("map")).join("source-model.json");
    for size in [("390", "844"), ("1440", "920")] {
        let (document, result) = execute(&root, &app, &model, size);
        for (id, expected) in [("live", "started-alive"), ("outside", "metadata")] {
            assert_eq!(
                expanded_text_by_id(&document, "index.html#document", id).as_deref(),
                Some(expected)
            );
        }
        let errors = result["errors"].as_array().expect("worker diagnostics");
        assert_eq!(errors.len(), 2, "{errors:?}");
        for kind in ["worker-error", "worker-unhandled-rejection"] {
            assert!(
                errors
                    .iter()
                    .any(|e| e["type"] == kind && e["src"] == "https://dui.invalid/worker.js"),
                "{errors:?}"
            );
        }
        assert_eq!(result["completedWithoutFatalError"], true);
        assert_eq!(result["network"]["workers"][0]["sent"], 1);
        assert_eq!(result["network"]["pending"], json!([]));
        assert!(
            document.contains("page-errors"),
            "preserve the diagnostic in the model"
        );
    }
}
