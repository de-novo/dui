use std::{fs, path::Path};

fn error_bytes(error: String) -> String {
    serde_json::to_string(&serde_json::json!({ "error": error })).expect("error bytes")
}

fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn main() {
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
            let stock = match dui_lang_typescript::extract_at_width(
                &dir,
                Path::new("App.tsx"),
                Some(Path::new("built.css")),
                Some(width),
            ) {
                Ok(model) => serde_json::to_string(&model).expect("model bytes"),
                Err(error) => error_bytes(error),
            };
            cascade_padding_scratch::padding_expand::begin();
            let candidate = match cascade_padding_scratch::extract_at_width(
                &dir,
                Path::new("App.tsx"),
                Some(Path::new("built.css")),
                Some(width),
            ) {
                Ok(model) => serde_json::to_string(&model).expect("model bytes"),
                Err(error) => error_bytes(error),
            };
            let log = cascade_padding_scratch::padding_expand::take();
            widths.insert(
                width.to_string(),
                serde_json::json!({
                    "stockBytes": stock,
                    "candidateBytes": candidate,
                    "log": log,
                }),
            );
        }
        projects.insert(
            id.to_owned(),
            serde_json::json!({
                "group": case["group"],
                "cssSha256": sha256(&css),
                "tsxSha256": sha256(&tsx),
                "css": String::from_utf8(css).expect("css"),
                "widths": widths,
            }),
        );
    }
    let report = serde_json::json!({
        "mode": "linked-execution",
        "lookupFile": null,
        "schema": 1,
        "extractorCall": "extract_at_width",
        "widths": [390, 1440],
        "projects": projects,
    });
    println!("{}", serde_json::to_string_pretty(&report).expect("report"));
}
