use std::{fs, path::Path};

fn project(dir: &Path, width: u32) -> serde_json::Value {
    match dui_lang_typescript::extract_at_width(
        dir,
        Path::new("App.tsx"),
        Some(Path::new("built.css")),
        Some(width),
    ) {
        Ok(model) => serde_json::to_value(model).expect("model json"),
        Err(error) => serde_json::json!({ "error": error }),
    }
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut projects = serde_json::Map::new();
    for name in ["fixture", "fixture-range", "fixture-comma"] {
        let dir = root.join(name);
        let css = fs::read(dir.join("built.css")).expect("built.css");
        let tsx = fs::read(dir.join("App.tsx")).expect("App.tsx");
        let mut widths = serde_json::Map::new();
        for width in [390u32, 1440] {
            widths.insert(width.to_string(), project(&dir, width));
        }
        projects.insert(
            name.to_owned(),
            serde_json::json!({
                "cssSha256": sha256(&css),
                "tsxSha256": sha256(&tsx),
                "css": String::from_utf8(css).expect("css utf-8"),
                "widths": widths,
            }),
        );
    }
    println!(
        "{}",
        serde_json::Value::Object(projects)
    );
}

fn sha256(bytes: &[u8]) -> String {
    use std::process::{Command, Stdio};
    use std::io::Write;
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
    String::from_utf8(output.stdout).expect("hex").trim().to_owned()
}
