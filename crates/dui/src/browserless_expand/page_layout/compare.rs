//! Compare the raw layout trees, before scroll, transforms and paint-only reporting.
//! For each expanded screen put MODEL<TAB>WIDTH<TAB>HEIGHT<TAB>TREE in DUI_LAYOUT_LIST
//! (a file of absolute paths, a distinct scratch TREE per line). Run in this order:
//! export RUST_MIN_STACK=536870912 # debug layout of deeply nested pages
//! cargo test --manifest-path adapters/render-gpui/Cargo.toml --lib web_layouts -- --ignored
//! cargo test --release -p dui --bin dui compare_layouts -- --ignored --nocapture
use super::*;
use dui_core::source_model::Node;
use dui_layout::BoxNode;
use serde_json::json;
use std::{collections::BTreeMap, fs, path::Path, time::Instant};

type Rect = [f64; 4];

fn boxes<'a>(node: &'a BoxNode, out: &mut BTreeMap<&'a str, Vec<Rect>>) {
    out.entry(&node.id)
        .or_default()
        .push([node.x, node.y, node.width, node.height]);
    for child in &node.children {
        boxes(child, out);
    }
}

/// Study: every field of every box, by name: how many differ and by how much at most.
fn fields(
    path: &str,
    a: &serde_json::Value,
    b: &serde_json::Value,
    out: &mut BTreeMap<String, (usize, f64, String)>,
) {
    use serde_json::Value::{Array, Null, Number, Object};
    match (a, b) {
        (Object(x), Object(y)) => {
            for key in x.keys().chain(y.keys().filter(|key| !x.contains_key(*key))) {
                let path = if key == "children" {
                    String::new()
                } else {
                    format!("{path}.{key}")
                };
                fields(
                    &path,
                    x.get(key).unwrap_or(&Null),
                    y.get(key).unwrap_or(&Null),
                    out,
                );
            }
        }
        (Array(x), Array(y)) if x.len() == y.len() => {
            for (x, y) in x.iter().zip(y) {
                fields(path, x, y, out);
            }
        }
        (Number(x), Number(y)) => {
            let by = (x.as_f64().unwrap_or(0.) - y.as_f64().unwrap_or(0.)).abs();
            if by > 1e-9 {
                let entry = out.entry(path.to_owned()).or_default();
                entry.0 += 1;
                if by > entry.1 {
                    entry.1 = by;
                    entry.2 = format!("{x} {y}");
                }
            }
        }
        _ if a == b => {}
        _ => {
            let entry = out.entry(path.to_owned()).or_default();
            entry.0 += 1;
            entry.1 = f64::INFINITY;
            entry.2 = format!("{a} {b}").chars().take(160).collect();
        }
    }
}

fn order<'a>(node: &'a Node, ids: &mut Vec<&'a str>) {
    ids.push(node.id());
    for child in node.children() {
        order(child, ids);
    }
}

fn compare(root: &Node, server: &BoxNode, viewer: &BoxNode) -> serde_json::Value {
    let (mut left, mut right) = (BTreeMap::new(), BTreeMap::new());
    boxes(server, &mut left);
    boxes(viewer, &mut right);
    let mut ids = Vec::new();
    order(root, &mut ids);
    // Include anonymous boxes too. Repeated fragments of one id pair in tree order.
    ids.extend(left.keys().chain(right.keys()).copied());
    let (mut total, mut small, mut large) = (0, 0, 0);
    let mut first = None;
    let mut details = std::env::var_os("DUI_LAYOUT_DIFFS").map(|_| Vec::new());
    for id in ids {
        let a = left.remove(id).unwrap_or_default();
        let b = right.remove(id).unwrap_or_default();
        for i in 0..a.len().max(b.len()) {
            total += 1;
            let (a, b) = (a.get(i), b.get(i));
            let delta = a.zip(b).map_or(f64::INFINITY, |(a, b)| {
                a.iter()
                    .zip(b)
                    .map(|(a, b)| (a - b).abs())
                    .fold(0., f64::max)
            });
            if delta > 0.01 {
                small += 1;
                let difference = || json!({"id":id,"server":a,"viewer":b});
                first.get_or_insert_with(difference);
                if let Some(all) = &mut details {
                    all.push(difference());
                }
            }
            large += usize::from(delta > 0.5);
        }
    }
    let mut summary = json!({"boxes":total,"over001":small,"over05":large,"first":first});
    if let Some(all) = details {
        summary["differences"] = all.into();
    }
    summary
}

