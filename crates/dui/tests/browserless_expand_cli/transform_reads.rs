//! Transforms move rectangles and leave layout sizes.

use crate::expanded::{expanded_root, find_element_by_class, find_element_by_tag};
use crate::fixture::{run_execute_with_report, write_fixture};
use serde_json::Value;
use std::fs;

#[test]
fn stylesheet_transforms_move_bounding_rects_but_not_layout() {
    // Layout boxes exclude paint transforms. A rectangle read answers with the
    // transformed box, as CSSOM View getBoundingClientRect does.
    for (transform, expected) in [
        ("translate(10px,5px)", "10,5,73"),
        ("scale(2)", "-36.5,-10,146"),
        ("rotate(90deg)", "26.5,-26.5,20"),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style = document.createElement('style');
style.textContent = '.cell{{width:73px;height:20px;transform:{transform}}}';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const cell = document.createElement('div');
cell.className = 'cell';
root.appendChild(cell);
document.body.appendChild(root);
const outer = root.getBoundingClientRect();
const inner = cell.getBoundingClientRect();
root.dataset.measured = [inner.x - outer.x, inner.y - outer.y, inner.width]
  .map((value) => Math.round(value * 1000) / 1000).join(',');
"#
            ),
        );
        let out = directory.path().join("model.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let panel = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            panel["props"]["data-measured"]["value"], expected,
            "{transform}"
        );
    }
}

#[test]
fn offset_paths_move_bounding_rects_along_the_path() {
    // CSS Motion Path 1: the anchor point (the centre) lands on the path point; the
    // path is laid in the border box of the containing block.
    for (motion, expected) in [
        (
            "offset-path:path(\"M 50 0 L 100 0\");offset-rotate:0deg",
            "40,-10,20",
        ),
        (
            "offset-path:path(\"M 50 0 L 100 0\");offset-distance:50%;offset-rotate:0deg",
            "65,-10,20",
        ),
        (
            "offset-path:path(\"M 50 0 L 50 100\");offset-distance:10px",
            "40,0,20",
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style = document.createElement('style');
style.textContent = '.cell{{width:20px;height:20px;{motion}}}';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const cell = document.createElement('div');
cell.className = 'cell';
root.appendChild(cell);
document.body.appendChild(root);
const outer = root.getBoundingClientRect();
const inner = cell.getBoundingClientRect();
root.dataset.measured = [inner.x - outer.x, inner.y - outer.y, inner.width]
  .map((value) => Math.round(value * 1000) / 1000).join(',');
"#
            ),
        );
        let out = directory.path().join("model.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let panel = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            panel["props"]["data-measured"]["value"], expected,
            "{motion}"
        );
    }
}

#[test]
fn backface_visibility_preserves_flat_rects_but_not_3d_proofs() {
    for (parent, child, proven) in [
        ("", "", true),
        ("", "backface-visibility:hidden", true),
        ("accent-color:blue", "backface-visibility:hidden", true),
        ("", "-webkit-backface-visibility:visible", true),
        (
            "",
            "backface-visibility:hidden;-webkit-backface-visibility:hidden",
            true,
        ),
        (
            "transform-style:preserve-3d",
            "backface-visibility:hidden",
            false,
        ),
        (
            "-webkit-transform-style:preserve-3d",
            "-webkit-backface-visibility:hidden",
            false,
        ),
        // A half turn puts the box back in its plane. Chrome 151 answers 73 too.
        (
            "",
            "backface-visibility:hidden;transform:rotateY(180deg)",
            true,
        ),
        (
            "",
            "backface-visibility:hidden;transform:rotateY(60deg)",
            false,
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style = document.createElement('style');
style.textContent = 'main{{{parent}}}.cell{{width:73px;height:20px;{child}}}';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const cell = document.createElement('div');
cell.className = 'cell';
root.appendChild(cell);
document.body.appendChild(root);
root.dataset.measured = String(cell.getBoundingClientRect().width);
"#
            ),
        );
        let out = directory.path().join("model.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let panel = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            panel["props"]["data-measured"]["value"],
            if proven { "73" } else { "NaN" },
            "{parent} {child}"
        );
        assert_eq!(
            response["execution"]["verification"].is_null(),
            proven,
            "{parent} {child}"
        );
        if !child.is_empty() {
            let cell = find_element_by_class(&root, "cell").expect("cell");
            assert!(
                cell["style"]
                    .as_array()
                    .expect("style evidence")
                    .iter()
                    .any(|entry| entry["property"] == "backFaceVisibility"),
                "{cell}"
            );
        }
    }
}

#[test]
fn layout_bridge_scales_bounding_rects_but_not_resize_observer_content_boxes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const box = document.createElement('div');
box.style.width = '100px';
box.style.height = '40px';
box.style.transform = 'scale(0.5)';
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.appendChild(box);
document.body.appendChild(root);
box.setAttribute('data-rect', String(box.getBoundingClientRect().width));
const observer = new ResizeObserver((entries) => {
  box.setAttribute('data-content', String(entries[0].contentRect.width));
});
observer.observe(box);
"#,
    );
    let out = directory.path().join("transformed-measurement.json");
    let report = directory.path().join("transformed-measurement-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let expanded: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let text = expanded.to_string();
    assert!(text.contains("data-rect"), "{text}");
    assert!(
        text.contains("\"value\":\"50\"") || text.contains("\"value\": \"50\""),
        "{text}"
    );
    assert!(text.contains("data-content"), "{text}");
    assert!(
        text.contains("\"value\":\"100\"") || text.contains("\"value\": \"100\""),
        "{text}"
    );
}
