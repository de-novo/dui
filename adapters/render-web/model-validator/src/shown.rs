//! Scenes in which the value of a cell shows, for the properties whose shared scene hides it.
//!
//! Each property has one scene. Its target carries a contrast value and, after it, the value
//! of the cell. The reference page has both, the baseline only the contrast. So a cell proves
//! its value: the two pages differ, and a model without its last declaration looks like the
//! baseline. `scenes.rs` has the table. `dist/generate.js` does not see these cells.
mod css;
mod font;
mod scenes;
mod trees;

use crate::{Result, cells::Cell};
use serde_json::{Value, json};

const FILE: &str = "src/Fixture.tsx";
const TOKEN: &str = "src/Fixture.tsx#cellToken";
/// `sp` is a length of a font, times the font scale of the reader.
const FONT_SCALE: f64 = 1.5;

/// A value of the model, with the CSS that means the same.
#[derive(Clone, Debug, PartialEq)]
struct Val {
    model: Value,
    css: String,
}

#[derive(Clone, Debug)]
struct Decl {
    property: &'static str,
    value: Val,
}

/// An element of a scene, or text when it has no tag.
#[derive(Clone, Debug, Default)]
struct Node {
    id: &'static str,
    tag: &'static str,
    text: &'static str,
    /// Attributes of a shape.
    attributes: Vec<(&'static str, &'static str)>,
    style: Vec<Decl>,
    children: Vec<Node>,
}

/// The scene of one property.
#[derive(Clone)]
struct Scene {
    property: &'static str,
    /// The value of the target below the tested one.
    contrast: Val,
    /// What a token stands for, and what the parent has when the target inherits.
    other: Val,
    /// The tree, whose `target` gets the values. It inherits from the node `parent`, or from
    /// the root when there is none.
    tree: fn() -> Node,
    mapping: Option<&'static str>,
    /// The value of a cell that names only a kind, such as a number.
    value: Option<Val>,
    /// The cells this scene is for, by the text after `=`. Empty when it is for all.
    only: &'static [&'static str],
    /// The cells whose value looks like the contrast, so that the other value is below it.
    alike: &'static [&'static str],
    /// The test font that the scene draws with.
    font: bool,
}

fn length(value: f64, unit: &str) -> Val {
    let css = match unit {
        "dp" => format!("{value}px"),
        "sp" => format!("{}px", value * FONT_SCALE),
        "percent" => format!("{value}%"),
        _ => format!("{value}{unit}"),
    };
    let model = json!({ "kind": "length", "value": value, "unit": unit });
    Val { model, css }
}

fn px(value: f64) -> Val {
    length(value, "px")
}

fn word(value: &str) -> Val {
    Val {
        model: json!({ "kind": "keyword", "value": value }),
        css: value.to_owned(),
    }
}

fn color(value: &str) -> Val {
    Val {
        model: json!({ "kind": "color", "value": value }),
        css: value.to_owned(),
    }
}

fn number(value: f64) -> Val {
    Val {
        model: json!({ "kind": "number", "value": value }),
        css: value.to_string(),
    }
}

/// About 20px in every unit and at both sizes of the window. The largest is 86px.
fn amount(unit: &str) -> f64 {
    match unit {
        "px" | "dp" => 24.0,
        "pt" => 18.0,
        "sp" => 16.0,
        "percent" => 30.0,
        "em" => 1.2,
        "rem" | "lh" | "rlh" => 1.5,
        "vh" | "svh" | "lvh" | "dvh" | "cqh" | "cqb" | "cqmin" => 3.0,
        "vw" | "svw" | "lvw" | "dvw" | "cqw" | "cqi" | "cqmax" | "vmin" => 6.0,
        _ => 2.0,
    }
}

/// The value that the cell tests, or `None` for a kind that no scene here has.
fn tested(cell: &Cell, scene: &Scene) -> Option<Val> {
    let word_of = |key: &str| cell.value[key].as_str();
    Some(match cell.kind() {
        "length" => {
            let unit = word_of("unit")?;
            length(amount(unit), unit)
        }
        // CSS has no word for these. The shared scene places their reference by hand.
        "keyword" if matches!(word_of("keyword")?, "text-middle" | "line-middle") => return None,
        "keyword" => word(word_of("keyword")?),
        "inherit" => word("inherit"),
        "clamp" => {
            let part = |value: f64| json!({ "value": value, "unit": "px" });
            Val {
                model: json!({
                    "kind": "clamp", "min": part(12.0), "preferred": part(24.0), "max": part(40.0),
                }),
                css: "clamp(12px, 24px, 40px)".to_owned(),
            }
        }
        "token" => Val {
            model: json!({ "kind": "token", "token": TOKEN, "resolved": scene.other.model }),
            css: scene.other.css.clone(),
        },
        _ => scene.value.clone()?,
    })
}

