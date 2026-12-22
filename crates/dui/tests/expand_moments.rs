//! `dui expand --at-time MS,MS,…`: one model for each moment, from one expansion.

use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

const PAGE: &str = r#"<!doctype html><html><head><title>t</title><style>
@keyframes grow { from { background-size: 20px 20px } to { background-size: 100% 60px } }
div { width: 160px; height: 80px; background: linear-gradient(red, blue) no-repeat;
  animation: grow 1s linear both }
</style></head><body><div></div></body></html>"#;

fn dui(home: &Path, args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .current_dir(home)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("DUI_OFFLINE", "1")
        .args(args)
        .output()
        .expect("dui runs");
    let report = serde_json::from_slice(&output.stdout).expect("a report");
    assert_eq!(output.status.code(), Some(0), "{report}");
    report
}

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("written")).expect("json")
}

/// The width of the background tile of the page's box.
fn tile_width(node: &Value) -> Option<&Value> {
    let own = node["style"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|declaration| declaration.pointer("/value/layers/0/size/width"))
        .next_back();
    own.or_else(|| {
        let children = node["children"].as_array()?;
        children.iter().find_map(tile_width)
    })
}

#[test]
fn every_moment_gets_its_model_and_adds_the_units_of_both_ends() {
    let dir = tempfile::tempdir().expect("folder");
    let home = dir.path();
    fs::create_dir(home.join("page")).expect("page folder");
    fs::write(home.join("page/index.html"), PAGE).expect("page");
    let map = dui(home, &["map", "--html-dir", "page"]);
    let source = Path::new(map["output"].as_str().expect("run")).join("source-model.json");
    let source = source.to_str().expect("path");
    let component = read(Path::new(source))["components"][0]["id"].clone();
    let component = component.as_str().expect("component");
    let expand = |out: &str, times: &str| {
        let model = ["expand", source, "--component", component];
        let size = ["--width", "390", "--height", "844"];
        dui(
            home,
            &[&model[..], &size, &["--out", out, "--at-time", times]].concat(),
        )
    };
    let answer = expand("moments", "0,250,1000");
    assert_eq!(answer["frames"].as_array().map(Vec::len), Some(3));
    let width = |file: &str| {
        let model = read(&home.join(file));
        tile_width(&model["components"][0]["root"]).cloned()
    };
    assert_eq!(
        width("moments/0.json"),
        Some(json!({"value": 20, "unit": "px"}))
    );
    assert_eq!(
        width("moments/250.json"),
        Some(json!({"sum": [
            {"value": 15, "unit": "px"},
            {"value": 25, "unit": "percent"}
        ]}))
    );
    assert_eq!(
        width("moments/1000.json"),
        Some(json!({"value": 100, "unit": "percent"}))
    );
    expand("one.json", "250");
    assert_eq!(
        read(&home.join("one.json")),
        read(&home.join("moments/250.json"))
    );
}
