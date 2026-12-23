//! Parts that a look draws with paths, gradients and shadows.

use super::*;
use crate::source_model::{DrawCommand, DrawPaintSource};

/// A sign with this color at its top, and why it is not drawn when it is not.
fn sign(color: &str) -> (SourceModel, Vec<String>) {
    let look = json!({
        "schemaVersion": 1, "look": "test", "system": "none", "base": {},
        "sources": { "own": "this test" },
        "colors": { "warning": { "light": "#ffcc00", "dark": "#332200", "source": "own" } },
        "controls": { "badge": { "source": "own", "root": { "name": "root", "parts": [{
            "name": "sign",
            "drawing": { "source": "core-graphics", "width": 8, "height": 8, "commands": [{
                "op": "fill", "fillRule": "nonzero",
                "path": { "segments": [{ "kind": "move", "x": 0, "y": 0 }, { "kind": "line", "x": 8, "y": 8 }, { "kind": "close" }] },
                "paint": { "opacity": 1, "blend": "source-over", "source": {
                    "kind": "linearGradient", "x0": 0, "y0": 0, "x1": 0, "y1": 8,
                    "stops": [{ "offset": 0, "color": color }, { "offset": 1, "color": "#00000080" }] } }
            }] },
        }] } } },
    });
    let looks = Looks::parse(&[&look.to_string()]).expect("a look");
    let mut model = model(json!({ "kind": "badge", "look": "test" }), &[], json!([]));
    let undrawn = expand_with(&mut model, &looks, ColorScheme::Dark).expect("the look is read");
    (model, undrawn)
}

#[test]
fn a_part_holds_a_drawing_with_the_colors_of_the_look() {
    let (model, undrawn) = sign("$warning");
    assert!(undrawn.is_empty(), "{undrawn:?}");
    validate(&model).expect("the parts are a valid model");
    let Some(Node::Element(canvas)) = part(root(&model), "sign").children.first() else {
        panic!("the sign has no drawing");
    };
    let drawing = canvas.drawing.as_ref().expect("a drawing");
    let [DrawCommand::Fill { paint, .. }] = drawing.commands.as_slice() else {
        panic!("one shape is filled");
    };
    let DrawPaintSource::LinearGradient { stops, .. } = &paint.source else {
        panic!("the shape has a gradient");
    };
    let colors: Vec<_> = stops.iter().map(|stop| stop.color.as_str()).collect();
    assert_eq!(colors, ["#332200ff", "#00000080"]);
}

#[test]
fn a_control_whose_drawing_has_an_unknown_color_is_not_drawn() {
    assert_eq!(sign("$missing").1.len(), 1);
}
