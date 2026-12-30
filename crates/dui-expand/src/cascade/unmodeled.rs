//! Winning declarations of properties the model has no field for.

use super::animation_values::{
    FullRank, animation_declaration_property, animation_entry_names_are_none,
    animation_shorthand_reset_longhand, animation_timing_declaration_property,
    animation_winner_full_rank, inline_animation_full_rank, substituted_animation_value,
};
use super::cache::{RuleQuestion, uniform_shorthand_parts};
use super::candidates::Candidates;
use super::element_ctx::{CascadePass, ElementCascadeCtx};
use super::evidence::{CandidateRuleIds, Decision};
use super::identity::intern_candidate_rule_ids;
use super::logical_competitors::logical_competitors;
use super::property_names::canonical_animation_property;
use super::property_names::model_properties_for_css_property;
use super::rule_lookup::{kept_rule_ids, singleton_cached};
use super::value_text::custom_declaration_raw_text;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

// Keyframe overrides on modeled declarations do not cover an animation
// of an otherwise absent property. Retain the animation declaration for
// layout consumers even when no base declaration had a winner.
pub(crate) fn is_handled_css_property(css_property: &str) -> bool {
    !model_properties_for_css_property(css_property).is_empty()
        || logical_competitors(css_property).is_some()
        || uniform_shorthand_parts(css_property).is_some()
        || matches!(
            css_property,
            "background-position"
                | "background-position-x"
                | "background-position-y"
                | "background-repeat"
                | "font-feature-settings"
                | "font-kerning"
                | "font-optical-sizing"
                | "font-stretch"
                | "font-variant"
                | "font-variant-alternates"
                | "font-variant-caps"
                | "font-variant-east-asian"
                | "font-variant-emoji"
                | "font-variant-ligatures"
                | "font-variant-numeric"
                | "font-variant-position"
                | "font-variation-settings"
                | "font-width"
                | "background-origin"
                | "background-size"
                | "background-clip"
                | "background-blend-mode"
                | "grid-gap"
                | "grid-row-gap"
                | "grid-column-gap"
        )
        || dui_css::border_image::longhand(css_property)
        || dui_css::mask_border::longhand(css_property)
}

/// Whether the layout already accounts for a CSS property: the model holds it, and it is not
/// one of the simple styles the shared layout does not apply yet.
pub(super) fn is_layout_applied_css_property(css_property: &str) -> bool {
    is_handled_css_property(css_property)
        && !dui_css::simple::property(css_property).is_some_and(sm::layout_pending)
}

pub(super) fn unmodeled_css_properties(table: &sm::BuiltCssCascade) -> Vec<String> {
    author_css_properties(table, is_handled_css_property)
}

/// The longhands author rules declare, without those `known` covers.
pub(super) fn author_css_properties(
    table: &sm::BuiltCssCascade,
    known: fn(&str) -> bool,
) -> Vec<String> {
    let mut out = BTreeSet::new();
    for rule in &table.rules {
        if dui_css::rule_targets_pseudo_element(rule) {
            continue;
        }
        for declaration in &rule.declarations {
            if declaration.from.syntax == sm::StyleSyntax::UserAgent {
                continue;
            }
            let text = &declaration.from.text;
            for longhand in declaration
                .longhands
                .iter()
                .chain(declaration.omitted_longhand_resets.iter())
            {
                let prop = longhand.css_property.as_str();
                if prop.is_empty()
                    || prop.starts_with("--")
                    || known(prop)
                    || dui_css::retired::changes_nothing(prop, text)
                {
                    continue;
                }
                out.insert(prop.to_owned());
            }
        }
    }
    out.into_iter().collect()
}

pub(super) fn unmodeled_candidate_rule_ids(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    css_property: &str,
) -> Rc<CandidateRuleIds> {
    kept_rule_ids(RuleQuestion::Unmodeled, table_id, css_property, || {
        let ids: Vec<String> = table
            .rules
            .iter()
            .filter(|rule| !dui_css::rule_targets_pseudo_element(rule))
            .filter(|rule| {
                rule.declarations.iter().any(|declaration| {
                    declaration.from.syntax != sm::StyleSyntax::UserAgent
                        && declaration
                            .longhands
                            .iter()
                            .chain(declaration.omitted_longhand_resets.iter())
                            .any(|longhand| longhand.css_property == css_property)
                })
            })
            .map(|rule| rule.id.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        intern_candidate_rule_ids(table_id, ids)
    })
}

/// What the cascade says about properties without a model field, by element id.
#[derive(Default)]
pub(super) struct UnmodeledDecisions {
    pub(super) winners: BTreeMap<String, Vec<sm::UnmodeledStyle>>,
    pub(super) unresolved: BTreeMap<String, Vec<sm::UnresolvedStyle>>,
}

pub(super) struct UnmodeledProperty {
    css_property: String,
    rule_ids: Rc<CandidateRuleIds>,
    itself: Rc<BTreeSet<String>>,
}

impl UnmodeledProperty {
    pub(super) fn candidates(&self) -> Candidates<'_> {
        Candidates::interned(&self.rule_ids, &self.itself)
    }

    pub(super) fn changes_nothing(&self, text: &str) -> bool {
        dui_css::retired::changes_nothing(&self.css_property, text)
    }
}

