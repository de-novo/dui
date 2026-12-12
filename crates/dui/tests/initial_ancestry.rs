//! A synthetic build emits source and HTML together. Only a forwarded
//! occurrence gets a mapping. No search for a matching ID or subtree.
use dui_layout::{BoxNode, DeterministicTextMeasurer, LayoutInput, layout_model};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const LAYOUT: &str = "app/layout.tsx";
const SHELL: &str = ".next/server/app/index.html";
const MAP: &str = ".next/server/app/index.html.dui.json";

fn write(root: &Path, file: &str, content: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, content).expect("write fixture");
}

fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

fn build(root: &Path, case: &str) {
    let app = root.join("project");
    write(
        &app,
        "package.json",
        r#"{"name":"ancestry","dependencies":{"next":"16.0.0","react":"19.0.0"}}"#,
    );
    write(&app, ".next/BUILD_ID", "one");
    let mut source = String::from(
        "import { Alpha, Beta, Gamma } from 'example-boundaries';\nexport default function Layout({children}) { return <html>",
    );
    let mut html = String::from(
        r#"<!doctype html><html><head><link rel="stylesheet" href="/_next/static/chunks/styles.css"></head>"#,
    );
    let mut path = Vec::new();
    let mut emit = |source: &mut String, html: &mut String, tag: &str, host: bool| {
        path.push(json!({"file": LAYOUT, "start": source.len()}));
        source.push_str(tag);
        let offset = html.len();
        if host {
            html.push_str(tag);
        }
        offset
    };
    let body = emit(&mut source, &mut html, "<body>", true);
    for tag in ["<Alpha>", "<Beta>", "<Gamma>"] {
        emit(&mut source, &mut html, tag, false);
    }
    if case == "real" {
        html.push_str("<aside>");
    }
    let (open, close) = if case == "authored" {
        ("<aside>", "</aside>")
    } else {
        (r#"<div id="frame">"#, "</div>")
    };
    let child = emit(&mut source, &mut html, open, true);
    let content = r#"<main id="content"><a href="/other">Details</a></main>"#;
    source.push_str("{children}");
    source.push_str(close);
    source.push_str("</Gamma></Beta></Alpha></body></html> }");
    html.push_str(content);
    html.push_str(close);
    if case == "real" {
        html.push_str("</aside>");
    }
    if case == "duplicate" {
        html.push_str(&html[child..].to_owned());
    }
    if case == "script" {
        html.push_str("<script>document.body.remove()</script>");
    }
    html.push_str("</body></html>");
    let mut files = json!({});
    for (file, text) in [
        (LAYOUT, source.as_str()),
        (
            "app/page.tsx",
            &format!("export default function Page(){{return {content}}}"),
        ),
        (
            "app/other/page.tsx",
            "export default function Other(){return <main>Other</main>}",
        ),
        (
            ".next/static/chunks/styles.css",
            "aside{position:fixed}body > div{width:211px}",
        ),
    ] {
        write(&app, file, text);
        files[file] = json!(digest(text));
    }
    let mut mapping = json!({
        "version":1, "phase":"initial", "state":"default", "appRoot":"", "route":"/",
        "buildId":"one", "files":files, "htmlSha256":digest(&html),
        "sourcePath":path, "bodyStart":body, "childStart":child,
    });
    match case {
        "missing" => return,
        "scope" => mapping["appRoot"] = json!("sibling"),
        "route" => mapping["route"] = json!("/other"),
        "settled" => mapping["phase"] = json!("settled"),
        "state" => mapping["state"] = json!("other"),
        "build" => write(&app, ".next/BUILD_ID", "two"),
        "source" => write(&app, LAYOUT, &format!("{source}\n")),
        "document" => html = html.replace("Details", "Old"),
        "parent-offset" => mapping["bodyStart"] = json!(body + 1),
        "child-offset" => mapping["childStart"] = json!(child + 1),
        "source-parent" => mapping["sourcePath"][0]["start"] = json!(0),
        "source-child" => mapping["sourcePath"][4]["start"] = json!(0),
        "authored" | "no-map" | "direct" | "real" | "duplicate" | "script" => {}
        _ => panic!("unknown case {case}"),
    }
    write(&app, SHELL, &html);
    if case != "no-map" {
        write(&app, MAP, &mapping.to_string());
    }
}

fn cli(root: &Path, args: &[&str]) -> Value {
    let result = Command::new(env!("CARGO_BIN_EXE_dui"))
        .current_dir(root)
        .env("HOME", root.join("home"))
        .args(args)
        .output()
        .expect("dui");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice(&result.stdout).expect("cli json")
}

fn map(root: &Path) -> PathBuf {
    let mapped = cli(
        root,
        &["map", root.join("project").to_str().expect("project")],
    );
    assert!(mapped["browser"].is_null());
    PathBuf::from(mapped["output"].as_str().expect("archive"))
}

fn read(path: PathBuf) -> Value {
    serde_json::from_slice(&fs::read(path).expect("read")).expect("json")
}

fn expand(run: &Path, width: &str, height: &str) -> Value {
    expand_state(run, width, height, "default")
}

fn expand_state(run: &Path, width: &str, height: &str, state: &str) -> Value {
    let response = cli(
        run,
        &[
            "expand",
            "source-model.json",
            "--component",
            "next-app-router:/#route",
            "--state",
            state,
            "--width",
            width,
            "--height",
            height,
            "--language",
            "en",
            "--out",
            "expanded.json",
        ],
    );
    assert_eq!(response["execution"]["status"], "off");
    read(run.join("expanded.json"))
}

fn chain(model: &Value) -> Vec<&Value> {
    let mut node = &model["components"][0]["root"];
    let mut nodes = Vec::new();
    while !node.is_null() {
        nodes.push(node);
        if node["tag"] == "main" {
            return nodes;
        }
        node = &node["children"][0];
    }
    panic!("lost main");
}

fn uncertain(model: &Value) -> usize {
    chain(model)
        .iter()
        .filter(|node| {
            node["style"].as_array().is_some_and(|styles| {
                styles
                    .iter()
                    .any(|s| s["property"] == "position" && s["value"]["kind"] == "unresolved")
            })
        })
        .count()
}

fn find<'a>(node: &'a BoxNode, tag: &str) -> Option<&'a BoxNode> {
    if node.tag.as_deref() == Some(tag) {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, tag))
}

