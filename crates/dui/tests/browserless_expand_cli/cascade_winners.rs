//! Winning declarations of executed elements.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::report_json;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[test]
fn browserless_expand_cli_models_visibility_and_records_unmodeled_winners() {
    let temp = tempfile::tempdir().expect("tempdir");
    let dir = temp.path();
    fs::write(
        dir.join("styles.css"),
        r#"
.hidden-box { visibility: hidden; }
.hidden-box .shown-child { visibility: visible; }
.interactive-btn { cursor: pointer; user-select: none; }
.filtered-card { filter: blur(2px); }
"#,
    )
    .expect("write css");
    fs::write(
        dir.join("index.html"),
        r#"<!doctype html>
<html>
  <head><link rel="stylesheet" href="styles.css"></head>
  <body>
    <div id="hidden-box" class="hidden-box">
      <span id="inherited-hidden">Hidden text</span>
      <span id="shown-child" class="shown-child">Shown text</span>
    </div>
    <button id="interactive-btn" class="interactive-btn">Press</button>
    <div id="filtered-card" class="filtered-card">Blurred</div>
  </body>
</html>
"#,
    )
    .expect("write html");

    let fake_home = dir.join("home");
    fs::create_dir_all(&fake_home).expect("fake home");
    let map_out = Command::new(env!("CARGO_BIN_EXE_dui"))
        .env("HOME", &fake_home)
        .arg("map")
        .arg(dir)
        .output()
        .expect("dui map runs");
    assert!(
        map_out.status.success(),
        "dui map failed: stdout={} stderr={}",
        String::from_utf8_lossy(&map_out.stdout),
        String::from_utf8_lossy(&map_out.stderr)
    );
    let map_report: Value = serde_json::from_slice(&map_out.stdout).expect("map json");
    let run_dir = Path::new(map_report["output"].as_str().expect("map output dir"));

    let out = dir.join("expanded.json");
    let expand_out = Command::new(env!("CARGO_BIN_EXE_dui"))
        .arg("expand")
        .arg(run_dir.join("source-model.json"))
        .arg("--component")
        .arg("index.html#document")
        .arg("--width")
        .arg("1280")
        .arg("--height")
        .arg("800")
        .arg("--out")
        .arg(&out)
        .output()
        .expect("dui expand runs");
    assert!(
        expand_out.status.success(),
        "dui expand failed: {}",
        String::from_utf8_lossy(&expand_out.stderr)
    );
    let expanded: Value =
        serde_json::from_str(&fs::read_to_string(&out).expect("read expanded")).expect("json");

    fn find_by_html_id<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
        if node.get("kind").and_then(Value::as_str) == Some("element")
            && node
                .get("props")
                .and_then(|p| p.get("id"))
                .and_then(|v| v.get("value"))
                .and_then(Value::as_str)
                == Some(id)
        {
            return Some(node);
        }
        for child in node
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(found) = find_by_html_id(child, id) {
                return Some(found);
            }
        }
        None
    }

    let root = &expanded["components"][0]["root"];
    let hidden_box = find_by_html_id(root, "hidden-box").expect("hidden-box");
    let inherited_hidden = find_by_html_id(root, "inherited-hidden").expect("inherited-hidden");
    let shown_child = find_by_html_id(root, "shown-child").expect("shown-child");
    let interactive_btn = find_by_html_id(root, "interactive-btn").expect("interactive-btn");
    let filtered_card = find_by_html_id(root, "filtered-card").expect("filtered-card");

    fn vis(el: &Value) -> Option<&str> {
        el["style"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|d| d["property"] == "visibility")
            .and_then(|d| d["value"]["value"].as_str())
    }
    assert_eq!(vis(hidden_box), Some("hidden"));
    assert_eq!(vis(inherited_hidden), Some("hidden"));
    assert_eq!(vis(shown_child), Some("visible"));

    let btn_unmodeled = interactive_btn["unmodeledStyle"]
        .as_array()
        .expect("interactive-btn unmodeledStyle");
    assert!(
        btn_unmodeled
            .iter()
            .any(|u| u["cssProperty"] == "cursor" && u["affectsPaint"] == false)
    );
    assert!(
        interactive_btn
            .get("unresolvedStyle")
            .and_then(Value::as_array)
            .is_none_or(|a| a.is_empty()),
        "interaction-only properties must not degrade: {interactive_btn}"
    );

    // `filter` is a typed filter list, not an unmodeled winner.
    assert!(
        filtered_card["style"]
            .as_array()
            .is_some_and(|style| style.iter().any(|d| {
                d["property"] == "filter"
                    && d["value"]["kind"] == "filters"
                    && d["value"]["operations"][0]["kind"] == "blur"
            })),
        "{filtered_card}"
    );
    assert!(
        filtered_card["unmodeledStyle"]
            .as_array()
            .is_none_or(|items| items.iter().all(|u| u["cssProperty"] != "filter")),
        "{filtered_card}"
    );
}

