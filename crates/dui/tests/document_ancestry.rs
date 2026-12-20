use dui_core::source_model as sm;
use serde_json::{Value, json};
use sha2::Digest;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", sha2::Sha256::digest(bytes))
}

fn run(command: &str, args: &[String], home: &Path) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .arg(command)
        .args(args)
        .env("HOME", home)
        .env("DUI_CHROMIUM", home.join("no-browser"))
        .output()
        .expect("run dui");
    assert!(
        output.status.success(),
        "dui {command} failed: status={:?}\nstderr={}\nstdout={}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout),
    );
    output
}

fn map_project(project: &Path, home: &Path) -> PathBuf {
    let output = run("map", &[project.to_string_lossy().into_owned()], home);
    let report: Value = serde_json::from_slice(&output.stdout).expect("map report");
    PathBuf::from(report["output"].as_str().expect("archive output"))
}

fn write_project(project: &Path, external_boundaries: bool, real_wrapper: bool) {
    fs::create_dir_all(project.join("app/other")).expect("app directory");
    fs::create_dir_all(project.join(".next/server/app")).expect("server output directory");
    fs::create_dir_all(project.join(".next/static/chunks")).expect("static output directory");
    fs::write(
        project.join("package.json"),
        r#"{"name":"ancestry-fixture","dependencies":{"next":"16.0.0","react":"19.0.0"}}"#,
    )
    .expect("package manifest");
    let layout = if external_boundaries {
        r#"import { Alpha, Beta, Gamma } from "boundary-package";
export default function Layout({children}) {
  return <html><body><Alpha><Beta><Gamma><div id="frame">{children}</div></Gamma></Beta></Alpha></body></html>
}
"#
    } else {
        r#"export default function Layout({children}) {
  return <html><body><div id="frame">{children}</div></body></html>
}
"#
    };
    fs::write(project.join("app/layout.tsx"), layout).expect("layout");
    fs::write(
        project.join("app/page.tsx"),
        r#"export default function Page(){return <main id="content"><a href="/other">Details</a></main>}"#,
    )
    .expect("page");
    fs::write(
        project.join("app/other/page.tsx"),
        r#"export default function Other(){return <main id="other">Other</main>}"#,
    )
    .expect("other page");
    fs::write(
        project.join(".next/static/chunks/styles.css"),
        "aside{position:fixed}body>div>#content{width:120px}",
    )
    .expect("built stylesheet");
    fs::write(project.join(".next/BUILD_ID"), "synthetic-build").expect("build id");
    let frame = r#"<div id="frame"><main id="content"><a href="/other">Details</a></main></div>"#;
    let body = if real_wrapper {
        format!("<aside>{frame}</aside>")
    } else {
        frame.to_owned()
    };
    fs::write(
        project.join(".next/server/app/index.html"),
        format!(
            "<!doctype html><html><head><link rel=\"stylesheet\" href=\"/_next/static/chunks/styles.css\"></head><body>{body}</body></html>\n"
        ),
    )
    .expect("emitted document");
}

fn find_tag<'a>(node: &'a Value, tag: &str) -> Option<&'a Value> {
    if node.get("tag").and_then(Value::as_str) == Some(tag) {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| find_tag(child, tag))
}

fn write_artifact(project: &Path, initial_archive: &Path, route: &str, child_document: &str) {
    let model: Value = serde_json::from_slice(
        &fs::read(initial_archive.join("source-model.json")).expect("initial source model"),
    )
    .expect("initial source model json");
    let layout = model["components"]
        .as_array()
        .expect("components")
        .iter()
        .find(|component| component["id"] == "app/layout.tsx#Layout")
        .expect("layout component");
    let body = find_tag(&layout["root"], "body").expect("body source element");
    let div = find_tag(&layout["root"], "div").expect("div source element");
    let source = |element: &Value| {
        json!({
            "file": element["location"]["file"],
            "start": element["location"]["start"],
            "end": element["location"]["end"],
            "line": element["location"]["line"],
            "column": element["location"]["column"],
        })
    };
    let inputs: Vec<Value> = model["files"]
        .as_array()
        .expect("model files")
        .iter()
        .map(|file| json!({"path":file["path"],"sha256":file["sha256"]}))
        .collect();
    let html = fs::read(project.join(".next/server/app/index.html")).expect("emitted document");
    let build_id = fs::read(project.join(".next/BUILD_ID")).expect("build id");
    let artifact = json!({
        "version":1,
        "kind":"document-ancestry-proof",
        "identity":"build-element-mapping",
        "app":".",
        "build":{
            "idSha256":sha256(&build_id),
            "output":{
                "path":".next/server/app/index.html",
                "sha256":sha256(&html),
            },
            "inputs":inputs,
        },
        "proofs":[{
            "route":route,
            "initialState":"default",
            "parent":{
                "source":source(body),
                "document":"/html[1]/body[1]",
            },
            "child":{
                "source":source(div),
                "document":child_document,
            },
            "documentPath":["/html[1]/body[1]",child_document],
        }],
    });
    fs::write(
        project.join(".next/server/app/index.html.ancestry.json"),
        serde_json::to_vec(&artifact).expect("artifact json"),
    )
    .expect("write artifact");
}

