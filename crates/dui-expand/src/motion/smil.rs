//! SVG's SMIL animations as model animations (SVG Animations 2, SMIL 3.0 Animation and Timing).
//!
//! Each `<animate>`, `<set>`, `<animateTransform>` and `<animateMotion>` becomes a `@keyframes`
//! rule of the property it changes and an animation of its target that names the rule, as
//! script effects do. The values then follow the cascade like those of any keyframe. The
//! document's timeline starts at 0, so `begin` is the delay. What SMIL can do and this module
//! does not read stays in the notes with the reason.

mod attributes;
mod clock;
mod effect;
mod frames;
mod path;
mod transform;

use super::keyframes::BEGAN_BEFORE;
use dui_core::motion::{MotionNote, MotionNoteKind};
use dui_core::source_model as sm;
use dui_css::StylesheetFile;
use sha2::{Digest, Sha256};
use sm::animation::Animation;
use std::collections::BTreeMap;

/// The tags of SMIL's animation elements, as the parser writes them.
const TAGS: [&str; 4] = ["animate", "set", "animateTransform", "animateMotion"];
const FILE: &str = "smil-animations.css";
/// SMIL writes its values into an override style sheet (SVG 1.1 §19.2.9), so they stand above
/// the animations of style sheets and below those of scripts.
const FIRST_ORDER: u32 = 1_500;

/// One animation element and the element it changes.
pub(super) struct Found<'a> {
    pub element: &'a sm::Element,
    pub target: String,
    /// The elements of the document by their `id` attribute.
    pub ids: &'a BTreeMap<String, &'a sm::Element>,
}

/// A literal attribute of an element.
pub(super) fn attribute<'a>(element: &'a sm::Element, name: &str) -> Option<&'a str> {
    match element.props.get(name) {
        Some(sm::Expr::Literal { value }) => value.as_str(),
        _ => None,
    }
}

/// The model with the SMIL animations of its documents, or nothing when it has none.
pub(super) fn with_smil(
    model: &sm::SourceModel,
    notes: &mut Vec<MotionNote>,
) -> Option<sm::SourceModel> {
    let mut ids = BTreeMap::new();
    let mut found = Vec::new();
    for component in &model.components {
        collect(&component.root, None, &mut ids, &mut found);
    }
    if found.is_empty() {
        return None;
    }
    let mut rules = Vec::new();
    let mut animations = Vec::new();
    for (index, (element, target)) in found.into_iter().enumerate() {
        let name = format!("dui-smil-{index}");
        let Some(target) = target.or_else(|| referenced(element, &ids)) else {
            notes.push(open(
                &name,
                &element.id,
                "its target is not an element of the document",
            ));
            continue;
        };
        let entry = Found {
            element,
            target,
            ids: &ids,
        };
        match effect::effect(&entry, &name) {
            Ok(made) => {
                rules.push(made.rule);
                animations.push(animation(
                    &entry,
                    &name,
                    index,
                    made.timing,
                    made.composition,
                ));
            }
            Err(reason) => notes.push(open(&name, &entry.target, reason)),
        }
    }
    let mut model = model.clone();
    add_keyframes(&mut model, rules.join("\n"));
    model.animations.extend(animations);
    Some(model)
}

/// The notes of a change of state: SMIL's timeline began with the document, before the change.
pub(super) fn began_before(model: &sm::SourceModel) -> Vec<MotionNote> {
    let mut ids = BTreeMap::new();
    let mut found = Vec::new();
    for component in &model.components {
        collect(&component.root, None, &mut ids, &mut found);
    }
    (found.into_iter().enumerate())
        .map(|(index, (element, target))| {
            open(
                &format!("dui-smil-{index}"),
                &target.unwrap_or_else(|| element.id.clone()),
                BEGAN_BEFORE,
            )
        })
        .collect()
}

fn open(name: &str, target: &str, reason: &'static str) -> MotionNote {
    MotionNote {
        animation: format!("{target}/{name}"),
        target: target.to_owned(),
        property: None,
        kind: MotionNoteKind::Open(reason),
    }
}

/// The animation elements under `node`, each with its parent, and the elements by `id`.
fn collect<'a>(
    node: &'a sm::Node,
    parent: Option<&'a sm::Element>,
    ids: &mut BTreeMap<String, &'a sm::Element>,
    found: &mut Vec<(&'a sm::Element, Option<String>)>,
) {
    let mut own = parent;
    if let sm::Node::Element(element) = node {
        if let Some(id) = attribute(element, "id") {
            ids.entry(id.to_owned()).or_insert(element);
        }
        if TAGS.contains(&element.tag.as_str()) {
            // An element named by `href` is the target; otherwise the parent is.
            let named = attribute(element, "href").or_else(|| attribute(element, "xlink:href"));
            found.push((
                element,
                named
                    .is_none()
                    .then(|| parent.map(|parent| parent.id.clone()))
                    .flatten(),
            ));
        }
        own = Some(element);
    }
    for child in node.children() {
        collect(child, own, ids, found);
    }
}

/// The element that `href` names, `#id` in the same document.
fn referenced(element: &sm::Element, ids: &BTreeMap<String, &sm::Element>) -> Option<String> {
    let named = attribute(element, "href").or_else(|| attribute(element, "xlink:href"))?;
    ids.get(named.trim().strip_prefix('#')?)
        .map(|target| target.id.clone())
}

fn animation(
    entry: &Found<'_>,
    name: &str,
    index: usize,
    timing: sm::animation::AnimationTiming,
    composition: sm::animation::AnimationComposition,
) -> Animation {
    Animation {
        id: format!("{}/{name}", entry.target),
        target: entry.target.clone(),
        trigger: None,
        start_ms: None,
        timeline: None,
        timing,
        composition: Some(composition).filter(|kind| *kind != Default::default()),
        order: FIRST_ORDER.saturating_add(u32::try_from(index).unwrap_or(u32::MAX)),
        tracks: Vec::new(),
        keyframes: Some(name.to_owned()),
        geometry: None,
        reduced_motion: None,
        location: entry.element.location.clone(),
    }
}

/// Adds the rules to the cascade of the document.
fn add_keyframes(model: &mut sm::SourceModel, css: String) {
    if css.is_empty() {
        return;
    }
    let sha256 = format!("{:x}", Sha256::digest(&css));
    let Ok(file) = StylesheetFile::parse(FILE, css) else {
        return;
    };
    let parsed = dui_css::parse_file(&file).model;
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
}