#[test]
fn display_and_zoom_inherit_and_var_resolve_when_valid_and_stay_unknown_when_unsupported() {
    let positive_html = r#"<!doctype html><html><head><style>
body{margin:0}
.host{display:flex;zoom:2;--d:inline flex;--z:CALC(1 + 0.5)}
.inherit-both{display:inherit;zoom:inherit;width:25px;height:10px}
.var-both{display:VAR(--d);zoom:var(--z);width:40px;height:20px}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let positive_script = r#"
const main = document.querySelector('main');
const host = main.appendChild(document.createElement('section'));
host.className = 'host';
const iEl = host.appendChild(document.createElement('div'));
iEl.className = 'inherit-both';
const vEl = host.appendChild(document.createElement('div'));
vEl.className = 'var-both';
const i = iEl.getBoundingClientRect();
const v = vEl.getBoundingClientRect();
main.dataset.rects = [i.width, v.width].join('/');
"#;
    let dir = tempfile::tempdir().expect("positive display/zoom fixture");
    let root = dir.path();
    write_document_app_fixture(root, positive_html, positive_html, positive_script, &[]);
    let report_path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", report_path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let report = report_json(&report_path);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{report}"
    );
    // `.inherit-both`: parent zoom 2 * inherited zoom 2 = 4 -> 25 * 4 = 100px
    // `.var-both`: parent zoom 2 * var zoom 1.5 = 3 -> 40 * 3 = 120px
    assert!(
        report["html"]
            .as_str()
            .is_some_and(|doc| doc.contains(r#"data-rects="100/120""#)),
        "{}",
        report["html"]
    );

    // Negative: `display: var(--bad)` with `--bad: ruby` and `zoom: var(--badz)` with `--badz: reset` stay unknown.
    let negative_html = r#"<!doctype html><html><head><style>
body{margin:0}
.bad-d{--d:ruby;display:var(--d);width:40px;height:20px}
.bad-z{--z:reset;zoom:var(--z);width:40px;height:20px}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let negative_script = r#"
const main = document.querySelector('main');
const dEl = main.appendChild(document.createElement('div'));
dEl.className = 'bad-d';
const zEl = main.appendChild(document.createElement('div'));
zEl.className = 'bad-z';
const d = dEl.getBoundingClientRect();
const z = zEl.getBoundingClientRect();
main.dataset.rects = [d.width, z.width].join('/');
"#;
    let neg_dir = tempfile::tempdir().expect("negative display/zoom fixture");
    let neg_root = neg_dir.path();
    write_document_app_fixture(neg_root, negative_html, negative_html, negative_script, &[]);
    let neg_report_path = neg_root.join("report.json");
    let (neg_response, neg_stderr) = run_document_app_expand(
        neg_root,
        "index.html#document",
        &neg_root.join("expanded.json"),
        &[
            "--execution-report",
            neg_report_path.to_str().expect("report"),
        ],
    );
    assert_eq!(
        neg_response["execution"]["status"], "executed",
        "{neg_stderr} {neg_response}"
    );
    assert_eq!(
        neg_response["execution"]["verification"]["status"], "unverified",
        "{neg_response}"
    );
    assert_eq!(
        neg_response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{neg_response}"
    );
    let neg_report = report_json(&neg_report_path);
    assert_eq!(
        neg_report["measurementReads"]["nonFiniteAnswers"]["count"], 2,
        "{neg_report}"
    );
}
