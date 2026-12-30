//! The boxes of a scrolled page against those the web renderer measured in Chrome 159.
//! `fixtures/scrolled-page/README.md` says how the saved files were made.
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::PathBuf, process::Command};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/scrolled-page")
        .join(name)
}

/// The place and size of every box by its id.
fn rects(bytes: &[u8]) -> BTreeMap<String, [Option<f64>; 4]> {
    let boxes: Vec<Value> = serde_json::from_slice(bytes).expect("boxes");
    boxes
        .iter()
        .map(|item| {
            let rect = ["x", "y", "width", "height"].map(|key| item[key].as_f64());
            (item["id"].as_str().expect("id").to_owned(), rect)
        })
        .collect()
}

fn layout_boxes(scroll: &[&str]) -> Vec<u8> {
    let dir = tempfile::tempdir().expect("folder");
    let out = dir.path().join("boxes.json");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .arg("layout-boxes")
        .arg(fixture("model.json"))
        .args(["--component", "page", "--width", "400", "--height", "600"])
        .args(scroll)
        .arg("--tree-out")
        .arg(dir.path().join("tree.json"))
        .arg("--out")
        .arg(&out)
        .env("HOME", dir.path())
        .output()
        .expect("run dui");
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read(out).expect("boxes")
}

fn assert_same(actual: &BTreeMap<String, [Option<f64>; 4]>, expected: &[u8], file: &str) {
    let expected = rects(expected);
    assert_eq!(
        actual.keys().collect::<Vec<_>>(),
        expected.keys().collect::<Vec<_>>()
    );
    for (id, rect) in &expected {
        let close = rect
            .iter()
            .zip(&actual[id])
            .all(|pair| matches!(pair, (Some(a), Some(b)) if (a - b).abs() < 0.02));
        assert!(close, "{id}: {:?}, {file} has {rect:?}", actual[id]);
    }
}

#[test]
fn a_scrolled_page_shows_its_boxes_where_the_browser_does() {
    let written = layout_boxes(&["--scroll-y", "300"]);
    // Shown when the test fails: what `layout-boxes.json` has to hold.
    println!("{}", String::from_utf8_lossy(&written));
    let boxes = rects(&written);
    for name in ["web-boxes.json", "layout-boxes.json"] {
        assert_same(&boxes, &fs::read(fixture(name)).expect("saved"), name);
    }
    // Without a position the boxes stay in layout coordinates, before any transform.
    let unscrolled = rects(&layout_boxes(&[]));
    assert_eq!(
        unscrolled["turned"],
        [Some(0.0), Some(560.0), Some(200.0), Some(100.0)]
    );
}
