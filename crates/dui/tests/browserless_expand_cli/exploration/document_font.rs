//! The saved replay and the executed HTML must agree on the rem basis.

use super::{App, expanded_text_by_id, report_json};
use crate::expanded::{find_element_by_tag, style_entries, style_length_px};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Command};

#[test]
fn a_saved_catalog_uses_the_executed_document_font_at_both_sizes() {
    let app = App::build();
    let home = app.root.path();
    let project = home.join("dist");
    let sheet = project.join("catalog.built.css");
    let css = fs::read_to_string(&sheet).expect("compiled stylesheet");
    let changed = css.replacen("font-size: 16px;", "font-size: 19px;", 1);
    assert_ne!(css, changed);
    fs::write(
        &sheet,
        format!("{changed}\nmain {{ padding-top: 1rem; padding-left: calc(1rem + 1vw); }}"),
    )
    .expect("nondefault rem reference");
    fs::write(project.join("inputs.json"), app.inputs.to_string()).expect("states");
    fs::write(
        project.join("dui.json"),
        json!({"sourceInputs":"inputs.json"}).to_string(),
    )
    .expect("profile");
    let mapped = Command::new(env!("CARGO_BIN_EXE_dui"))
        .env("HOME", home)
        .args(["--offline", "map"])
        .arg(&project)
        .output()
        .expect("map");
    let summary: Value = serde_json::from_slice(&mapped.stdout).expect("map report");
    assert!(mapped.status.success(), "{summary}");
    let archive = PathBuf::from(summary["output"].as_str().expect("archive"));
    assert_eq!(summary["sourceInputs"], "source-inputs.json");
    fs::remove_file(project.join("dui.json")).expect("require the archived declaration");
    for (width, height, left) in [("390", "844", 22.9), ("1440", "920", 33.4)] {
        let out = home.join("expanded.json");
        let expanded = Command::new(env!("CARGO_BIN_EXE_dui"))
            .env("HOME", home)
            .args(["--offline", "expand"])
            .arg(archive.join("source-model.json"))
            .args([
                "--component",
                "index.html#document",
                "--execute",
                "--inputs",
            ])
            .arg(archive.join("source-inputs.json"))
            .args(["--width", width, "--height", height, "--out"])
            .arg(&out)
            .output()
            .expect("expand");
        let summary: Value = serde_json::from_slice(&expanded.stdout).expect("expand report");
        assert!(expanded.status.success(), "{summary}");
        assert_eq!(summary["execution"]["status"], "executed");
        let text = fs::read_to_string(&out).expect("expanded model");
        let result = expanded_text_by_id(&text, "index.html#document", "result").expect("result");
        assert_eq!(result, "Recovered");
        let document = report_json(&out);
        let basis = &document["documentStyle"]["rootFontSize"];
        assert_eq!(basis["unit"], "px");
        assert_eq!(basis["value"].as_f64(), Some(19.0));
        let root = &document["components"][0]["root"];
        assert_eq!(root["tag"], "html");
        let sizes = style_entries(root, "fontSize");
        assert_eq!(sizes.len(), 1);
        assert_eq!(sizes[0]["value"]["unit"], "px");
        assert_eq!(style_length_px(sizes[0]), Some(19.0));
        assert_eq!(
            sizes[0]["fontSizeEvidence"]["specifiedPx"].as_f64(),
            Some(19.0)
        );
        assert!(
            summary["report"]["builtCssCascade"]["rows"]
                .as_array()
                .expect("decisions")
                .iter()
                .any(|row| {
                    row["nodeId"] == root["id"]
                        && row["property"] == "fontSize"
                        && row["outcome"] == "winner"
                        && row["ruleId"].is_string()
                })
        );
        let main = find_element_by_tag(root, "main").expect("main");
        let top = style_entries(main, "paddingTop");
        assert_eq!(top.len(), 1);
        assert_eq!(
            top[0]["value"],
            json!({"kind":"length","unit":"rem","value":1})
        );
        let start = style_entries(main, "paddingStart");
        assert_eq!(start.len(), 1);
        let inset = &start[0]["value"];
        assert_eq!(inset["unit"], "px");
        assert!((inset["value"].as_f64().expect("inset") - left).abs() < 1e-6);
    }
}