const SIZES: [(&str, &str); 2] = [("390", "844"), ("1440", "920")];

#[test]
fn direct_initial_edge_reaches_cascade_and_layout_only_for_the_bound_archive() {
    let tmp = tempfile::tempdir().expect("project");
    build(tmp.path(), "direct");
    write(
        tmp.path(),
        "project/dui.json",
        r#"{"sourceInputs":{"states":{"alternate":{"slots":{}}}}}"#,
    );
    let run = map(tmp.path());
    let original = read(run.join("source-model.json"));
    assert!(
        original["edges"]
            .as_array()
            .expect("edges")
            .iter()
            .any(|edge| edge["to"]["screen"] == "route:/other")
    );
    let staged = run.join("browserless-next/shells/index.html");
    let bytes = fs::read(&staged).expect("shell");
    for (width, height) in SIZES {
        let positive = expand(&run, width, height);
        assert_eq!(uncertain(&positive), 0);
        let nodes = chain(&positive);
        assert_eq!(nodes.len(), 7);
        assert!(nodes[2..5].iter().all(|n| n["kind"] == "fragment"));
        let (tree, input) = (
            serde_json::from_value(positive.clone()).expect("model"),
            LayoutInput {
                component: "next-app-router:/#route".into(),
                width: width.parse().expect("width"),
                height: height.parse().expect("height"),
                root_font_size: None,
                font_scale: None,
                color_scheme: None,
            },
        );
        let boxes =
            layout_model(&tree, &input, &mut DeterministicTextMeasurer::default()).expect("layout");
        let body = find(&boxes.root, "body").expect("body");
        assert_eq!(body.children[0].tag.as_deref(), Some("div"));
        assert_eq!(find(body, "main").expect("main").width, 211.0);
        fs::write(&staged, b"changed").expect("change shell");
        let unsupported = expand(&run, width, height);
        fs::write(&staged, &bytes).expect("restore shell");
        assert_eq!(uncertain(&unsupported), 3);
        assert!(expand_state(&run, width, height, "alternate") == unsupported);
        for name in ["source-model.json", "source-inputs.json"] {
            let path = run.join(name);
            let original = fs::read(&path).expect("archived artifact");
            let mut changed = original.clone();
            changed.push(b' ');
            fs::write(&path, changed).expect("alter archive");
            assert!(expand(&run, width, height) == unsupported, "{name}");
            fs::write(&path, original).expect("restore archive");
        }
        for (before, after) in chain(&unsupported).iter().zip(nodes) {
            assert_eq!(before["id"], after["id"]);
            assert_eq!(before["location"], after["location"]);
        }
        assert_eq!(positive["edges"], unsupported["edges"]);
        assert_eq!(
            positive["components"][0]["slots"],
            unsupported["components"][0]["slots"]
        );
        assert_eq!(read(run.join("source-model.json")), original);
        println!("{width}x{height}: main position ancestors 3 -> 0, body > div, main width 211");
    }
}

#[test]
fn authored_fixed_box_survives_the_projection() {
    let tmp = tempfile::tempdir().expect("project");
    build(tmp.path(), "authored");
    let run = map(tmp.path());
    for (width, height) in SIZES {
        let model = expand(&run, width, height);
        let nodes = chain(&model);
        assert!(nodes[2..5].iter().all(|n| n["kind"] == "fragment"));
        assert_eq!(nodes[5]["tag"], "aside");
        assert!(
            nodes[5]["style"]
                .as_array()
                .expect("styles")
                .iter()
                .any(|style| style["property"] == "position" && style["value"]["value"] == "fixed")
        );
    }
}

#[test]
fn unsupported_documents_keep_the_unverified_hosts() {
    let baseline = tempfile::tempdir().expect("control");
    build(baseline.path(), "no-map");
    let control = map(baseline.path());
    let expected = SIZES.map(|(width, height)| expand(&control, width, height));
    for case in [
        "no-map",
        "missing",
        "real",
        "duplicate",
        "scope",
        "route",
        "settled",
        "state",
        "build",
        "source",
        "document",
        "script",
        "parent-offset",
        "child-offset",
        "source-parent",
        "source-child",
    ] {
        let tmp = tempfile::tempdir().expect("project");
        build(tmp.path(), case);
        let run = map(tmp.path());
        let inputs = read(run.join("source-inputs.json"));
        assert!(
            inputs["states"]["default"]["execution"]["routeShells"]["/"]
                .get("initialAncestry")
                .is_none(),
            "{case}"
        );
        for ((width, height), reference) in SIZES.into_iter().zip(&expected) {
            let expanded = expand(&run, width, height);
            assert_eq!(uncertain(&expanded), 3, "{case} at {width}");
            // The modified source itself carries a different file digest.
            if case != "source" {
                assert!(
                    expanded == *reference,
                    "{case} changed the expansion at {width}"
                );
            }
        }
    }
}
