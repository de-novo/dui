//! Effects that an application starts with `Element.animate()`, as animations of the model.
//!
//! The executor gives each effect as a `@keyframes` rule and its timing, and names the effects
//! of each element in the tree. Expansion computes the values, as it does for style sheets.

use dui_core::source_model as sm;
use dui_css::{StylesheetFile, easing::easing};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use sm::animation::{Animation, AnimationComposition, AnimationTiming, Easing};
use std::collections::BTreeMap;

/// The attribute that holds the names of an element's effects until `bind` reads it.
const ATTRIBUTE: &str = "data-dui-script-effects";
const FILE: &str = "script-effects.css";
/// Script effects stand above the animations and transitions of style sheets (Web
/// Animations 1 §5.4.2).
const FIRST_ORDER: u32 = 2_000;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Effect {
    name: String,
    rule: String,
    easing: String,
    composition: AnimationComposition,
    timing: AnimationTiming,
    start_ms: f64,
}

/// Keeps the names of the effects of a node of the executed tree with its element.
pub fn mark(node: &Value, props: &mut Map<String, Value>) {
    let names: Vec<&str> = (node["scriptEffects"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect();
    if !names.is_empty() {
        let value = json!({ "kind": "literal", "value": names.join(" ") });
        props.insert(ATTRIBUTE.into(), value);
    }
}

/// Puts the effects of an execution on the marked elements.
pub fn bind(model: &mut sm::SourceModel, execution: &Value) {
    let mut targets = BTreeMap::new();
    for component in &mut model.components {
        take_marks(&mut component.root, &mut targets);
    }
    let effects = (execution["scriptEffects"].as_array().into_iter().flatten())
        .enumerate()
        .filter_map(|(index, effect)| Some((index, Effect::deserialize(effect).ok()?)))
        .filter(|(_, effect)| targets.contains_key(&effect.name));
    let effects: Vec<(usize, Effect)> = effects.collect();
    if effects.is_empty() {
        return;
    }
    let rules: Vec<&str> = effects
        .iter()
        .map(|(_, effect)| effect.rule.as_str())
        .collect();
    let location = add_keyframes(model, rules.join("\n"));
    let mut unread = Vec::new();
    for (index, effect) in effects {
        let target = targets[&effect.name].clone();
        match easing(&effect.easing) {
            Some(curve) => {
                let location = location.get(&effect.name).cloned();
                let animation = animation(index, effect, target, curve);
                (model.animations).extend(location.map(animation));
            }
            None => unread.push(effect.easing),
        }
    }
    if !unread.is_empty() {
        model.diagnostics.push(sm::Diagnostic {
            code: "script-effect-unread".into(),
            message: format!(
                "Script animations with a curve that cannot be read are not in the model: {}.",
                unread.join(", ")
            ),
            location: None,
        });
    }
}

fn animation(
    index: usize,
    effect: Effect,
    target: String,
    curve: Easing,
) -> impl FnOnce(sm::Location) -> Animation {
    move |location| Animation {
        id: format!("{target}/{}", effect.name),
        target,
        trigger: None,
        start_ms: Some(effect.start_ms),
        timeline: None,
        timing: AnimationTiming {
            easing: Some(curve).filter(|curve| *curve != Easing::Linear),
            ..effect.timing
        },
        composition: Some(effect.composition).filter(|kind| *kind != Default::default()),
        order: FIRST_ORDER.saturating_add(u32::try_from(index).unwrap_or(u32::MAX)),
        tracks: Vec::new(),
        keyframes: Some(effect.name),
        geometry: None,
        reduced_motion: None,
        location,
    }
}

/// Adds the rules to the cascade of the document, and returns where each one stands.
fn add_keyframes(model: &mut sm::SourceModel, css: String) -> BTreeMap<String, sm::Location> {
    let sha256 = format!("{:x}", Sha256::digest(&css));
    let Ok(file) = StylesheetFile::parse(FILE, css) else {
        return BTreeMap::new();
    };
    let parsed = dui_css::parse_file(&file).model;
    let locations = (parsed.keyframes.iter())
        .map(|definition| (definition.name.clone(), definition.location.clone()))
        .collect();
    match &mut model.built_css_cascade {
        Some(table) => table.keyframes.extend(parsed.keyframes),
        none => *none = Some(parsed),
    }
    let place = model
        .files
        .partition_point(|known| known.path.as_str() < FILE);
    let file = sm::SourceFile {
        path: FILE.into(),
        language: sm::Language::Css,
        sha256,
        imports: Vec::new(),
    };
    model.files.insert(place, file);
    locations
}

fn take_marks(node: &mut sm::Node, targets: &mut BTreeMap<String, String>) {
    if let sm::Node::Element(element) = node {
        if let Some(sm::Expr::Literal { value }) = element.props.remove(ATTRIBUTE) {
            let names = value.as_str().unwrap_or_default().split(' ');
            targets.extend(names.map(|name| (name.to_owned(), element.id.clone())));
        }
        let shadow = (element.shadow_root.as_mut()).and_then(|root| root.children.as_mut());
        for child in shadow.into_iter().flatten() {
            take_marks(child, targets);
        }
    }
    for child in node.children_mut() {
        take_marks(child, targets);
    }
}

#[cfg(test)]
mod tests {
    use super::{bind, mark};
    use dui_core::source_model as sm;
    use serde_json::{Map, Value, json};

    fn model(props: &Map<String, Value>) -> sm::SourceModel {
        let location = json!({ "file": "a.html", "line": 1, "column": 1, "start": 0, "end": 1 });
        serde_json::from_value(json!({
            "schemaVersion": 1, "extractor": { "name": "dui-lang-html", "version": "0" },
            "files": [{ "path": "a.html", "language": "html", "sha256": "0".repeat(64) }],
            "components": [{ "id": "page", "name": "page", "location": location, "root": {
                "kind": "element", "id": "box", "tag": "div", "props": props,
                "children": [], "location": location
            } }]
        }))
        .expect("a model")
    }

    #[test]
    fn an_effect_becomes_an_animation_of_its_element() {
        let mut props = Map::new();
        mark(
            &json!({ "scriptEffects": ["dui-script-0", "dui-script-1"] }),
            &mut props,
        );
        let mut model = model(&props);
        let effect = |index: u32, easing: &str| {
            json!({
                "name": format!("dui-script-{index}"), "easing": easing, "composition": "add",
                "rule": format!("@keyframes dui-script-{index}{{0%{{opacity:0}}100%{{opacity:1}}}}"),
                "timing": { "durationMs": 100, "iterations": "infinite", "fill": "none" },
                "startMs": 40
            })
        };
        let effects = json!({ "scriptEffects": [effect(0, "ease-in"), effect(1, "bouncy")] });
        bind(&mut model, &effects);
        let [animation] = &model.animations[..] else {
            panic!("the effect with a readable curve");
        };
        assert_eq!(animation.target, "box");
        assert_eq!(animation.start_ms, Some(40.0));
        assert_eq!(animation.keyframes.as_deref(), Some("dui-script-0"));
        assert!(model.diagnostics[0].message.contains("bouncy"));
        let table = model.built_css_cascade.as_ref().expect("a cascade");
        assert_eq!(table.keyframes[0].frames.len(), 2);
        let sm::Node::Element(element) = &model.components[0].root else {
            panic!("an element");
        };
        assert!(element.props.is_empty(), "the mark is gone");
        assert_eq!(sm::validate(&model), Ok(()));
    }
}
