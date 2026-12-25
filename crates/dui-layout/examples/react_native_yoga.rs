//! Compare React Native ViewStyle objects through the native converter, v1 reader and
//! the same layout pass as GPUI. See scripts/platforms/react-native-host/README.md.
#[path = "react_native_yoga/replay.rs"]
mod replay;
use replay::{Frames, geometry, same};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};
use std::{env, fs};

#[cfg(not(test))]
const ROOT: &str = ".";
#[cfg(test)]
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const VIEWPORTS: &str = "scripts/platforms/react-native-host/viewports.json";
const BIG_RECORD: &str = "scripts/platforms/react-native-host/yoga-viewports.json";
const CASES: &str = "scripts/platforms/react-native-host/cases.json";
const RECORD: &str = "scripts/platforms/react-native-host/yoga.json";
const GEOMETRY: &str = "scripts/platforms/react-native-host/geometry.json";
const GEOMETRY_RECORD: &str = "scripts/platforms/react-native-host/yoga-geometry.json";
type Views = BTreeMap<String, Value>;
type Measurements = BTreeMap<String, Frames>;

fn read(path: &str) -> String {
    fs::read_to_string(Path::new(ROOT).join(path)).expect(path)
}

/// Hold the narrow container fixed for controls that depend on overflow or
/// wrapping. For all other cases the outer View gets the full viewport.
fn views(large: bool) -> Views {
    let mut cases: Vec<Value> = serde_json::from_str(&read(CASES)).expect("cases");
    let extra: Value = serde_json::from_str(&read(VIEWPORTS)).expect("viewport cases");
    let sizes = if large {
        cases.extend_from_slice(extra["cases"].as_array().expect("extra cases"));
        [(390, 844), (1440, 920)]
    } else {
        [(192, 120), (255, 173)]
    };
    let mut out = Views::new();
    for case in cases {
        let name = case["name"].as_str().expect("name");
        let fixed = large
            && extra["constrained"]
                .as_array()
                .expect("constrained names")
                .contains(&case["name"]);
        let omissions = case["omit"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_else(|| std::slice::from_ref(&case["omit"]));
        assert!(!omissions.is_empty());
        for (w, h) in sizes {
            let key = format!("{name}-{w}");
            let size = |mut v: Value| {
                if fixed {
                    v["style"]["width"] = json!(192);
                    v["style"]["height"] = json!(120);
                    v = json!({"style":{},"children":[v]});
                }
                v["style"]["width"] = json!(w);
                v["style"]["height"] = json!(h);
                v
            };
            assert!(
                out.insert(key.clone(), size(case["view"].clone()))
                    .is_none()
            );
            for omit in omissions {
                let (path, field) = omit
                    .as_str()
                    .expect("omission")
                    .rsplit_once('/')
                    .expect("field path");
                let mut view = case["view"].clone();
                view.pointer_mut(path)
                    .and_then(Value::as_object_mut)
                    .and_then(|style| style.remove(field))
                    .expect("omitted input must exist");
                let suffix = if large {
                    format!("without-{field}")
                } else {
                    "omitted".to_owned()
                };
                assert!(out.insert(format!("{key}-{suffix}"), size(view)).is_none());
            }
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

fn check_controls(views: &Views, frames: &Measurements) {
    assert!(frames.keys().eq(views.keys()));
    for (name, boxes) in frames {
        assert_eq!(count_views(&views[name]), boxes.len(), "{name}");
        if let Some(full) = name
            .strip_suffix("-omitted")
            .or_else(|| name.split_once("-without-").map(|(key, _)| key))
        {
            assert!(!same(boxes, &frames[full]), "{full}: ineffective control");
        }
    }
}

#[test]
fn every_converted_view_matches_yoga_in_both_orders() {
    verify(None);
}

fn measure(host: &str, views: &Views) {
    let raw = run(&mut Command::new(host), &json!(views));
    let frames: Measurements = serde_json::from_str(&raw).expect("Yoga frames");
    check_controls(views, &frames);
    print!("{}", records(&frames));
}

fn records(frames: &Measurements) -> String {
    let mut lines = Vec::new();
    for (name, boxes) in frames {
        lines.push(format!("  {}: {}", json!(name), json!(boxes)));
    }
    format!("{{\n{}\n}}\n", lines.join(",\n"))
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
        if name == "backgroundColor" {
            // Resolved ViewStyle color facts carry RGBA bytes. The source uses #RRGGBB.
            let hex = raw
                .as_str()
                .and_then(|s| s.strip_prefix('#'))
                .expect("hex color");
            assert_eq!(hex.len(), 6);
            let [_, r, g, b] = u32::from_str_radix(hex, 16).expect("RGB").to_be_bytes();
            fact["value"] = json!([r, g, b, 255]);
        } else if let Some(percent) = raw.as_str().and_then(|s| s.strip_suffix('%')) {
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
        Command::new("node")
            .current_dir(ROOT)
            .arg("scripts/platforms/convert.mjs"),
        &batch,
    );
    let mut result: Value = serde_json::from_str(&raw).expect("native conversion");
    check_conversion(&result);
    serde_json::from_value(result["children"].take()).expect("converted roots")
}

fn document(root: Value, location: &Value, digest: &str) -> Value {
    json!({"schemaVersion":1,"extractor":{"name":"react-native-yoga","version":"1"},
        "files":[{"path":location["file"],"language":"json","sha256":digest}],
        "components":[{"id":"case","name":"View","location":location,"root":root}]})
}

fn geometry_views() -> Views {
    serde_json::from_str(&read(GEOMETRY)).expect("flex geometry cases")
}

fn main() {
    match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [flag, host] if flag == "--measure-geometry" => measure(host, &geometry_views()),
        [flag, host] if flag == "--measure" => measure(host, &views(false)),
        [flag, host] if flag == "--measure-viewports" => measure(host, &views(true)),
        [flag, tool, dir] if flag == "--draw" => verify(Some((tool, Path::new(dir)))),
        [] => verify(None),
        _ => panic!(
            "expected --measure HOST, --measure-viewports HOST, --measure-geometry HOST, --draw DRAW_MODELS DIR or no arguments"
        ),
    }
}

fn verify(draw: Option<(&str, &Path)>) {
    let geometry_dir = draw.map(|(tool, dir)| (tool, dir.join("geometry")));
    for (views, record, capture) in [
        (views(false), RECORD, None),
        (views(true), BIG_RECORD, draw),
        (
            geometry_views(),
            GEOMETRY_RECORD,
            geometry_dir
                .as_ref()
                .map(|(tool, dir)| (*tool, dir.as_path())),
        ),
    ] {
        let expected: Measurements =
            serde_json::from_str(&read(record)).expect("Yoga measurements");
        check_controls(&views, &expected);
        // Hash the actual resolved input, including the outer dimensions and omissions.
        let source = json!(views);
        let hash = run(Command::new("shasum").args(["-a", "256"]), &source);
        let loc = json!({"file":"resolved-views.json","line":1,"column":1,"start":0,"end":source.to_string().len()});
        if let Some((_, dir)) = capture {
            fs::create_dir_all(dir).expect("capture folder");
            fs::write(dir.join("resolved-views.json"), source.to_string()).expect("resolved views");
        }
        // A flattened RN style object has no ordering between distinct keys.
        for reverse in [false, true] {
            let nodes = converted(&views, &loc, reverse);
            assert_eq!(nodes.len(), views.len());
            let docs: Views = views
                .keys()
                .cloned()
                .zip(
                    nodes
                        .into_iter()
                        .map(|root| document(root, &loc, &hash[..64])),
                )
                .collect();
            let actual = docs
                .iter()
                .map(|(name, doc)| (name.clone(), geometry(&views[name], doc)))
                .collect();
            println!("{record}, reversed keys {reverse}");
            compare(&views, &expected, &actual);
            if let Some((tool, dir)) = capture {
                let painted = draw_models(tool, dir, &views, &docs, reverse);
                compare(&views, &expected, &painted);
            }
        }
    }
}

fn compare(views: &Views, expected: &Measurements, actual: &Measurements) {
    let mut failed = 0;
    for (name, wanted) in expected {
        let found = &actual[name];
        if !same(wanted, found) {
            eprintln!("{name}: Yoga {wanted:?}, dui {found:?}");
            failed += 1;
        }
    }
    println!(
        "{} trees, {} boxes, {failed} trees differ",
        views.len(),
        expected.values().map(Vec::len).sum::<usize>()
    );
    assert_eq!(failed, 0);
    check_controls(views, actual);
}

fn draw_models(tool: &str, dir: &Path, views: &Views, docs: &Views, reverse: bool) -> Measurements {
    let out = dir.join(if reverse { "reversed" } else { "forward" });
    fs::create_dir(&out).expect("use a fresh output folder");
    let mut list = String::new();
    for (name, doc) in docs {
        let model = out.join(format!("{name}.json"));
        let png = out.join(format!("{name}.png"));
        fs::write(&model, doc.to_string()).expect("model");
        let style = &views[name]["style"];
        let w = &style["width"];
        let h = &style["height"];
        list.push_str(&format!(
            "{}\t{}\t{w}\t{h}\n",
            model.display(),
            png.display()
        ));
    }
    let jobs = out.join("models.tsv");
    fs::write(&jobs, list).expect("draw list");
    let status = Command::new(tool)
        .env("DUI_DRAW_BOXES", "1")
        .arg(jobs)
        .status()
        .expect("run draw-models");
    assert!(status.success());
    let mut painted = Measurements::new();
    for name in docs.keys() {
        let png = out.join(format!("{name}.png"));
        assert!(fs::metadata(png).expect("PNG").len() > 0);
        let raw = fs::read(out.join(format!("{name}.png.json"))).expect("draw report");
        let report: Value = serde_json::from_slice(&raw).expect("report JSON");
        assert_eq!(report["unrenderable"], json!([]), "{name}");
        assert_eq!(report["open"], json!([]), "{name}");
        for item in report["unresolved"].as_array().expect("unresolved") {
            assert!(
                matches!(
                    item["property"].as_str(),
                    Some("rootFontSize" | "colorScheme")
                ),
                "{name}: {item}"
            );
        }
        let frames = report["boxes"]
            .as_array()
            .expect("GPUI boxes")
            .iter()
            .map(|b| {
                ["x", "y", "width", "height"].map(|field| b[field].as_f64().expect("coordinate"))
            })
            .collect();
        painted.insert(name.clone(), frames);
    }
    fs::write(out.join("gpui.json"), records(&painted)).expect("GPUI evidence");
    painted
}
