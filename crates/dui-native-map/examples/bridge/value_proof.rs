//! Check generated SDK inputs through the built Wasm module, without drawing.
use serde_json::{Value, json};
use std::{path::Path, process::Command};

fn documented(doc: &str) -> Vec<(String, String)> {
    let mut gaps = Vec::new();
    for row in doc.lines() {
        let Some(row) = row.strip_prefix("| ") else {
            continue;
        };
        let mut cells = row.split(" | ");
        let (Some(names), Some(side @ ("dui" | "host")), Some(count), Some(description)) =
            (cells.next(), cells.next(), cells.next(), cells.next())
        else {
            continue;
        };
        let numbers: Vec<_> = count.split(" to ").collect();
        if numbers.len() > 2
            || numbers.iter().any(|n| n.parse::<usize>().is_err())
            || description.is_empty()
        {
            continue;
        }
        for name in names.split(", ") {
            let key = name
                .strip_prefix('`')
                .and_then(|s| s.strip_suffix('`'))
                .expect("backticked case");
            gaps.push((key.to_owned(), side.to_owned()))
        }
    }
    gaps.sort();
    gaps
}
type Rows = Vec<(String, Value)>;
#[test]
fn recorded_sizes_order_and_known_differences() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new("node")
        .arg("scripts/platforms/value-cases/proof.mts")
        .current_dir(&root)
        .output()
        .expect("Node SDK input host");
    assert!(
        output.status.success(),
        "build native-map first: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut gaps = Vec::new();
    let mut hosts = Vec::new();
    for line in output
        .stdout
        .split(|&b| b == b'\n')
        .filter(|line| !line.is_empty())
    {
        let (host, generated, saved): (String, Rows, Rows) =
            serde_json::from_slice(line).expect("ordered SDK inputs");
        assert_eq!(generated.len(), saved.len(), "{host}");
        for ((name, input), (key, record)) in generated.iter().zip(saved) {
            assert_eq!(name, &key, "{host}");
            for field in ["size", "gap"] {
                assert_eq!(input.get(field), record.get(field), "{host}/{name}/{field}")
            }
            if let Some(gap) = input.get("gap") {
                gaps.push((
                    name.clone(),
                    gap["of"].as_str().expect("gap source").to_owned(),
                ))
            }
            if name == "control-slider-ticks" {
                let facts = &input["root"]["children"][0]["facts"];
                assert_eq!(facts[0][1]["numberOfTicks"], json!({"value":5}));
                assert_eq!(facts[1][0], "UIKit.UIView.frame");
            }
        }
        hosts.push(host)
    }
    assert_eq!(hosts, ["uikit", "appkit", "iphone"]);
    gaps.sort();
    let inventory =
        std::fs::read_to_string(root.join("docs/en/platform-inventory.md")).expect("inventory");
    assert_eq!(gaps, documented(&inventory));
}
