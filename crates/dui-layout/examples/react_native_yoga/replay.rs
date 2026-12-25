//! Replay a v1 model through the shared layout pass, with no native host or app.
use dui_core::source_model::SourceModel;
use dui_layout::{BoxNode, DeterministicTextMeasurer, LayoutInput, layout_model};
use serde_json::Value;

pub type Frames = Vec<[f64; 4]>;

pub fn same(a: &Frames, b: &Frames) -> bool {
    a.len() == b.len()
        && a.iter()
            .flatten()
            .zip(b.iter().flatten())
            .all(|(x, y)| (x - y).abs() <= 0.001)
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

pub fn geometry(view: &Value, doc: &Value) -> Frames {
    let model = SourceModel::from_document(doc).expect("valid v1 model");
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
