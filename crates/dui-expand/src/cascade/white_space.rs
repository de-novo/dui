//! `white-space` and the longhands it stands for.

use super::animation_override::css_animation_may_override;
use super::candidates::Candidates;
use super::decide_simple::decide_simple;
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::Decision;
use super::rule_lookup::{exact_rule_ids, rule_by_id};
use crate::cascade::inherit::font_state::InheritedContext;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

/// The two longhands of a `white-space` keyword: what happens to white space, and whether
/// lines wrap (CSS Text 4 §3).
const WHITE_SPACE_PARTS: [(&str, &str, &str); 6] = [
    ("normal", "collapse", "wrap"),
    ("nowrap", "collapse", "nowrap"),
    ("pre", "preserve", "nowrap"),
    ("pre-wrap", "preserve", "wrap"),
    ("pre-line", "preserve-breaks", "wrap"),
    ("break-spaces", "break-spaces", "wrap"),
];

// CSS Text 4: white-space sets both collapse and wrapping. text-wrap and
// text-wrap-mode compete for just the latter, white-space-collapse for just the
// former. Project the result only once
// the inherited collapse behavior is known, before visiting the children.
pub(super) struct WrapCascade<'a> {
    pub(super) table: &'a sm::BuiltCssCascade,
    pub(super) tree: &'a ElementTree,
    pub(super) settled: bool,
    pub(super) pending: &'a mut BTreeMap<String, Vec<sm::UnmodeledStyle>>,
}

impl WrapCascade<'_> {
    pub(super) fn apply(
        &mut self,
        element: &mut sm::Element,
        context: &mut InheritedContext,
        parent: &InheritedContext,
        viewport: Option<Viewport>,
        color_scheme: Option<sm::ColorScheme>,
    ) {
        let Some(entries) = self.pending.get_mut(&element.id) else {
            return;
        };
        const PARTS: [&str; 2] = ["white-space-collapse", "text-wrap-mode"];
        let is_part = |entry: &sm::UnmodeledStyle| PARTS.contains(&entry.css_property.as_str());
        if !entries.iter().any(is_part) {
            return;
        }
        let Some(&index) = self.tree.by_id.get(&element.id) else {
            return;
        };
        let record = self.tree.element(index);
        if record.inline_style_possible
            || record.attrs_open
            || element.unmodeled_style.iter().any(is_part)
        {
            return;
        }
        let property = sm::StyleProperty::WhiteSpace;
        let Some((sm::StyleValue::Keyword { value: base }, _)) = context.get(&property) else {
            return;
        };
        let Some(decl) = element
            .style
            .iter_mut()
            .rev()
            .find(|d| d.property == property)
        else {
            return;
        };
        if decl.when.is_some() {
            return;
        }
        let decide = |names: &[&str]| {
            let mut ids = BTreeSet::new();
            for name in names {
                ids.extend(
                    exact_rule_ids(self.table, self.tree.table_identity, name)
                        .iter()
                        .cloned(),
                );
            }
            ids.retain(|id| {
                rule_by_id(self.table, self.tree.table_identity, id)
                    .is_none_or(|rule| !dui_css::rule_targets_pseudo_element(rule))
            });
            decide_simple(
                ElementCascadeCtx {
                    table: self.table,
                    tree: self.tree,
                    element: index,
                    viewport,
                    color_scheme,
                },
                Candidates::listed(
                    &ids.into_iter().collect::<Vec<_>>(),
                    &names.iter().map(|s| s.to_string()).collect(),
                ),
            )
        };
        if ["white-space", PARTS[0], PARTS[1]].iter().any(|name| {
            css_animation_may_override(
                ElementCascadeCtx {
                    table: self.table,
                    tree: self.tree,
                    element: index,
                    viewport,
                    color_scheme,
                },
                self.settled,
                name,
            )
        }) {
            return;
        }
        let parts = |keyword: &str| {
            WHITE_SPACE_PARTS
                .into_iter()
                .find(|(name, _, _)| *name == keyword)
                .map(|(_, collapse, mode)| [collapse, mode])
        };
        let Some(base) = parts(base) else {
            return;
        };
        let mut result = base.map(str::to_owned);
        let mut source = None;
        for (part, name) in PARTS.into_iter().enumerate() {
            let (value, from) = match decide(&["white-space", name]) {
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
                Decision::Winner { .. } | Decision::Unresolved { .. } => return,
            };
            result[part] = match value.as_str() {
                "initial" => ["collapse", "wrap"][part].to_owned(),
                "inherit" | "unset" => {
                    let inherited = match parent.get(&property) {
                        Some((sm::StyleValue::Keyword { value }, _)) => parts(value),
                        _ => None,
                    };
                    let Some(inherited) = inherited else {
                        return;
                    };
                    inherited[part].to_owned()
                }
                _ => value,
            };
            source = Some(from);
        }
        if let Some(from) = source {
            let Some((keyword, _, _)) = WHITE_SPACE_PARTS
                .into_iter()
                .find(|(_, collapse, mode)| result[0] == *collapse && result[1] == *mode)
            else {
                return;
            };
            decl.value = sm::StyleValue::Keyword {
                value: keyword.into(),
            };
            decl.from = from;
            decl.cascade = None;
            decl.important = None;
            decl.provenance = None;
            context.insert(property, (decl.value.clone(), decl.from.clone()));
        }
        entries.retain(|entry| !is_part(entry));
    }
}