/// Draws the cell when its property has a scene here.
pub fn draw(cell: &Cell) -> Result<Option<Value>> {
    let Some(property) = cell.property.as_deref() else {
        return Ok(None);
    };
    let Some(scene) = scenes::of(property) else {
        return Ok(None);
    };
    let name = cell.id.split_once('=').map_or("", |(_, name)| name);
    if !scene.only.is_empty() && !scene.only.contains(&name) {
        return Ok(None);
    }
    let Some(value) = tested(cell, &scene) else {
        return Ok(None);
    };
    // The value of the target cannot be told from the same one below it.
    let below = if value.css == scene.contrast.css || scene.alike.contains(&name) {
        &scene.other
    } else {
        &scene.contrast
    };
    let mut baseline = (scene.tree)();
    let of = |value: &Val| Decl {
        property: scene.property,
        value: value.clone(),
    };
    if cell.kind() == "inherit" {
        let parent = find(&mut baseline, "parent").is_some();
        find(&mut baseline, if parent { "parent" } else { "root" })
            .ok_or("missing parent")?
            .style
            .push(of(&scene.other));
    }
    find(&mut baseline, "target")
        .ok_or_else(|| format!("{property}: the scene has no target"))?
        .style
        .push(of(below));
    let mut shown = baseline.clone();
    find(&mut shown, "target")
        .ok_or("missing target")?
        .style
        .push(of(&value));
    let mapping = scene.mapping.map_or_else(
        || {
            format!(
                "CSS property mapping implemented by adapters/render-web/src/browser/ for {property}"
            )
        },
        str::to_owned,
    );
    let mut model = model(&shown, (cell.kind() == "token").then_some(&scene.other));
    let mut face = String::new();
    if scene.font {
        (model["documentStyle"], face) = font::face()?;
    }
    let html = |root: &Node| face.clone() + &css::html(root);
    Ok(Some(json!({
        "cell": cell.id,
        "model": model,
        "spec": spec(&cell.id, &html(&shown), &html(&baseline)),
        "mapping": mapping,
    })))
}

fn find<'a>(node: &'a mut Node, id: &str) -> Option<&'a mut Node> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter_mut().find_map(|child| find(child, id))
}

fn location() -> Value {
    json!({ "file": FILE, "line": 1, "column": 1, "start": 0, "end": 1 })
}

fn model(root: &Node, token: Option<&Val>) -> Value {
    let mut model = json!({
        "schemaVersion": 1,
        "extractor": { "name": "dui-render-web-fixture", "version": "0.2.0" },
        "files": [{ "path": FILE, "language": "typescript", "sha256": "0".repeat(64) }],
        "components": [{
            "id": format!("{FILE}#Fixture"),
            "name": "Fixture",
            "location": location(),
            "root": element(root),
        }],
    });
    if let Some(value) = token {
        model["tokens"] = json!([{
            "id": TOKEN, "name": "cellToken", "group": "other", "value": value.model,
            "syntax": "theme", "location": location(),
        }]);
    }
    model
}

fn element(node: &Node) -> Value {
    if node.tag.is_empty() {
        return json!({
            "kind": "text", "id": node.id, "location": location(),
            "parts": [{ "kind": "literal", "value": node.text }],
        });
    }
    let style = node.style.iter().map(|Decl { property, value }| {
        let from = json!({
            "syntax": "inline", "text": format!("{property}: fixture"), "location": location(),
        });
        json!({ "property": property, "value": value.model, "from": from })
    });
    let mut element = json!({
        "kind": "element", "id": node.id, "tag": node.tag, "location": location(),
        "style": style.collect::<Vec<_>>(),
    });
    for (name, value) in &node.attributes {
        element["props"][name] = json!({ "kind": "literal", "value": value });
    }
    if !node.children.is_empty() {
        element["children"] = node.children.iter().map(self::element).collect();
    }
    element
}

fn spec(cell: &str, reference: &str, baseline: &str) -> Value {
    let stage = |y: u32| json!({ "x": 0, "y": y, "width": 180, "height": 120 });
    let input = json!({ "fontScale": FONT_SCALE });
    let views = [(390, 844), (1440, 920)].map(|(width, height)| {
        json!({
            "width": width,
            "height": height,
            "targetStage": stage(0),
            "referenceStage": stage(128),
            "baselineStage": stage(256),
            "input": input,
            "referenceHtml": reference,
            "baselineHtml": baseline,
            "actions": [],
            "assertions": [
                { "type": "regionEqual", "target": stage(0), "reference": stage(128), "tolerance": 2 },
                { "type": "regionsDiffer", "reference": stage(128), "baseline": stage(256) },
            ],
        })
    });
    json!({ "cell": cell, "input": input, "views": views })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cells;
    use dui_core::source_model::SourceModel;

    #[test]
    fn every_scene_draws_its_property_and_the_model_takes_it() -> Result<()> {
        let mut drawn = std::collections::BTreeSet::new();
        for cell in cells::derive()?.cells {
            let Some(built) = draw(&cell)? else { continue };
            let model = built["model"].to_string();
            SourceModel::from_json(&model).map_err(|error| format!("{}: {error:?}", cell.id))?;
            let view = &built["spec"]["views"][0];
            assert_ne!(
                view["referenceHtml"], view["baselineHtml"],
                "{}: the page does not have the value",
                cell.id
            );
            drawn.extend(cell.property);
        }
        let table: std::collections::BTreeSet<_> = scenes::all()
            .iter()
            .map(|s| s.property.to_owned())
            .collect();
        assert_eq!(drawn, table);
        Ok(())
    }
}
