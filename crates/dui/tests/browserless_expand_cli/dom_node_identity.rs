//! The application's view of a node can differ from its identity in the mounted document.

use crate::expanded::{expanded_root, expanded_text, find_element_by_tag, report_json};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

const DOCUMENT: &str = "index.html#document";

fn run(command: &mut Command) -> Value {
    let output = command.output().expect("dui runs");
    assert!(output.status.success(), "{command:?} {output:?}");
    serde_json::from_slice(&output.stdout).expect("CLI summary")
}

/// Build and map the actual site once, then present the same bytes at both viewport sizes.
fn mounted_page(body: &str, script: &str, check: impl Fn(&Value, &Value, &Value)) {
    let dir = tempfile::tempdir().expect("site");
    let root = dir.path();
    let dist = root.join("dist");
    let home = root.join("home");
    fs::create_dir(&dist).expect("output directory");
    fs::create_dir(&home).expect("isolated home");
    fs::write(
        dist.join("index.html"),
        format!(r#"<!doctype html><html><head><title>Receipt</title></head><body><main>{body}</main><script src="./app.js"></script></body></html>"#),
    )
    .expect("page");
    fs::write(root.join("main.js"), script).expect("app entry");
    let build = Command::new(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../node_modules/esbuild/bin/esbuild"),
    )
    .current_dir(root)
    .args(["main.js", "--bundle", "--outfile=dist/app.js"])
    .output()
    .expect("build app");
    assert!(build.status.success(), "{build:?}");

    let cli = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
        command.env("HOME", &home);
        command
    };
    let mapped = run(cli().arg("map").arg(&dist));
    let model =
        Path::new(mapped["output"].as_str().expect("map archive")).join("source-model.json");
    for (width, height) in [(390, 844), (1440, 920)] {
        let out = root.join(format!("expanded-{width}.json"));
        let report = root.join(format!("report-{width}.json"));
        let result = run(cli()
            .arg("expand")
            .arg(&model)
            .args(["--component", DOCUMENT, "--width"])
            .arg(width.to_string())
            .arg("--height")
            .arg(height.to_string())
            .args(["--execute", "--execute-root"])
            .arg(&dist)
            .args(["--execute-site-prefix", "/site/", "--execution-report"])
            .arg(&report)
            .arg("--out")
            .arg(&out));
        assert!(
            report.is_file(),
            "missing execution report for {width}×{height}: {}",
            result["execution"]
        );
        let details = report_json(&report);
        assert_eq!(details["input"]["width"], width, "{result}");
        assert_eq!(details["input"]["height"], height);
        assert_eq!(details["routing"]["documentBinding"]["matched"], true);
        check(
            &result["execution"],
            &details,
            &expanded_root(&out, DOCUMENT),
        );
    }
}

const PANEL: &str = r#"<x-panel>Receipt</x-panel><output></output>"#;

