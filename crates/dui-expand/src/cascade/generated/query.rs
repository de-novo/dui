//! The candidates for a property of a generated box.

use crate::cascade::contribution::{Rank, contribution};
use crate::cascade::element_ctx::ElementCascadeCtx;
use crate::cascade::element_tree::ElementTree;
use crate::cascade::evidence::{ClassEvidence, Tri};
use crate::cascade::generated_tags::pseudo_owner_rule;
use crate::cascade::precedence::rank;
use crate::cascade::rule_state::rule_state_uncached;
use crate::cascade::subject_index::subject_mismatch;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

/// Index by a required class in the subject. Icon fonts frequently ship
/// thousands of rules even when a page uses just a handful of glyphs.
#[derive(Default)]
pub(super) struct Index<'a> {
    pub(super) common: Vec<Candidate>,
    pub(super) classes: BTreeMap<&'a str, Vec<Candidate>>,
}

// A broad selector may match every host. Prepare its owner at most once,
// and avoid copying rules for unused icon classes.
pub(super) struct Candidate {
    pub(super) rule_index: usize,
    pub(super) owner: OnceCell<Option<Box<sm::BuiltCssRule>>>,
}

pub(super) fn owner_rule(rule: &sm::BuiltCssRule) -> Option<Box<sm::BuiltCssRule>> {
    pseudo_owner_rule(rule).map(|(_, owner)| owner)
}

pub(super) fn side(name: &str) -> Option<usize> {
    match name {
        "before" => Some(0),
        "after" => Some(1),
        "first-letter" => Some(2),
        "first-line" => Some(3),
        "selection" => Some(4),
        // Chromium's older name for the same box.
        "placeholder" | "-webkit-input-placeholder" => Some(5),
        _ => None,
    }
}

/// The properties that apply to `::first-letter` and `::first-line` (CSS Pseudo-Elements
/// 4 §2.2 and §2.3): fonts, colour, opacity, backgrounds, text decoration and spacing,
/// line layout, and for the first letter also its box edges, float and initial letter.
/// Any other winner does not apply and is dropped.
/// [`typographic_property`] for a CSS property name, longhand or shorthand.
pub(super) fn typographic_css(tag: &str, property: &str) -> bool {
    let property = property.trim_start_matches("-webkit-");
    let mut camel = String::new();
    let mut upper = false;
    for c in property.chars() {
        if c == '-' {
            upper = true;
        } else if upper {
            camel.extend(c.to_uppercase());
            upper = false;
        } else {
            camel.push(c);
        }
    }
    camel.starts_with("background")
        || serde_json::from_value::<sm::StyleProperty>(serde_json::Value::String(camel.clone()))
            .is_ok_and(|known| typographic_property(tag, known))
        || typographic_name(tag, &camel)
}

pub(super) fn typographic_property(tag: &str, property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    let name = serde_json::to_value(property)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default();
    let shared = matches!(
        property,
        P::Color
            | P::Opacity
            | P::Background
            | P::FillLayers
            | P::BackgroundClip
            | P::Visibility
            | P::LetterSpacing
            | P::WordSpacing
            | P::LineHeight
            | P::TextTransform
            | P::VerticalAlign
    );
    let letter =
        tag == sm::GENERATED_FIRST_LETTER_TAG && matches!(property, P::Float | P::BoxShadow);
    shared || letter || typographic_name(tag, &name)
}

/// The property families, by camel-case name prefix, that apply to `::first-letter`
/// and `::first-line` (CSS Pseudo-Elements 4 §2.3, §2.2).
fn typographic_name(tag: &str, name: &str) -> bool {
    let shared = [
        "font",
        "textDecoration",
        "textUnderline",
        "textEmphasis",
        "textShadow",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix));
    let letter = tag == sm::GENERATED_FIRST_LETTER_TAG
        && ["margin", "padding", "border", "corner", "initialLetter"]
            .iter()
            .any(|prefix| name.starts_with(prefix));
    shared || letter
}

pub(super) struct Query<'a> {
    pub(super) table: &'a sm::BuiltCssCascade,
    pub(super) tree: &'a ElementTree,
    pub(super) viewport: Option<Viewport>,
    pub(super) scheme: Option<sm::ColorScheme>,
    pub(super) index: [Index<'a>; 2],
    pub(super) properties: BTreeSet<String>,
}

impl Query<'_> {
    fn resolve(&self, element: usize, index: &Index<'_>) -> Option<sm::GeneratedString> {
        let record = self.tree.element(element);
        let classes = match &record.classes {
            ClassEvidence::Closed(classes) => classes,
            ClassEvidence::Finite { yes, maybe } if maybe.is_empty() => yes,
            ClassEvidence::Finite { .. } | ClassEvidence::PartiallyKnown(_) => return None,
        };
        let rules = index.common.iter().chain(
            classes
                .iter()
                .filter_map(|name| index.classes.get(name.as_str()))
                .flatten(),
        );
        let mut winner: Option<(Rank, &sm::StyleValue, &sm::Location)> = None;
        for candidate in rules {
            let i = candidate.rule_index;
            let rule = &self.table.rules[i];
            if subject_mismatch(&rule.selector_ast, self.tree, element, 0) {
                continue;
            }
            // Test the originating element, but rank the original selector.
            // Keep these selector-cache identities separate from host rules.
            let owner = candidate.owner.get_or_init(|| owner_rule(rule)).as_ref()?;
            let state = rule_state_uncached(
                owner,
                self.table.rules.len() + i,
                ElementCascadeCtx {
                    table: self.table,
                    tree: self.tree,
                    element,
                    viewport: self.viewport,
                    color_scheme: self.scheme,
                },
            )
            .0;
            if state == Tri::No {
                continue;
            }
            // With a separate box or font, inherited inline text alone would
            // be misleading. Box sizing has no effect on an auto inline box.
            if state != Tri::Yes
                || rule
                    .declarations
                    .iter()
                    .any(|d| !matches!(d.css_property.as_str(), "content" | "box-sizing"))
            {
                return None;
            }
            if !rule
                .declarations
                .iter()
                .any(|d| d.css_property == "content")
            {
                continue;
            }
            let candidate = contribution(rule, &self.properties, None)?;
            let priority = rank(self.table, rule, &candidate);
            let value = &rule.declarations[candidate.declaration_index]
                .longhands
                .iter()
                .find(|l| l.css_property == "content")?
                .value;
            if winner.as_ref().is_none_or(|(best, _, _)| priority > *best) {
                winner = Some((priority, value, &candidate.from.location));
            }
        }
        let (_, sm::StyleValue::Unresolved { text, .. }, location) = winner? else {
            return None;
        };
        Some(sm::GeneratedString {
            text: dui_css::syntax::literal_content(text)?,
            location: location.clone(),
        })
    }

    pub(super) fn visit(&self, node: &mut sm::Node) {
        if let sm::Node::Element(host) = node
            && let Some(&idx) = self.tree.by_id.get(&host.id)
        {
            let record = self.tree.element(idx);
            if !record.namespace.is_svg()
                && !record.opaque_component
                && matches!(
                    record.tag.as_str(),
                    "i" | "span"
                        | "b"
                        | "em"
                        | "a"
                        | "strong"
                        | "small"
                        | "div"
                        | "p"
                        | "label"
                        | "button"
                        | "li"
                )
            {
                let before = self.resolve(idx, &self.index[0]);
                let after = self.resolve(idx, &self.index[1]);
                if before.is_some() || after.is_some() {
                    host.generated_text = Some(Box::new(sm::GeneratedText { before, after }));
                }
            }
        }
        for child in node.children_mut() {
            self.visit(child);
        }
    }
}