/// The properties among `css_properties` that rules of `table` declare, with those rules.
pub(super) fn with_rules(
    css_properties: impl IntoIterator<Item = String>,
    table: &sm::BuiltCssCascade,
    table_id: usize,
) -> Vec<UnmodeledProperty> {
    css_properties
        .into_iter()
        .filter_map(|css_property| {
            let rule_ids = unmodeled_candidate_rule_ids(table, table_id, &css_property);
            (!rule_ids.is_empty()).then(|| UnmodeledProperty {
                itself: singleton_cached(&css_property),
                css_property,
                rule_ids,
            })
        })
        .collect()
}

pub(super) fn collect_unmodeled(root: &sm::Node, pass: CascadePass<'_>) -> UnmodeledDecisions {
    let properties = with_rules(
        unmodeled_css_properties(pass.table),
        pass.table,
        pass.tree.table_identity,
    );
    let mut out = UnmodeledDecisions::default();
    if !properties.is_empty() {
        collect_node(root, pass, &properties, &mut out);
    }
    out
}

fn collect_node(
    node: &sm::Node,
    pass: CascadePass<'_>,
    properties: &[UnmodeledProperty],
    out: &mut UnmodeledDecisions,
) {
    if let sm::Node::Element(element) = node
        && let Some(ctx) = pass.of(element)
    {
        let (winners, unresolved) = decide_element(element, ctx, properties);
        if !winners.is_empty() {
            out.winners.insert(element.id.clone(), winners);
        }
        if !unresolved.is_empty() {
            out.unresolved.insert(element.id.clone(), unresolved);
        }
    }
    for child in node.children() {
        collect_node(child, pass, properties, out);
    }
}

fn decide_element(
    element: &sm::Element,
    ctx: ElementCascadeCtx<'_>,
    properties: &[UnmodeledProperty],
) -> (Vec<sm::UnmodeledStyle>, Vec<sm::UnresolvedStyle>) {
    let mut winners = Vec::new();
    let mut unresolved = Vec::new();
    let mut animations = AnimationContest {
        inline: &ctx.tree.element(ctx.element).inline_animation_declarations,
        inline_possible: ctx.tree.element(ctx.element).inline_possible.style,
        winners: Vec::new(),
        unresolved_lanes: BTreeSet::new(),
    };
    for property in properties {
        let css_property = &property.css_property;
        let candidates = property.candidates();
        let lane = canonical_animation_property(css_property);
        let animation = lane == "animation" || lane.starts_with("animation-");
        match ctx.decide_simple(candidates) {
            Decision::Winner { from, rule_id, .. } if from.syntax != sm::StyleSyntax::UserAgent => {
                let style = unmodeled_style(css_property, from, ctx);
                if animation {
                    let rank = animation_winner_full_rank(
                        ctx.table,
                        ctx.tree.table_identity,
                        &rule_id,
                        css_property,
                    );
                    animations.winners.push((style, rank));
                } else {
                    winners.push(style);
                }
            }
            Decision::Unresolved {
                reason,
                winner_from,
                ..
            } => {
                if animation {
                    animations.unresolved_lanes.insert(lane.to_owned());
                }
                let from = winner_from.unwrap_or_else(|| sm::StyleSource {
                    syntax: sm::StyleSyntax::Stylesheet,
                    text: format!("{css_property}: unproven cascade winner"),
                    location: element.location.clone(),
                });
                unresolved.push(sm::UnresolvedStyle {
                    css_property: Some(css_property.clone()),
                    syntax: from.syntax,
                    text: from.text,
                    reason,
                    location: from.location,
                });
            }
            Decision::Winner { .. } | Decision::Absent => {}
        }
    }
    winners.extend(animations.surviving());
    (winners, unresolved)
}

