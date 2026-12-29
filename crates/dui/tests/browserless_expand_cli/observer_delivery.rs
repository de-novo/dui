//! A filtered mutation must leave the earlier Promise reaction first.
//! A write during delivery reserves a new microtask at the same checkpoint.
//! https://dom.spec.whatwg.org/#queue-a-mutation-record
use crate::expanded::expanded_text_by_id;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[test]
fn filtered_write_does_not_move_delivery_ahead_of_a_promise() {
    let site = tempfile::tempdir().expect("site");
    let root = site.path();
    let dist = root.join("dist");
    let home = root.join("home");
    fs::create_dir(&dist).expect("build directory");
    fs::create_dir(&home).expect("isolated home");
    fs::write(
        dist.join("index.html"),
        r#"<!doctype html><body><main id="result"></main><script src="./app.js"></script></body>"#,
    )
    .expect("page");
    fs::write(
        root.join("main.js"),
        r#"
Promise.resolve().then(() => {
  const target = document.createElement("div");
  const log = [];
  const observer = new MutationObserver(records => {
    log.push(records.map(record => record.attributeName).join("+"));
    if (records.some(record => record.attributeName === "first")) {
      target.setAttribute("nested", "1");
    }
  });
  observer.observe(target, {attributeFilter: ["first", "nested"]});
  target.setAttribute("ignored", "1");
  Promise.resolve().then(() => log.push("before"));
  target.setAttribute("first", "1");
  Promise.resolve().then(() => log.push("after")).then(() => {
    document.getElementById("result").textContent = log.join("/");
  });
});
"#,
    )
    .expect("client source");
    let build = Command::new(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../node_modules/esbuild/bin/esbuild"),
    )
    .current_dir(root)
    .args(["main.js", "--bundle", "--outfile=dist/app.js"])
    .output()
    .expect("build client");
    assert!(build.status.success(), "{build:?}");

    let cli = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
        command.env("HOME", &home).env("DUI_OFFLINE", "1");
        command
    };
    let mapped = cli().arg("map").arg(&dist).output().expect("dui map");
    assert!(mapped.status.success(), "{mapped:?}");
    let summary: Value = serde_json::from_slice(&mapped.stdout).expect("map summary");
    let archive = Path::new(summary["output"].as_str().expect("map archive"));
    let component = "index.html#document";
    for (width, height) in [(390, 844), (1440, 920)] {
        for run in 1..=2 {
            let out = root.join(format!("expanded-{width}-{run}.json"));
            let expanded = cli()
                .arg("expand")
                .arg(archive.join("source-model.json"))
                .args([
                    "--component",
                    component,
                    "--width",
                    &width.to_string(),
                    "--height",
                    &height.to_string(),
                ])
                .args(["--execute", "--execute-root"])
                .arg(&dist)
                .arg("--out")
                .arg(&out)
                .output()
                .expect("dui expand");
            assert!(expanded.status.success(), "{expanded:?}");
            let response: Value = serde_json::from_slice(&expanded.stdout).expect("execution");
            assert_eq!(response["execution"]["status"], "executed", "{response}");
            let model = fs::read_to_string(out).expect("expanded model");
            assert_eq!(
                expanded_text_by_id(&model, component, "result").as_deref(),
                Some("before/first/after/nested"),
                "{width}×{height} run {run}"
            );
        }
    }
}
