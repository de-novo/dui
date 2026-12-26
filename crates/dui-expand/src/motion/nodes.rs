//! The styled nodes of an expanded screen, by id.

use super::colors::ColorSyntax;
use super::pairs::Pairs;
use super::probe::Side;
use crate::cascade::{css_initial_value, style_css_property};
use dui_core::motion::{successor, value_without_animation, writes_part};
use dui_core::source_model as sm;
use sm::animation::{ColorBlend, TransformPart};
use sm::{StyleDeclaration, StyleProperty, StyleValue};
use std::collections::{BTreeMap, BTreeSet};

/// The screen with one keyframe of each name of a group in force, by the isolated part of
/// the transform.
pub(super) type Probes = BTreeMap<(usize, Option<TransformPart>), Nodes>;

pub(super) struct Styled {
    pub parent: Option<String>,
    pub style: Vec<StyleDeclaration>,
    /// The space in which the colors inside other values blend, where it is not sRGB.
    pub spaces: BTreeMap<StyleProperty, ColorBlend>,
    pub unmodeled: Vec<sm::UnmodeledStyle>,
    pub uncertain_timeline: bool,
    /// The text right inside the node, which `content` writes in a generated box.
    pub text: Vec<sm::Expr>,
    pub location: sm::Location,
}

impl Styled {
    /// The values that always apply; the last declaration of a property wins.
    pub fn values(&self) -> BTreeMap<StyleProperty, &StyleValue> {
        (self.style.iter())
            .filter(|declaration| declaration.when.is_none())
            .map(|declaration| (declaration.property, &declaration.value))
            .collect()
    }

    /// The declared or initial value of the node itself.
    pub fn value(&self, property: StyleProperty) -> Option<StyleValue> {
        value_without_animation(property, &[&self.style]).or_else(|| {
            let css = style_css_property(property)?;
            css_initial_value(css, "initial").ok()
        })
    }
}

/// Of the properties that change together, those that say the change: a shorthand and an
/// older property step back when the part or the newer property is there.
pub(super) fn telling(changed: BTreeSet<StyleProperty>) -> Vec<StyleProperty> {
    let said_by = |property: StyleProperty| {
        successor(property).is_some_and(|newer| changed.contains(&newer))
            || (changed.iter()).any(|part| *part != property && writes_part(*part, property))
    };
    (changed.iter().copied())
        .filter(|property| !said_by(*property))
        .collect()
}

#[derive(Default)]
pub(super) struct Nodes(pub BTreeMap<String, Styled>);

impl Nodes {
    pub fn of(model: &sm::SourceModel, colors: &ColorSyntax) -> Self {
        let mut nodes = Self::default();
        for component in &model.components {
            nodes.add(&component.root, None, colors);
        }
        nodes
    }

    fn add(&mut self, node: &sm::Node, parent: Option<&str>, colors: &ColorSyntax) {
        let mut inner = parent;
        if let sm::Node::Element(element) = node {
            inner = Some(&element.id);
            let styled = Styled {
                parent: parent.map(str::to_owned),
                style: (element.style.iter())
                    .map(|declaration| StyleDeclaration {
                        value: colors.value(declaration),
                        ..declaration.clone()
                    })
                    .collect(),
                spaces: (element.style.iter())
                    .filter_map(|entry| Some((entry.property, colors.space(entry)?)))
                    .collect(),
                unmodeled: element.unmodeled_style.clone(),
                uncertain_timeline: element.unresolved_style.iter().any(|issue| {
                    issue.css_property.as_deref().is_some_and(|name| {
                        super::declared::timeline_property(name)
                            && issue.reason != format!("unmodeled property {name}")
                    })
                }),
                text: (element.children.iter())
                    .flat_map(|child| match child {
                        sm::Node::Text(text) => text.parts.clone(),
                        _ => Vec::new(),
                    })
                    .collect(),
                location: element.location.clone(),
            };
            self.0.insert(element.id.clone(), styled);
            if let Some(boxes) = &element.generated_boxes {
                for child in boxes.before.iter().chain(&boxes.after) {
                    self.add(child, inner, colors);
                }
            }
            let shadow = element.shadow_root.as_ref();
            for child in shadow
                .and_then(|root| root.children.as_ref())
                .into_iter()
                .flatten()
            {
                self.add(child, inner, colors);
            }
        }
        for child in node.children() {
            self.add(child, inner, colors);
        }
    }

    /// The same nodes by the ids of another state. A node without one is left out.
    pub fn renamed(self, pairs: &Pairs) -> Self {
        let name = |id: &str| {
            let (owner, side) = Side::split(id);
            let suffix = &id[owner.len()..];
            debug_assert_eq!(suffix.is_empty(), side == Side::Own);
            pairs.0.get(owner).map(|new| format!("{new}{suffix}"))
        };
        let renamed = |(id, node): (String, Styled)| {
            let parent = node.parent.as_deref().and_then(name);
            Some((name(&id)?, Styled { parent, ..node }))
        };
        Self(self.0.into_iter().filter_map(renamed).collect())
    }

    /// Whether a size may blend with one that layout gives, such as `auto` (CSS Values 5
    /// `interpolate-size`, an inherited property).
    pub fn blends_layout_sizes(&self, id: &str) -> bool {
        let declared = |id: &str| {
            let styles = &self.0.get(id)?.unmodeled;
            let mut own = styles.iter().rev();
            own.find(|style| style.css_property == "interpolate-size")
        };
        (self.chain(id).find_map(declared))
            .is_some_and(|style| style.text.contains("allow-keywords"))
    }

    /// The node and its ancestors, innermost first.
    pub fn chain<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a str> {
        std::iter::successors(Some(id), |id| self.0.get(*id)?.parent.as_deref())
    }
}
