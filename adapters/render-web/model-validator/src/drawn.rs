//! What the generator stores of a drawn cell, and the stages and views every cell has.
use crate::{
    css::FONT_SCALE,
    scene::{SceneNode, number_value},
};
use serde_json::{Value, json};

pub struct Drawn {
    pub model: Value,
    pub spec: Value,
    /// What the adapter maps, for the row of the column.
    pub mapping: String,
}

pub const VIEWS: [(i32, i32); 2] = [(390, 844), (1440, 920)];

fn stage(y: i32) -> Value {
    json!({ "x": 0, "y": y, "width": 180, "height": 120 })
}
pub fn target_stage() -> Value {
    stage(0)
}
pub fn reference_stage() -> Value {
    stage(128)
}
pub fn baseline_stage() -> Value {
    stage(256)
}

pub fn region_equal() -> Value {
    json!({
        "type": "regionEqual",
        "target": target_stage(),
        "reference": reference_stage(),
        "tolerance": 2,
    })
}

pub fn regions_differ() -> Value {
    json!({
        "type": "regionsDiffer",
        "reference": reference_stage(),
        "baseline": baseline_stage(),
    })
}

/// The render input of a cell: the font scale and what the cell adds.
pub fn input(own: &[(&str, Value)]) -> Value {
    let mut input = json!({ "fontScale": number_value(FONT_SCALE) });
    for (name, value) in own {
        input[*name] = value.clone();
    }
    input
}

/// One view of a cell: what is drawn in its three stages and what must hold.
pub struct View<'a> {
    pub input: &'a Value,
    pub reference: &'a str,
    pub baseline: &'a str,
    pub actions: &'a [Value],
    pub assertions: Vec<Value>,
}

impl View<'_> {
    pub fn at(self, (width, height): (i32, i32)) -> Value {
        json!({
            "width": width,
            "height": height,
            "targetStage": target_stage(),
            "referenceStage": reference_stage(),
            "baselineStage": baseline_stage(),
            "input": self.input,
            "referenceHtml": self.reference,
            "baselineHtml": self.baseline,
            "actions": self.actions,
            "assertions": self.assertions,
        })
    }
}

/// The scene without the cell's own declaration, which every target holds last.
pub fn baseline_scene(scene: &SceneNode) -> SceneNode {
    let mut baseline = scene.clone();
    baseline.each_target(&mut |node| {
        node.style.pop();
        node.style.extend(node.baseline_style.clone());
    });
    baseline
}