fn unmodeled_style(
    css_property: &str,
    from: sm::StyleSource,
    ctx: ElementCascadeCtx<'_>,
) -> sm::UnmodeledStyle {
    let effect = dui_css::property_effects::classify(css_property);
    let timing = animation_timing_declaration_property(css_property)
        || crate::motion::is_list_property(css_property);
    sm::UnmodeledStyle {
        substituted_value: if css_property == "-webkit-line-clamp" {
            super::line_clamp::substituted_count(&from.text, ctx)
        } else {
            timing
                .then(|| substituted_animation_value(&from.text, ctx))
                .flatten()
        },
        css_property: css_property.to_owned(),
        syntax: from.syntax,
        text: from.text,
        affects_paint: effect.affects_paint,
        affects_layout: effect.affects_layout,
        location: from.location,
    }
}

/// CSS Cascade 5 + WHATWG Compat §3.4 + CSS Animations 1 §4.9 dominance among the
/// animation declarations of one element, so superseded rules (e.g. beaten by a higher
/// `animation: none`, `animation-name: none`, `animation` shorthand, or later unprefixed
/// alias) do not leak stale layout blockers. A lane is an animation property without its
/// prefix.
struct AnimationContest<'a> {
    inline: &'a [(String, String, bool)],
    inline_possible: bool,
    winners: Vec<(sm::UnmodeledStyle, Option<FullRank>)>,
    unresolved_lanes: BTreeSet<String>,
}

fn names_no_animation(style: &sm::UnmodeledStyle) -> bool {
    animation_entry_names_are_none(
        &style.css_property,
        &style.text,
        style.substituted_value.as_deref(),
    )
}

impl AnimationContest<'_> {
    /// The best rank of every lane whose winner is proven.
    fn best_ranks(&self) -> BTreeMap<&str, FullRank> {
        let sheets = self
            .winners
            .iter()
            .filter_map(|(style, rank)| Some((style.css_property.as_str(), (*rank)?)));
        let inline = self
            .inline
            .iter()
            .enumerate()
            .map(|(index, (property, _, important))| {
                (
                    property.as_str(),
                    inline_animation_full_rank(*important, index),
                )
            });
        let mut best = BTreeMap::new();
        for (property, rank) in sheets.chain(inline) {
            let lane = canonical_animation_property(property);
            if !self.unresolved_lanes.contains(lane) {
                let slot = best.entry(lane).or_insert(rank);
                *slot = rank.max(*slot);
            }
        }
        best
    }

    /// The rank of the winning `animation-name` when it is `none`.
    fn name_none_rank(&self, best_name: Option<FullRank>) -> Option<FullRank> {
        let is_name = |property: &str| canonical_animation_property(property) == "animation-name";
        let sheets = self
            .winners
            .iter()
            .filter(|(style, _)| is_name(&style.css_property) && names_no_animation(style))
            .filter_map(|(_, rank)| *rank);
        let inline = self
            .inline
            .iter()
            .enumerate()
            .filter(|(_, (property, value, _))| {
                is_name(property)
                    && animation_entry_names_are_none(
                        property,
                        &format!("{property}: {value}"),
                        None,
                    )
            })
            .map(|(index, (_, _, important))| inline_animation_full_rank(*important, index));
        sheets.chain(inline).find(|rank| Some(*rank) == best_name)
    }

    fn surviving(self) -> Vec<sm::UnmodeledStyle> {
        let best = self.best_ranks();
        let shorthand = best.get("animation").copied();
        let name_none = self.name_none_rank(best.get("animation-name").copied());
        let resolved = |lane: &str| !self.unresolved_lanes.contains(lane);
        let superseded = |lane: &str, rank: FullRank| {
            let below = |best: Option<FullRank>| best.is_some_and(|best| rank < best);
            below(best.get(lane).copied())
                || animation_shorthand_reset_longhand(lane) && resolved(lane) && below(shorthand)
                || lane == "animation" && resolved(lane) && below(name_none)
        };
        let name_above_shorthand = shorthand.is_some_and(|shorthand| {
            !resolved("animation-name")
                || self.winners.iter().any(|(style, rank)| {
                    canonical_animation_property(&style.css_property) == "animation-name"
                        && rank.is_none_or(|rank| rank > shorthand)
                        && !names_no_animation(style)
                })
        });
        let proven_none = |style: &sm::UnmodeledStyle| {
            let literal_none = custom_declaration_raw_text(&style.text)
                .is_some_and(|raw| raw.trim().eq_ignore_ascii_case("none"));
            let only_name = canonical_animation_property(&style.css_property) == "animation-name"
                || !name_above_shorthand && !self.inline_possible;
            animation_declaration_property(&style.css_property)
                && (literal_none || names_no_animation(style) && only_name)
        };
        self.winners
            .iter()
            .filter(|(style, rank)| {
                let lane = canonical_animation_property(&style.css_property);
                !rank.is_some_and(|rank| superseded(lane, rank)) && !proven_none(style)
            })
            .map(|(style, _)| style.clone())
            .collect()
    }
}