fn expand(archive: &Path, width: u32, height: u32, target: &Path, home: &Path) -> (Value, Value) {
    let args = vec![
        archive
            .join("source-model.json")
            .to_string_lossy()
            .into_owned(),
        "--inputs".into(),
        archive
            .join("source-inputs.json")
            .to_string_lossy()
            .into_owned(),
        "--component".into(),
        "next-app-router:/#route".into(),
        "--width".into(),
        width.to_string(),
        "--height".into(),
        height.to_string(),
        "--out".into(),
        target.to_string_lossy().into_owned(),
    ];
    let output = run("expand", &args, home);
    let stdout: Value = serde_json::from_slice(&output.stdout).expect("expand report");
    let expanded: Value =
        serde_json::from_slice(&fs::read(target).expect("expanded model")).expect("expanded json");
    (stdout, expanded)
}

fn layout_boxes(
    expanded: &Path,
    width: u32,
    height: u32,
    target: &Path,
    home: &Path,
) -> Vec<Value> {
    let tree = target.with_extension("tree.json");
    let args = vec![
        expanded.to_string_lossy().into_owned(),
        "--component".into(),
        "next-app-router:/#route".into(),
        "--width".into(),
        width.to_string(),
        "--height".into(),
        height.to_string(),
        "--tree-out".into(),
        tree.to_string_lossy().into_owned(),
        "--out".into(),
        target.to_string_lossy().into_owned(),
    ];
    run("layout-boxes", &args, home);
    serde_json::from_slice(&fs::read(target).expect("layout boxes")).expect("layout boxes json")
}

fn elements(node: &Value, out: &mut Vec<Value>) {
    if node.get("kind").and_then(Value::as_str) == Some("element") {
        out.push(node.clone());
    }
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            elements(child, out);
        }
    }
}

fn expanded_elements(expanded: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    elements(&expanded["components"][0]["root"], &mut out);
    out
}

fn unresolved_positions(expanded: &Value) -> usize {
    expanded_elements(expanded)
        .into_iter()
        .filter(|element| {
            element["style"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|style| {
                    style["property"] == "position" && style["value"]["kind"] == "unresolved"
                })
        })
        .count()
}

fn length_style(element: &Value, property: &str) -> Option<f64> {
    element["style"]
        .as_array()?
        .iter()
        .find(|style| style["property"] == property)
        .filter(|style| style["value"]["kind"] == "length")?["value"]["value"]
        .as_f64()
}

fn main_box(boxes: &[Value]) -> Value {
    boxes
        .iter()
        .find(|entry| entry["tag"] == "main")
        .expect("main layout box")
        .clone()
}

fn comparable_geometry(entry: &Value) -> (f64, f64, f64, f64) {
    (
        entry["x"].as_f64().expect("x"),
        entry["y"].as_f64().expect("y"),
        entry["width"].as_f64().expect("width"),
        entry["height"].as_f64().expect("height"),
    )
}