#[test]
fn a_custom_getter_cannot_disguise_a_visibility_change_or_erase_a_shipped_element() {
    for hidden in [true, false] {
        let script = format!(
            r#"
const intrinsic = Object.getOwnPropertyDescriptor(Node.prototype, "nodeType").get;
customElements.define("x-panel", class extends HTMLElement {{
  get nodeType() {{ return "panel"; }}
  connectedCallback() {{
    this.hidden = {hidden};
    document.querySelector("output").append(
      [this.nodeType, intrinsic.call(this), this.hidden, innerWidth, innerHeight].join("|"));
  }}
}});
"#
        );
        mounted_page(PANEL, &script, |execution, report, root| {
            let observed = format!(
                "panel|1|{hidden}|{}|{}",
                report["input"]["width"], report["input"]["height"]
            );
            let html = report["html"].as_str().expect("live HTML");
            assert!(
                html.contains(&format!("<output>{observed}</output>")),
                "{html}"
            );
            assert_eq!(html.contains(r#"<x-panel hidden="">"#), hidden);
            assert_eq!(report["errors"], json!([]));
            assert_eq!(
                report["routing"]["documentBinding"]["retainedBody"],
                !hidden
            );
            let raw = find_element_by_tag(&report["tree"], "x-panel").expect("serialized panel");
            assert_eq!(raw["xpath"], "/html[1]/body[1]/main[1]/x-panel[1]");
            assert_eq!(raw["shippedXpath"], raw["xpath"]);
            assert_eq!(raw["attributes"].get("hidden").is_some(), hidden);
            assert_eq!(raw["children"][0]["value"], "Receipt");

            let panel = find_element_by_tag(root, "x-panel").expect("model panel");
            assert_eq!(expanded_text(panel), "Receipt");
            let output = find_element_by_tag(root, "output").expect("model output");
            if hidden {
                assert_eq!(execution["status"], "execution-failed");
                assert_eq!(execution["fallback"], "static-labelled");
                assert!(
                    execution["reason"]
                        .as_str()
                        .is_some_and(|why| why
                            .starts_with("execution-proof-missing: mounted static document")),
                    "{execution}"
                );
                assert_eq!(expanded_text(output), "");
            } else {
                assert_eq!(execution["status"], "executed", "{execution}");
                assert_eq!(expanded_text(output), observed);
                assert_eq!(
                    panel["props"]["data-dui-execution-xpath"]["value"],
                    raw["xpath"]
                );
            }
        });
    }
}

#[test]
fn a_throwing_getter_is_only_observed_when_the_page_reads_it() {
    mounted_page(
        PANEL,
        r#"
customElements.define("x-panel", class extends HTMLElement {
  get nodeType() { throw new Error("page getter"); }
  connectedCallback() {
    try { void this.nodeType; }
    catch (error) { document.querySelector("output").append(error.message); }
  }
});
"#,
        |execution, report, root| {
            assert_eq!(execution["status"], "executed", "{execution}");
            assert_eq!(report["errors"], json!([]));
            assert_eq!(report["routing"]["documentBinding"]["retainedBody"], true);
            assert_eq!(
                expanded_text(find_element_by_tag(root, "x-panel").expect("panel")),
                "Receipt"
            );
            assert_eq!(
                expanded_text(find_element_by_tag(root, "output").expect("app output")),
                "page getter"
            );
        },
    );
    mounted_page(
        PANEL,
        r#"
customElements.define("x-panel", class extends HTMLElement {
  get nodeType() { throw new Error("uncaught page getter"); }
  connectedCallback() { void this.nodeType; }
});
"#,
        |execution, report, _| {
            assert_eq!(execution["status"], "execution-failed");
            assert_eq!(execution["fallback"], "static-labelled");
            assert!(
                execution["reason"]
                    .as_str()
                    .is_some_and(|why| why.contains("uncaught page getter")),
                "{execution}"
            );
            assert!(
                report["errors"]
                    .to_string()
                    .contains("uncaught page getter")
            );
        },
    );
}

#[test]
fn named_controls_svg_and_adopted_frame_nodes_keep_their_identity() {
    mounted_page(
        r#"<form><input name="nodeType" value="paid"><input name="hidden" value="today"></form>
<svg><text>Stamp</text><!--not text--></svg><iframe></iframe><output></output>"#,
        r#"
const form = document.forms[0];
const svg = document.querySelector("svg");
const frame = document.querySelector("iframe").contentWindow;
const stamp = frame.document.createElement("strong");
stamp.append("Issued");
Object.defineProperty(svg, "nodeType", { value: 3 });
Object.defineProperty(svg.firstChild.firstChild, "nodeType", { value: 8 });
Object.defineProperty(svg.lastChild, "nodeType", { value: 3 });
let reads = 0;
Object.defineProperty(stamp, "nodeType", { get() { ++reads; return "frame"; } });
document.addEventListener("DOMContentLoaded", () => document.querySelector("main").append(stamp));
const intrinsic = Object.getOwnPropertyDescriptor(frame.Node.prototype, "nodeType").get;
window.addEventListener("load", () => document.querySelector("output").append([
  form.elements.namedItem("nodeType").value, form.elements.namedItem("hidden").value,
  intrinsic.call(form), intrinsic.call(svg), svg.nodeType, stamp.nodeType, reads,
  stamp.ownerDocument === document, stamp instanceof frame.HTMLElement
].join("|")));
"#,
        |execution, report, root| {
            assert_eq!(execution["status"], "executed", "{execution}");
            assert_eq!(report["routing"]["documentBinding"]["retainedBody"], true);
            assert_eq!(report["errors"], json!([]));
            assert_eq!(report["documentScripts"]["addedElementCount"], 1);
            assert_eq!(report["mount"]["addedBodyElementCount"], 1);
            let frame_node = find_element_by_tag(&report["tree"], "strong").expect("adopted node");
            assert_eq!(frame_node["xpath"], "/html[1]/body[1]/main[1]/strong[1]");
            assert_eq!(
                report["mount"]["addedElements"][0]["xpath"],
                frame_node["xpath"]
            );
            let form = find_element_by_tag(root, "form").expect("form");
            assert_eq!(
                find_element_by_tag(form, "input").expect("input")["props"]["name"]["value"],
                "nodeType"
            );
            for (tag, text) in [
                ("svg", "Stamp"),
                ("strong", "Issued"),
                ("output", "paid|today|1|1|3|frame|1|true|true"),
            ] {
                assert_eq!(
                    expanded_text(find_element_by_tag(root, tag).expect(tag)),
                    text
                );
            }
        },
    );
}