/// Whether the winner of a retired property is its initial value. `parent` holds the retired
/// properties recorded on the parent.
fn leaves_the_page_as_it_is(css_property: &str, text: &str, parent: &BTreeSet<String>) -> bool {
    use dui_css::retired::{Asks, changes_nothing, declaration_asks};
    changes_nothing(css_property, text)
        || declaration_asks(css_property, text) == Some(Asks::ParentValue)
            && !parent.contains(css_property)
}

/// Takes such inline winners off the element. The names returned still win over the sheets.
fn set_aside_initial_values(
    element: &mut sm::Element,
    parent: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    element.unmodeled_style.retain(|entry| {
        let keep = !leaves_the_page_as_it_is(&entry.css_property, &entry.text, parent);
        if !keep {
            names.insert(entry.css_property.clone());
        }
        keep
    });
    if !names.is_empty() {
        element.unresolved_style.retain(|entry| {
            !(entry.css_property.as_ref()).is_some_and(|name| names.contains(name))
        });
    }
    names
}

pub(super) fn apply_unmodeled_decisions(
    node: &mut sm::Node,
    parent: &BTreeSet<String>,
    unmodeled_decisions: &BTreeMap<String, Vec<sm::UnmodeledStyle>>,
    unresolved_decisions: &BTreeMap<String, Vec<sm::UnresolvedStyle>>,
    counts_by_property: &mut BTreeMap<String, u64>,
    degraded_elements: &mut u64,
) {
    let mut own = BTreeSet::new();
    if let sm::Node::Element(element) = node {
        let as_it_is = set_aside_initial_values(element, parent);
        let mut element_degraded = element
            .unmodeled_style
            .iter()
            .any(|entry| entry.affects_paint || entry.affects_layout);
        for existing in &element.unmodeled_style {
            *counts_by_property
                .entry(existing.css_property.clone())
                .or_insert(0) += 1;
        }
        if let Some(entries) = unmodeled_decisions.get(&element.id) {
            for entry in entries {
                if as_it_is.contains(&entry.css_property)
                    || leaves_the_page_as_it_is(&entry.css_property, &entry.text, parent)
                    || element
                        .unmodeled_style
                        .iter()
                        .any(|existing| existing.css_property == entry.css_property)
                {
                    continue;
                }
                *counts_by_property
                    .entry(entry.css_property.clone())
                    .or_insert(0) += 1;
                element.unmodeled_style.push(entry.clone());
                if entry.affects_paint || entry.affects_layout {
                    element_degraded = true;
                    element.unresolved_style.push(sm::UnresolvedStyle {
                        css_property: Some(entry.css_property.clone()),
                        syntax: entry.syntax,
                        text: entry.text.clone(),
                        reason: format!("unmodeled property {}", entry.css_property),
                        location: entry.location.clone(),
                    });
                }
            }
        }
        if let Some(entries) = unresolved_decisions.get(&element.id) {
            for entry in entries {
                if element.unresolved_style.iter().any(|existing| {
                    existing.css_property == entry.css_property
                        && existing.syntax == entry.syntax
                        && existing.text == entry.text
                        && existing.location == entry.location
                }) {
                    continue;
                }
                if entry.css_property.as_deref().is_none_or(|css_property| {
                    dui_css::property_effects::classify(css_property).degrades()
                }) {
                    element_degraded = true;
                }
                element.unresolved_style.push(entry.clone());
            }
        }
        element
            .unmodeled_style
            .sort_by(|left, right| left.css_property.cmp(&right.css_property));
        if element_degraded {
            *degraded_elements += 1;
        }
        let winners = element.unmodeled_style.iter();
        own.extend(winners.map(|entry| entry.css_property.clone()));
        let undecided = element.unresolved_style.iter();
        own.extend(undecided.filter_map(|entry| entry.css_property.clone()));
        own.retain(|name| dui_css::retired::is_retired(name));
    }
    for child in node.children_mut() {
        apply_unmodeled_decisions(
            child,
            &own,
            unmodeled_decisions,
            unresolved_decisions,
            counts_by_property,
            degraded_elements,
        );
    }
}
