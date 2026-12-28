//! A constructed file has no directory, even when its name contains a slash.
use crate::expanded::expanded_text_by_id;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[test]
fn upload_summary_distinguishes_empty_relative_paths_from_missing_values() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let dist = root.join("dist");
    fs::create_dir(&dist).expect("build directory");
    fs::create_dir(root.join("home")).expect("isolated home");
    fs::write(
        dist.join("index.html"),
        r#"<!doctype html><main><p id="upload">Preparing upload</p></main>
<script src="./upload.js"></script>"#,
    )
    .expect("built document");
    fs::write(
        dist.join("upload.js"),
        r#"
const file = new File(["abc"], "folder/item.txt", {lastModified: 42});
const copy = structuredClone(file);
const form = new FormData();
form.append("upload", copy, "receipt.txt");
const entry = form.get("upload");
function describe(item) {
  const path = item.webkitRelativePath;
  const location = path === "" ? "empty" : path === undefined ? "missing" : JSON.stringify(path);
  return item.name + " (" + item.size + " bytes, path=" + location + ")";
}
document.getElementById("upload").textContent = [
  innerWidth + "x" + innerHeight,
  "Original " + describe(file),
  (copy === file ? "Alias " : "Copy ") + describe(copy),
  "Upload " + describe(entry)
].join(" | ");
"#,
    )
    .expect("built script");

    let run = |command: &mut Command| -> Value {
        let output = command
            .env("HOME", root.join("home"))
            .env("DUI_OFFLINE", "1")
            .output()
            .expect("run dui");
        assert!(output.status.success(), "{command:?} {output:?}");
        serde_json::from_slice(&output.stdout).expect("CLI response")
    };
    let cli = || Command::new(env!("CARGO_BIN_EXE_dui"));
    let mapped = run(cli().arg("map").arg(&dist));
    let model = Path::new(mapped["output"].as_str().expect("archive")).join("source-model.json");
    let component = "index.html#document";
    for (width, height) in [("390", "844"), ("1440", "920")] {
        let out = root.join(format!("expanded-{width}.json"));
        let result = run(cli()
            .arg("expand")
            .arg(&model)
            .args([
                "--component",
                component,
                "--width",
                width,
                "--height",
                height,
            ])
            .args(["--execute", "--execute-root"])
            .arg(&dist)
            .arg("--out")
            .arg(&out));
        assert_eq!(result["execution"]["status"], "executed", "{result}");
        let expanded = fs::read_to_string(out).expect("expanded model");
        assert_eq!(
            expanded_text_by_id(&expanded, component, "upload"),
            Some(format!(
                "{width}x{height} | Original folder/item.txt (3 bytes, path=empty) | \
                 Copy folder/item.txt (3 bytes, path=empty) | Upload receipt.txt (3 bytes, path=empty)"
            ))
        );
    }
}
