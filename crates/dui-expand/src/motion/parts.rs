//! The parts of a transform, each on its own.
//!
//! `translate`, `rotate`, `scale` and `transform` animate apart (CSS Transforms 2 §9), and
//! the model draws them as one list. A screen on which only one of them applies tells what
//! that one is.

use super::probe::{Rule, Side, with_rules};
use dui_core::source_model as sm;
use sm::animation::TransformPart;
use std::collections::BTreeSet;

/// The CSS property that writes each part of a transform.
pub(super) const PARTS: [(TransformPart, &str); 4] = [
    (TransformPart::Translate, "translate"),
    (TransformPart::Rotate, "rotate"),
    (TransformPart::Scale, "scale"),
    (TransformPart::Functions, "transform"),
];

/// Declarations that set every part of the transform but one to `none`.
pub(super) fn others_unset(
    part: TransformPart,
    location: &sm::Location,
) -> impl Iterator<Item = sm::BuiltCssDeclaration> {
    let others = PARTS.into_iter().filter(move |(other, _)| *other != part);
    others.map(move |(_, property)| {
        let from = sm::StyleSource {
            syntax: sm::StyleSyntax::Stylesheet,
            text: format!("{property}: none"),
            location: location.clone(),
        };
        dui_css::cascade::expand_declaration(property, "none", false, from)
    })
}

/// The model in which marked elements have one part of their transform alone. The token of a
/// mark is the side of the element.
pub(super) fn isolated(model: &sm::SourceModel, part: TransformPart) -> sm::SourceModel {
    let model = without_important_others(model, part);
    let table = model.built_css_cascade.as_ref();
    let location = table.and_then(|table| Some(&table.rules.first()?.declarations.first()?.from));
    let Some(location) = location.map(|from| from.location.clone()) else {
        return model;
    };
    let rule = |side: Side| Rule {
        token: format!("{side:?}"),
        side,
        declarations: others_unset(part, &location).collect(),
    };
    with_rules(
        &model,
        [Side::Own, Side::Before, Side::After].map(rule).into(),
    )
}

/// The model without the important declarations of the other parts. They stand above the
/// animation origin, so a probe cannot set them to `none`.
pub(super) fn without_important_others(
    model: &sm::SourceModel,
    part: TransformPart,
) -> sm::SourceModel {
    let mut model = model.clone();
    let is_other = |property: &str| {
        let name = property.trim().trim_start_matches("-webkit-");
        (PARTS.iter()).any(|(other, css)| *other != part && name.eq_ignore_ascii_case(css))
    };
    if let Some(table) = &mut model.built_css_cascade {
        for rule in &mut table.rules {
            (rule.declarations).retain(|entry| !(entry.important && is_other(&entry.css_property)));
        }
        let kept = |rule: &sm::BuiltCssRule| !rule.declarations.is_empty();
        let empty = table.rules.iter().filter(|rule| !kept(rule));
        let empty: BTreeSet<String> = empty.map(|rule| rule.id.clone()).collect();
        table.rules.retain(kept);
        for set in &mut table.candidate_sets {
            set.rule_ids.retain(|id| !empty.contains(id));
        }
    }
    let stays = |style: &sm::StyleDeclaration| {
        let written = style.from.text.split_once(':');
        style.important != Some(true) || !written.is_some_and(|(property, _)| is_other(property))
    };
    for component in &mut model.components {
        keep_styles(&mut component.root, &stays);
    }
    model
}

fn keep_styles(node: &mut sm::Node, stays: &impl Fn(&sm::StyleDeclaration) -> bool) {
    if let sm::Node::Element(element) = node {
        element.style.retain(stays);
        let shadow = element.shadow_root.as_mut();
        for child in shadow
            .and_then(|root| root.children.as_mut())
            .into_iter()
            .flatten()
        {
            keep_styles(child, stays);
        }
    }
    for child in node.children_mut() {
        keep_styles(child, stays);
    }
}
