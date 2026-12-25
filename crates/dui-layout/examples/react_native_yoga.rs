//! Compare React Native ViewStyle objects through the native converter, v1 reader and
//! the same layout pass as GPUI. See scripts/platforms/react-native-host/README.md.
use dui_core::source_model::SourceModel;
use dui_layout::{BoxNode, DeterministicTextMeasurer, LayoutInput, layout_model};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::process::{Command, Stdio};
use std::{env, fs};

const CASES: &str = "scripts/platforms/react-native-host/cases.json";
const RECORD: &str = "scripts/platforms/react-native-host/yoga.json";
type Frames = Vec<[f64; 4]>;
type Views = BTreeMap<String, Value>;
type Measurements = BTreeMap<String, Frames>;

/// Send each complete style tree and the very same tree with one declaration omitted
/// to both consumers. Width and height are constraints on the outer View.
fn views(source: &str) -> Views {
    let cases: Vec<Value> = serde_json::from_str(source).expect("cases");
    let mut out = Views::new();
    for case in cases {
        let name = case["name"].as_str().expect("name");
        let (path, field) = case["omit"]
            .as_str()
            .expect("omission")
            .rsplit_once('/')
            .expect("field path");
        for (w, h) in [(192, 120), (255, 173)] {
            let key = format!("{name}-{w}");
            let mut view = case["view"].clone();
            view["style"]["width"] = json!(w);
            view["style"]["height"] = json!(h);
            assert!(out.insert(key.clone(), view.clone()).is_none());
            view.pointer_mut(path)
                .and_then(Value::as_object_mut)
                .and_then(|style| style.remove(field))
                .expect("omitted input must exist");
            out.insert(format!("{key}-omitted"), view);
        }
    }
    assert!(!out.is_empty());
    out
}

fn run(command: &mut Command, input: &Value) -> String {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start tool");
    serde_json::to_writer(child.stdin.take().expect("stdin"), input).expect("send views");
    let output = child.wait_with_output().expect("read tool result");
    assert!(output.status.success(), "{command:?}");
    String::from_utf8(output.stdout).expect("UTF-8")
}

fn count_views(view: &Value) -> usize {
    1 + view["children"]
        .as_array()
        .into_iter()
        .flatten()
        .map(count_views)
        .sum::<usize>()
}

fn same(a: &Frames, b: &Frames) -> bool {
    a.len() == b.len()
        && a.iter()
            .flatten()
            .zip(b.iter().flatten())
            .all(|(x, y)| (x - y).abs() <= 0.001)
}

fn check_controls(views: &Views, frames: &Measurements) {
    assert!(frames.keys().eq(views.keys()));
    for (name, boxes) in frames {
        assert_eq!(count_views(&views[name]), boxes.len(), "{name}");
        if let Some(full) = name.strip_suffix("-omitted") {
            assert!(!same(boxes, &frames[full]), "{full}: ineffective control");
        }
    }
}

#[test]
fn the_oracle_measures_every_view_and_every_omission_changes_geometry() {
    let views = views(include_str!(
        "../../../scripts/platforms/react-native-host/cases.json"
    ));
    let frames = serde_json::from_str(include_str!(
        "../../../scripts/platforms/react-native-host/yoga.json"
    ))
    .expect("Yoga results");
    check_controls(&views, &frames);
}

fn measure(host: &str, views: &Views) {
    let raw = run(&mut Command::new(host), &json!(views));
    let frames: Measurements = serde_json::from_str(&raw).expect("Yoga frames");
    check_controls(views, &frames);
    let mut lines = Vec::new();
    for (name, boxes) in &frames {
        lines.push(format!("  {}: {}", json!(name), json!(boxes)));
    }
    println!("{{\n{}\n}}", lines.join(",\n"));
}

/// Resolved facts use dp for unitless RN lengths. Ratios and flex factors have no unit.
fn widget(view: &Value, inherited: &str, location: &Value, reverse: bool) -> Value {
    let style = view["style"].as_object().expect("View style");
    let direction = view["style"]["direction"].as_str().unwrap_or(inherited);
    let mut facts = Vec::new();
    for (name, raw) in style {
        let mut fact = json!({"platform":"ReactNative","path":format!("ViewStyle.{name}"),
            "value": raw, "direction": direction,
            "from":{"syntax":"inline","location":location,"text":format!("{}:{raw}", json!(name))}});
        if let Some(percent) = raw.as_str().and_then(|s| s.strip_suffix('%')) {
            fact["value"] = json!(percent.parse::<f64>().expect("percentage"));
            fact["unit"] = json!("percent");
        } else if raw.is_number()
            && !matches!(
                name.as_str(),
                "flex" | "flexGrow" | "flexShrink" | "aspectRatio"
            )
        {
            fact["unit"] = json!("dp");
        }
        facts.push(fact);
    }
    if reverse {
        facts.reverse();
    }
    let children: Vec<_> = view["children"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|child| widget(child, direction, location, reverse))
        .collect();
    json!({"type":"View","location":location,"facts":facts,"children":children})
}