#[test]
#[ignore = "requires DUI_LAYOUT_LIST and web_layouts output"]
fn compare_layouts() {
    let list = fs::read_to_string(std::env::var("DUI_LAYOUT_LIST").expect("list")).expect("list");
    let repeats = std::env::var("DUI_LAYOUT_RUNS").map_or(5, |n| n.parse::<usize>().expect("runs"));
    assert!(repeats > 0);
    for row in list.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let [file, width, height, out] = fields[..] else {
            panic!("bad line {row}")
        };
        let source = fs::read_to_string(file).expect(file);
        let plain = dui_core::source_model::unshared_text(&source).expect(file);
        let model: SourceModel = serde_json::from_str(&plain).expect(file);
        let (root_font_size, viewer): (f64, BoxTree) =
            serde_json::from_slice(&fs::read(out).expect(out)).expect(out);
        let screen = &model.components[0];
        let input = LayoutInput {
            component: screen.id.clone(),
            width: width.parse().expect("width"),
            height: height.parse().expect("height"),
            root_font_size: Some(root_font_size),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        assert_eq!(viewer.component, input.component);
        assert_eq!(
            (viewer.viewport.width, viewer.viewport.height),
            (input.width, input.height)
        );
        let evidence = dui_layout_reads::geometry_evidence(&screen.root);
        let index = dui_layout_reads::measurement_elements(
            &evidence,
            model.built_css_cascade.as_ref(),
            None,
            model
                .executed_document
                .as_ref()
                .and_then(|doc| doc.time.as_ref()),
        );
        let mut fonts = FontSession::new(Path::new(file));
        let mut run = || {
            PageLayout::of(
                &mut fonts,
                &model,
                input.clone(),
                index.inline_containment.clone(),
            )
            .expect(file)
        };
        let server = run();
        let mut times = Vec::new();
        for _ in 0..repeats {
            let start = Instant::now();
            let layout = std::hint::black_box(run());
            times.push(start.elapsed().as_micros());
            drop(layout);
        }
        times.sort_unstable();
        let mut result = compare(&screen.root, &server.tree.root, &viewer.root);
        result["model"] = json!(file);
        result["width"] = json!(input.width);
        result["serverMedianUs"] = json!(times[repeats / 2]);
        println!("{result}");
        let mut differing = BTreeMap::new();
        let trees =
            [&server.tree.root, &viewer.root].map(|root| serde_json::to_value(root).expect("tree"));
        fields("", &trees[0], &trees[1], &mut differing);
        println!("FIELDS {file} {differing:?}");
    }
}

#[test]
fn counts_fragments_in_document_order_and_missing_boxes_at_both_thresholds() {
    let node: Node = serde_json::from_value(json!({
        "kind":"text","id":"z","parts":[],
        "location":{"file":"a","line":1,"column":1,"start":0,"end":1}
    }))
    .expect("root");
    let fragment = |id: &str, x: f64| -> BoxNode {
        serde_json::from_value(json!({"id":id,"kind":"text","x":x,"y":0,"width":1,"height":1}))
            .expect("box")
    };
    let mut left = fragment("z", 0.);
    left.children = vec![fragment("z", 0.), fragment("a", 0.)];
    let mut right = fragment("z", 0.01);
    right.children = vec![fragment("z", 0.5)];
    let result = compare(&node, &left, &right);
    assert_eq!(result["boxes"], 3);
    assert_eq!(result["over001"], 2);
    assert_eq!(result["over05"], 1);
    assert_eq!(result["first"]["id"], "z");
    assert_eq!(result["first"]["viewer"][0], 0.5);
}
