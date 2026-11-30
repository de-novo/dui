use std::{fs, path::Path};

fn model_bytes<T: serde::Serialize>(result: Result<T, String>) -> (serde_json::Value, String) {
    match result {
        Ok(model) => (
            serde_json::to_value(&model).expect("model value"),
            serde_json::to_string(&model).expect("model bytes"),
        ),
        Err(error) => {
            let value = serde_json::json!({ "error": error });
            (
                value.clone(),
                serde_json::to_string(&value).expect("error bytes"),
            )
        }
    }
}

fn sha256(bytes: &[u8]) -> String {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("python3")
        .arg("-c")
        .arg("import hashlib,sys; print(hashlib.sha256(sys.stdin.buffer.read()).hexdigest())")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("python3");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(bytes)
        .expect("write");
    let output = child.wait_with_output().expect("sha256");
    assert!(output.status.success());
    String::from_utf8(output.stdout)
        .expect("hex")
        .trim()
        .to_owned()
}

fn main() {
    cascade_media_scratch::decision_map::init_from_env();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let spec: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("cases.json")).expect("cases"))
            .expect("cases json");
    let cases = spec["cases"].as_array().expect("cases");
    let mut projects = serde_json::Map::new();
    for case in cases {
        let id = case["id"].as_str().expect("id");
        let dir = root.join("fixtures").join(id);
        let css = fs::read(dir.join("built.css")).expect("built.css");
        let tsx = fs::read(dir.join("App.tsx")).expect("App.tsx");
        let mut widths = serde_json::Map::new();
        for width in [390u32, 1440] {
            let stock = model_bytes(dui_lang_typescript::extract_at_width(
                &dir,
                Path::new("App.tsx"),
                Some(Path::new("built.css")),
                Some(width),
            ));
            cascade_media_scratch::decision_map::begin();
            let candidate = model_bytes(cascade_media_scratch::extract_at_width(
                &dir,
                Path::new("App.tsx"),
                Some(Path::new("built.css")),
                Some(width),
            ));
            let log = cascade_media_scratch::decision_map::take();
            widths.insert(
                width.to_string(),
                serde_json::json!({
                    "stockBytes": stock.1,
                    "candidateBytes": candidate.1,
                    "log": log,
                }),
            );
            let _ = stock.0;
            let _ = candidate.0;
        }
        projects.insert(
            id.to_owned(),
            serde_json::json!({
                "group": case["group"],
                "query": case["query"],
                "cssSha256": sha256(&css),
                "tsxSha256": sha256(&tsx),
                "css": String::from_utf8(css).expect("css"),
                "widths": widths,
            }),
        );
    }
    let mode = std::env::var("CASCADE_MEDIA_MODE").unwrap_or_else(|_| "map".into());
    let report = serde_json::json!({
        "mode": mode,
        "schema": 1,
        "extractorCall": "extract_at_width",
        "widths": [390, 1440],
        "projects": projects,
    });
    println!("{}", serde_json::to_string_pretty(&report).expect("report"));
}
