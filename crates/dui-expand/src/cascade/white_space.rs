//! `white-space` and the longhands it stands for.

use super::animation_override::css_animation_may_override;
use super::candidates::Candidates;
use super::element_ctx::{CascadePass, ElementCascadeCtx};
use super::evidence::Decision;
use super::rule_lookup::{exact_rule_ids, rule_by_id};
use crate::cascade::inherit::font_state::InheritedContext;
use dui_core::source_model as sm;
use dui_css::value::white_space::{keyword, parts};
use std::collections::{BTreeMap, BTreeSet};

const PARTS: [&str; 2] = ["white-space-collapse", "text-wrap-mode"];

fn is_part(entry: &sm::UnmodeledStyle) -> bool {
    PARTS.contains(&entry.css_property.as_str())
}

/// CSS Text 4: white-space sets both collapse and wrapping. text-wrap and
/// text-wrap-mode compete for just the latter, white-space-collapse for just the
/// former. Project the result only once
/// the inherited collapse behavior is known, before visiting the children.
pub(super) struct WrapCascade<'a> {
    pub(super) pass: CascadePass<'a>,
    pub(super) pending: &'a mut BTreeMap<String, Vec<sm::UnmodeledStyle>>,
}

impl WrapCascade<'_> {
    pub(super) fn apply(
        &mut self,
        element: &mut sm::Element,
        context: &mut InheritedContext,
        parent: &InheritedContext,
    ) {
        let Some(entries) = self.pending.get_mut(&element.id) else {
            return;
        };
        if !entries.iter().any(is_part) {
            return;
        }
        let Some(ctx) = self.pass.of(element) else {
            return;
        };
        let record = ctx.tree.element(ctx.element);
        if record.inline_possible.style
            || record.attrs_open
            || element.unmodeled_style.iter().any(is_part)
        {
            return;
        }
        let property = sm::StyleProperty::WhiteSpace;
        let parts_in = |values: &InheritedContext| match values.get(&property) {
            Some((sm::StyleValue::Keyword { value }, _)) => parts(value),
            _ => None,
        };
        let Some(base) = parts_in(context) else {
            return;
        };
        let mut declarations = element.style.iter_mut().rev();
        let Some(declaration) = declarations.find(|d| d.property == property) else {
            return;
        };
        if declaration.when.is_some()
            || ["white-space", PARTS[0], PARTS[1]]
                .iter()
                .any(|name| css_animation_may_override(ctx, self.pass.settled_execution, name))
        {
            return;
        }
        let Some((winning, source)) = winning_parts(ctx, base, parts_in(parent)) else {
            return;
        };
        if let Some(from) = source {
            declaration.value = match keyword([&winning[0], &winning[1]]) {
                Some(value) => sm::StyleValue::Keyword {
                    value: value.into(),
                },
                None => sm::StyleValue::Unresolved {
                    text: from.text.clone(),
                    reason: "White-space combination has no model keyword".into(),
                    refinement: None,
                },
            };
            declaration.from = from;
            declaration.cascade = None;
            declaration.important = None;
            declaration.provenance = None;
            let winner = (declaration.value.clone(), declaration.from.clone());
            context.insert(property, winner);
            if matches!(declaration.value, sm::StyleValue::Unresolved { .. }) {
                return;
            }
        }
        entries.retain(|entry| !is_part(entry));
    }
}

/// The two longhands after their own cascade, and the last declaration that set one of them
/// alone. `None` when a longhand cannot be decided.
fn winning_parts(
    ctx: ElementCascadeCtx<'_>,
    base: [&str; 2],
    inherited: Option<[&'static str; 2]>,
) -> Option<([String; 2], Option<sm::StyleSource>)> {
    let mut winning = base.map(str::to_owned);
    let mut source = None;
    for (part, name) in PARTS.into_iter().enumerate() {
        let (value, from) = match decide(ctx, ["white-space", name]) {
            Decision::Absent => continue,
            Decision::Winner {
                declaration_css_property,
                ..
            } if declaration_css_property == "white-space" => continue,
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                from,
                ..
            } => (value, from),
            Decision::Winner {
                value: sm::StyleValue::Unresolved { text, .. },
                declaration_css_property,
                from,
                ..
            } if text.to_ascii_lowercase().contains("var(") => {
                let word = substituted_part(ctx, &declaration_css_property, name, &text, &from)?;
                (word, from)
            }
            Decision::Winner { .. } | Decision::Unresolved { .. } => return None,
        };
        winning[part] = match value.as_str() {
            "initial" => ["collapse", "wrap"][part].to_owned(),
            "inherit" | "unset" => inherited?[part].to_owned(),
            _ => value,
        };
        source = Some(from);
    }
    Some((winning, source))
}

/// Substitution happens on the winning declaration, before extracting the
/// mode from text-wrap. A computed-invalid inherited part behaves as unset.
fn substituted_part(
    ctx: ElementCascadeCtx<'_>,
    property: &str,
    name: &str,
    text: &str,
    from: &sm::StyleSource,
) -> Option<String> {
    use super::custom_properties::{Substitution, substitute_vars};
    let raw = match substitute_vars(text, ctx, &mut BTreeSet::new(), 0) {
        Substitution::Value {
            text,
            standalone: true,
            ..
        } => text,
        Substitution::Invalid => return Some("unset".into()),
        Substitution::Unknown | Substitution::Value { .. } => return None,
    };
    if dui_css::grammar::invalid_at_parse_time(property, &raw) || raw.trim().is_empty() {
        return Some("unset".into());
    }
    let expanded = dui_css::expand_declaration(property, &raw, false, from.clone());
    let part = expanded
        .longhands
        .into_iter()
        .chain(expanded.omitted_longhand_resets)
        .find(|longhand| longhand.css_property == name)?;
    if let sm::StyleValue::Keyword { value } = part.value {
        Some(value)
    } else {
        None
    }
}

fn decide(ctx: ElementCascadeCtx<'_>, names: [&str; 2]) -> Decision {
    let mut ids = BTreeSet::new();
    for name in names {
        let rule_ids = exact_rule_ids(ctx.table, ctx.tree.table_identity, name);
        ids.extend(rule_ids.iter().cloned());
    }
    ids.retain(|id| {
        rule_by_id(ctx.table, ctx.tree.table_identity, id)
            .is_none_or(|rule| !dui_css::rule_targets_pseudo_element(rule))
    });
    let ids: Vec<_> = ids.into_iter().collect();
    ctx.decide_simple(Candidates::listed(
        &ids,
        &names.map(str::to_owned).into_iter().collect(),
    ))
}