#[test]
fn proven_edge_matches_the_control_main_geometry_at_mobile_and_desktop_widths() {
    let temp = tempfile::tempdir().expect("temporary fixture");
    let home = temp.path().join("home");
    fs::create_dir_all(&home).expect("home");
    let positive = temp.path().join("positive");
    write_project(&positive, true, false);
    let initial = map_project(&positive, &home);
    write_artifact(&positive, &initial, "/", "/html[1]/body[1]/div[1]");
    let proven_archive = map_project(&positive, &home);
    let model: Value = serde_json::from_slice(
        &fs::read(proven_archive.join("source-model.json")).expect("proven source model"),
    )
    .expect("proven source model json");
    assert_eq!(
        model["documentAncestry"].as_array().map(Vec::len),
        Some(1),
        "valid mapping must be staged as additive evidence"
    );
    let inputs: Value = serde_json::from_slice(
        &fs::read(proven_archive.join("source-inputs.json")).expect("source inputs"),
    )
    .expect("source inputs json");
    assert_eq!(
        inputs["states"]["default"]["execution"]["routeShells"]["/"]["documentAncestry"]["status"],
        "proven"
    );

    let control = temp.path().join("control");
    write_project(&control, false, false);
    let control_archive = map_project(&control, &home);

    for (width, height) in [(390, 844), (1440, 920)] {
        let positive_expanded_path = temp.path().join(format!("positive-{width}.json"));
        let control_expanded_path = temp.path().join(format!("control-{width}.json"));
        let (positive_report, positive_expanded) = expand(
            &proven_archive,
            width,
            height,
            &positive_expanded_path,
            &home,
        );
        let (_control_report, control_expanded) = expand(
            &control_archive,
            width,
            height,
            &control_expanded_path,
            &home,
        );
        assert_eq!(
            positive_report["report"]["documentAncestryProofsApplied"], 1,
            "the scoped proof must apply at {width}x{height}"
        );
        let positive_elements = expanded_elements(&positive_expanded);
        let tags: Vec<&str> = positive_elements
            .iter()
            .filter_map(|element| element["tag"].as_str())
            .collect();
        for boundary in ["Alpha", "Beta", "Gamma"] {
            assert!(
                !tags.contains(&boundary),
                "{boundary} must not project a box at {width}x{height}: {tags:?}"
            );
        }
        assert_eq!(unresolved_positions(&positive_expanded), 0);
        assert_eq!(unresolved_positions(&control_expanded), 0);
        let positive_main = positive_elements
            .iter()
            .find(|element| element["tag"] == "main")
            .expect("positive main element");
        assert_eq!(
            length_style(positive_main, "width"),
            Some(120.0),
            "the direct-document child-combinator selector must apply after proven omission"
        );
        assert!(
            positive_expanded.get("documentAncestry").is_none(),
            "expanded output must not reuse route proof evidence"
        );
        let typed: sm::SourceModel = serde_json::from_value(positive_expanded.clone())
            .expect("expanded output deserializes as a source model");
        sm::validate(&typed).expect("expanded output remains valid schema-v1 evidence");

        let positive_boxes = layout_boxes(
            &positive_expanded_path,
            width,
            height,
            &temp.path().join(format!("positive-boxes-{width}.json")),
            &home,
        );
        let control_boxes = layout_boxes(
            &control_expanded_path,
            width,
            height,
            &temp.path().join(format!("control-boxes-{width}.json")),
            &home,
        );
        assert_eq!(
            comparable_geometry(&main_box(&positive_boxes)),
            comparable_geometry(&main_box(&control_boxes)),
            "main content becomes geometry-comparable to the no-boundary control at {width}x{height}"
        );
    }

    let inputs_path = proven_archive.join("source-inputs.json");
    let original_inputs = fs::read(&inputs_path).expect("read original inputs");
    let mut overridden: Value = serde_json::from_slice(&original_inputs).expect("inputs json");
    overridden["states"]["default"]["slots"]["unrelated"] = json!(true);
    fs::write(
        &inputs_path,
        serde_json::to_vec(&overridden).expect("input json"),
    )
    .expect("write inputs");
    let overridden_path = temp.path().join("state-override.json");
    let (override_report, overridden_expanded) =
        expand(&proven_archive, 390, 844, &overridden_path, &home);
    fs::write(&inputs_path, original_inputs).expect("restore inputs");
    assert_eq!(
        override_report["report"]["documentAncestryProofsRejected"]["state-values-unproven"], 1,
        "an unbound selected state value must reject the proof"
    );
    assert!(unresolved_positions(&overridden_expanded) >= 3);

    let mut shell = OpenOptions::new()
        .append(true)
        .open(proven_archive.join("browserless-next/shells/index.html"))
        .expect("open archived shell");
    shell
        .write_all(b"<!-- stale archive byte -->")
        .expect("mutate shell");
    drop(shell);
    let stale_path = temp.path().join("stale-archive.json");
    let (_report, stale) = expand(&proven_archive, 390, 844, &stale_path, &home);
    assert!(unresolved_positions(&stale) >= 3);
    assert!(
        stale["diagnostics"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|diagnostic| { diagnostic["code"] == "document-ancestry-unverified" }),
        "changed archived bytes must be reported as unverified evidence: {stale}"
    );
}