fn check_conversion(node: &Value) {
    for field in ["unresolvedStyle", "unmodeledStyle"] {
        assert!(
            node.get(field).is_none(),
            "{} {field}: {}",
            node["id"],
            node[field]
        );
    }
    for child in node["children"].as_array().into_iter().flatten() {
        check_conversion(child);
    }
}

fn converted(views: &Views, location: &Value, reverse: bool) -> Vec<Value> {
    // One converter startup. The enclosing View only transports the independent trees.
    let children: Vec<_> = views
        .values()
        .map(|v| widget(v, "ltr", location, reverse))
        .collect();
    let batch =
        json!({"platform":"react-native","type":"View","location":location,"children":children});
    let raw = run(
        Command::new("node").arg("scripts/platforms/convert.mjs"),
        &batch,
    );
    let mut result: Value = serde_json::from_str(&raw).expect("native conversion");
    check_conversion(&result);
    serde_json::from_value(result["children"].take()).expect("converted roots")
}

fn collect(node: &BoxNode, boxes: &mut Frames) {
    assert!(
        node.unresolved.is_empty(),
        "{}: {:?}",
        node.id,
        node.unresolved
    );
    boxes.push([node.x, node.y, node.width, node.height]);
    for child in &node.children {
        collect(child, boxes);
    }
}

fn geometry(view: &Value, root: Value, location: &Value, digest: &str) -> Frames {
    let doc = json!({"schemaVersion":1,"extractor":{"name":"react-native-yoga","version":"1"},
        "files":[{"path":CASES,"language":"json","sha256":digest}],
        "components":[{"id":"case","name":"View","location":location,"root":root}]});
    let model = SourceModel::from_document(&doc).expect("valid v1 model");
    let input = LayoutInput {
        component: "case".into(),
        width: view["style"]["width"].as_f64().expect("width"),
        height: view["style"]["height"].as_f64().expect("height"),
        root_font_size: None,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let tree =
        layout_model(&model, &input, &mut DeterministicTextMeasurer::default()).expect("layout");
    let mut boxes = Vec::new();
    collect(&tree.root, &mut boxes);
    boxes
}

fn main() {
    let views = views(&fs::read_to_string(CASES).expect(CASES));
    match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [flag, host] if flag == "--measure" => return measure(host, &views),
        [] => {}
        _ => panic!("expected --measure HOST or no arguments"),
    }
    let expected: Measurements = serde_json::from_str(&fs::read_to_string(RECORD).expect(RECORD))
        .expect("Yoga measurements");
    check_controls(&views, &expected);
    let hash = Command::new("shasum")
        .args(["-a", "256", CASES])
        .output()
        .expect("hash cases");
    assert!(hash.status.success());
    let digest = String::from_utf8(hash.stdout).expect("digest");
    let loc = json!({"file":CASES,"line":1,"column":1,"start":0,"end":fs::metadata(CASES).expect(CASES).len()});
    // A flattened RN style object has no ordering between distinct keys. In
    // particular a later axis must not replace a more specific logical edge.
    for reverse in [false, true] {
        let nodes = converted(&views, &loc, reverse);
        println!("Reverse declaration order: {reverse}");
        compare(&views, &expected, &loc, &digest[..64], nodes);
    }
}

fn compare(views: &Views, expected: &Measurements, loc: &Value, digest: &str, nodes: Vec<Value>) {
    assert_eq!(nodes.len(), views.len());
    let mut actual = Measurements::new();
    let mut failed = 0;
    let mut count = 0;
    for ((name, view), root) in views.iter().zip(nodes) {
        let wanted = &expected[name];
        let found = geometry(view, root, loc, digest);
        count += wanted.len();
        if !same(wanted, &found) {
            eprintln!("{name}: Yoga {wanted:?}, dui {found:?}");
            failed += 1;
        }
        actual.insert(name.clone(), found);
    }
    println!(
        "{} trees, {count} boxes, {failed} trees differ",
        views.len()
    );
    assert_eq!(failed, 0);
    check_controls(views, &actual);
}
