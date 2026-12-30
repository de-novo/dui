//! Measurements of whole SVG documents. This file holds the model builders they share.

use crate::{
    indexing::measurement_elements,
    measurement_boxes,
    rects::{VisualMatrix, VisualRect},
};
use dui_core::source_model as sm;
use dui_layout::{BoxNode, BoxTree, LayoutFacts, NodeLayoutFacts, Size2};
use serde_json::Value;
use std::collections::BTreeMap;

mod chrome_boxes;
mod empty_and_unproven;
mod shape_reads;

pub(super) fn loc() -> sm::Location {
    sm::Location {
        file: "test".to_owned(),
        line: 1,
        column: 1,
        start: 0,
        end: 0,
    }
}

pub(super) fn lit(text: &str) -> sm::Expr {
    sm::Expr::Literal {
        value: serde_json::Value::String(text.to_owned()),
    }
}

pub(super) fn el(
    id: &str,
    tag: &str,
    attrs: &[(&str, &str)],
    children: Vec<sm::Node>,
) -> sm::Element {
    let mut props = BTreeMap::new();
    for (k, v) in attrs {
        props.insert((*k).to_owned(), lit(v));
    }
    sm::Element {
        prop_sources: Vec::new(),
        id: id.to_owned(),
        tag: tag.to_owned(),
        role: None,
        role_provenance: None,
        module: None,
        package: None,
        props,
        class_evidence: None,
        style: Vec::new(),
        unmodeled_style: Vec::new(),
        unresolved_style: Vec::new(),
        generated_text: None,
        generated_boxes: None,
        marker: None,
        omitted_component_ancestors: Vec::new(),
        drawing: None,
        control: None,
        symbol: None,
        particles: None,
        embedded_document: None,
        children,
        shadow_root: None,
        location: loc(),
    }
}

pub(super) fn with_xpath(mut element: sm::Element, path: &str) -> sm::Element {
    element
        .props
        .insert("data-dui-execution-xpath".to_owned(), lit(path));
    element
}

pub(super) fn fact(display: &str) -> NodeLayoutFacts {
    NodeLayoutFacts {
        display: Some(display.to_owned()),
        ..NodeLayoutFacts::default()
    }
}

fn box_node(
    id: &str,
    tag: &str,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    children: Vec<BoxNode>,
) -> BoxNode {
    BoxNode {
        id: id.to_owned(),
        kind: "element".to_owned(),
        tag: Some(tag.to_owned()),
        x,
        y,
        width,
        height,
        border: Default::default(),
        padding: Default::default(),
        scrollbar: Default::default(),
        unresolved: Vec::new(),
        block_ellipsis: None,
        inline_ellipses: Vec::new(),
        inline_fragments: Vec::new(),
        collapsed_borders: None,
        decoration_area: None,
        image_view_box: None,
        block_fragments: Vec::new(),
        edge_fade: None,
        edge_cutout: None,
        contains_positioned: Default::default(),
        scroll_offset: None,
        scroll_shift: None,
        placement_hidden: false,
        popover_arrow: None,
        pixel_snapping: dui_layout::PixelSnapping::Auto,
        scroll_indicators: None,
        scroll_edge_lines: Vec::new(),
        scroll_range: None,
        placed_transform: None,
        particle_view: None,
        copy_tint: None,
        gaps: Vec::new(),
        text_lines: Vec::new(),
        formula_lines: Vec::new(),
        children,
        transform: None,
    }
}

pub(super) fn visual_matrix(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    matrix: VisualMatrix,
) -> VisualRect {
    VisualRect {
        x,
        y,
        width,
        height,
        matrix: Some(matrix),
    }
}

pub(super) fn run_svg_fixture(
    mut svg: sm::Element,
    svg_pos: (f64, f64),
    svg_size: (f64, f64),
    visual: Option<VisualRect>,
) -> (serde_json::Map<String, Value>, Vec<Value>) {
    svg.props
        .insert("data-dui-execution-xpath".to_owned(), lit("/svg[1]"));
    let root = sm::Node::Element(el("root", "div", &[], vec![sm::Node::Element(svg)]));
    let svg_box = box_node(
        "svg",
        "svg",
        svg_pos.0,
        svg_pos.1,
        svg_size.0,
        svg_size.1,
        Vec::new(),
    );
    let tree = BoxTree {
        component: "root".to_owned(),
        viewport: Size2 {
            width: 800.0,
            height: 600.0,
        },
        root: box_node("root", "div", 0.0, 0.0, 800.0, 600.0, vec![svg_box]),
    };
    let facts = LayoutFacts::from([
        ("root".to_owned(), fact("block")),
        ("svg".to_owned(), fact("inline-block")),
    ]);
    let visuals = BTreeMap::from([("svg".to_owned(), visual)]);
    measurement_boxes(
        measurement_elements(&root, None, None, None),
        &tree,
        &facts,
        &visuals,
        true,
        None,
        &Default::default(),
    )
}

pub(super) fn assert_rect_close(box_json: &Value, expected: (f64, f64, f64, f64), label: &str) {
    let actual = (
        box_json.get("x").and_then(Value::as_f64).expect("x"),
        box_json.get("y").and_then(Value::as_f64).expect("y"),
        box_json
            .get("width")
            .and_then(Value::as_f64)
            .expect("width"),
        box_json
            .get("height")
            .and_then(Value::as_f64)
            .expect("height"),
    );
    for (a, e) in [
        (actual.0, expected.0),
        (actual.1, expected.1),
        (actual.2, expected.2),
        (actual.3, expected.3),
    ] {
        assert!(
            (a - e).abs() < 0.001,
            "{label}: actual {actual:?}, expected {expected:?}"
        );
    }
}