#[test]
fn real_wrapper_wrong_route_missing_and_stale_evidence_stay_conservative() {
    let temp = tempfile::tempdir().expect("temporary fixture");
    let home = temp.path().join("home");
    fs::create_dir_all(&home).expect("home");

    let mut archives = Vec::new();

    let missing = temp.path().join("missing");
    write_project(&missing, true, false);
    archives.push(("missing evidence", map_project(&missing, &home), 3));

    let wrong_route = temp.path().join("wrong-route");
    write_project(&wrong_route, true, false);
    let initial = map_project(&wrong_route, &home);
    write_artifact(&wrong_route, &initial, "/other", "/html[1]/body[1]/div[1]");
    archives.push(("wrong route", map_project(&wrong_route, &home), 3));

    let changed_build = temp.path().join("changed-build");
    write_project(&changed_build, true, false);
    let initial = map_project(&changed_build, &home);
    write_artifact(&changed_build, &initial, "/", "/html[1]/body[1]/div[1]");
    fs::write(changed_build.join(".next/BUILD_ID"), "another-build").expect("change build id");
    archives.push(("changed build", map_project(&changed_build, &home), 3));

    let stale_source = temp.path().join("stale-source");
    write_project(&stale_source, true, false);
    let initial = map_project(&stale_source, &home);
    write_artifact(&stale_source, &initial, "/", "/html[1]/body[1]/div[1]");
    fs::write(
        stale_source.join("app/page.tsx"),
        r#"export default function Page(){return <main id="content"><a href="/other">Changed</a></main>}"#,
    )
    .expect("change source input");
    archives.push(("stale source", map_project(&stale_source, &home), 3));

    let duplicate_mapping = temp.path().join("duplicate-mapping");
    write_project(&duplicate_mapping, true, false);
    let initial = map_project(&duplicate_mapping, &home);
    write_artifact(&duplicate_mapping, &initial, "/", "/html[1]/body[1]/div[1]");
    let artifact_path = duplicate_mapping.join(".next/server/app/index.html.ancestry.json");
    let mut artifact: Value = serde_json::from_slice(&fs::read(&artifact_path).expect("artifact"))
        .expect("artifact json");
    let duplicate = artifact["proofs"][0].clone();
    artifact["proofs"]
        .as_array_mut()
        .expect("proof array")
        .push(duplicate);
    fs::write(
        &artifact_path,
        serde_json::to_vec(&artifact).expect("artifact json"),
    )
    .expect("write duplicate artifact");
    archives.push((
        "duplicate mapping",
        map_project(&duplicate_mapping, &home),
        3,
    ));

    let real_wrapper = temp.path().join("real-wrapper");
    write_project(&real_wrapper, true, true);
    let initial = map_project(&real_wrapper, &home);
    write_artifact(
        &real_wrapper,
        &initial,
        "/",
        "/html[1]/body[1]/aside[1]/div[1]",
    );
    archives.push(("real wrapper", map_project(&real_wrapper, &home), 3));

    for (name, archive, minimum_unresolved) in archives {
        let model: Value = serde_json::from_slice(
            &fs::read(archive.join("source-model.json")).expect("source model"),
        )
        .expect("source model json");
        assert!(
            model
                .get("documentAncestry")
                .and_then(Value::as_array)
                .is_none_or(Vec::is_empty),
            "{name} must not stage unproven document ancestry evidence"
        );
        let expanded_path = temp.path().join(format!("negative-{name}.json"));
        let (_report, expanded) = expand(&archive, 390, 844, &expanded_path, &home);
        let negative_elements = expanded_elements(&expanded);
        let tags: Vec<&str> = negative_elements
            .iter()
            .filter_map(|element| element["tag"].as_str())
            .collect();
        for boundary in ["Alpha", "Beta", "Gamma"] {
            assert!(
                tags.contains(&boundary),
                "{name}: {boundary} must remain a conservative boundary"
            );
        }
        assert!(
            unresolved_positions(&expanded) >= minimum_unresolved,
            "{name}: unresolved positioning evidence must remain explicit"
        );
        let main = negative_elements
            .iter()
            .find(|element| element["tag"] == "main")
            .expect("negative main element");
        assert_ne!(
            length_style(main, "width"),
            Some(120.0),
            "{name}: the direct-document cascade selector must remain unapplied"
        );
    }
}
