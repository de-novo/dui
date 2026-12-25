//! How particles that leave the plane of their box are seen.
use super::*;
use serde_json::json;
use sm::StyleProperty as P;

fn square() -> Vec<sm::StyleDeclaration> {
    vec![
        declaration(P::Width, px(400.0)),
        declaration(P::Height, px(400.0)),
    ]
}

#[test]
fn particles_with_depth_know_how_their_box_is_seen() {
    // Core Animation on macOS 26.5: an emitter at 240 of 400 pixels, 100 in front of its plane
    // and 500 from the viewer, is drawn at 250.
    let page = |particles: serde_json::Value| {
        let mut own = element("own", "div", Vec::new());
        own.style = square();
        own.particles = Some(Box::new(serde_json::from_value(particles).unwrap()));
        let mut around = element("around", "div", vec![sm::Node::Element(own)]);
        around.style = square();
        around
            .style
            .push(declaration(P::PerspectiveDistance, px(500.0)));
        let tree = layout_test_tree(around);
        box_by_id(&tree, "own").particle_view.clone()
    };
    let flat = json!({"x": 240, "y": 200, "shape": "point", "cells": []});
    assert_eq!(page(flat.clone()), None);
    let mut near = flat;
    near["z"] = json!(100);
    let [x, .., w] = *page(near).expect("view");
    let at = |row: [f64; 4]| row[0] * 240.0 + row[1] * 200.0 + row[2] * 100.0 + row[3];
    assert!((at(x) / at(w) - 250.0).abs() < 1e-9);
}
