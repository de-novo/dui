//! Which rules can decide the quotes that a content value uses.

use crate::cascade::contribution::{Rank, contribution};
use crate::cascade::custom_properties::{self, Substitution};
use crate::cascade::element_ctx::ElementCascadeCtx;
use crate::cascade::element_tree::ElementTree;
use crate::cascade::evidence::{ClassEvidence, Tri};
use crate::cascade::generated_tags::pseudo_owner_rule;
use crate::cascade::precedence::rank;
use crate::cascade::rule_state::rule_state_uncached;
use crate::cascade::subject_index::subject_mismatch;
use crate::cascade::value_text::raw_text;
use crate::cascade::value_text::{self, CustomEnvironmentValue};
use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_css::syntax::ContentQuoteUse as QuoteUse;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

fn quote_content_use(value: &sm::StyleValue) -> QuoteUse {
    raw_text(value).map_or(QuoteUse::Unknown, dui_css::syntax::content_quote_use)
}

fn standalone_var_inner(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    if trimmed.len() < 5 || !trimmed[..4].eq_ignore_ascii_case("var(") || !trimmed.ends_with(')') {
        return None;
    }
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in trimmed.char_indices().skip(3) {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if character == mark {
                quote = None;
            }
            continue;
        }
        match character {
            '"' | '\'' => quote = Some(character),
            '(' => depth += 1,
            ')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return (index == trimmed.len() - 1).then_some(&trimmed[4..index]);
                }
            }
            _ => {}
        }
    }
    None
}

struct QuoteCandidate {
    pub(super) rule_index: usize,
    pub(super) owner: OnceCell<Option<(usize, Box<sm::BuiltCssRule>)>>,
}

#[derive(Default)]
struct QuoteIndex<'a> {
    pub(super) common: Vec<QuoteCandidate>,
    pub(super) classes: BTreeMap<&'a str, Vec<QuoteCandidate>>,
}

struct QuoteScan<'a> {
    pub(super) table: &'a sm::BuiltCssCascade,
    pub(super) tree: &'a ElementTree,
    pub(super) viewport: Option<Viewport>,
    pub(super) scheme: Option<sm::ColorScheme>,
    pub(super) index: QuoteIndex<'a>,
    pub(super) properties: BTreeSet<String>,
    pseudo_custom_rules: BTreeMap<String, [Vec<QuoteCandidate>; 3]>,
    unstrippable_pseudo_custom_props: BTreeSet<String>,
    animated_custom_props: BTreeSet<String>,
    any_supported_quote_candidate: bool,
    global_unknown: bool,
}

impl QuoteScan<'_> {
    fn resolve_pseudo_custom_var(&self, element: usize, slot: usize, raw: &str) -> QuoteUse {
        if self.pseudo_custom_rules.is_empty() && self.unstrippable_pseudo_custom_props.is_empty() {
            return match custom_properties::substitute_vars(
                raw,
                self.element_ctx(element),
                &mut BTreeSet::new(),
                0,
            ) {
                Substitution::Value { text, .. } => dui_css::syntax::content_quote_use(&text),
                Substitution::Invalid | Substitution::Unknown => QuoteUse::Unknown,
            };
        }
        let Some(inner) = standalone_var_inner(raw) else {
            return QuoteUse::Unknown;
        };
        let Some((name, fallback)) = custom_properties::split_var_content(inner) else {
            return QuoteUse::Unknown;
        };
        if !name.starts_with("--")
            || !dui_css::syntax::is_css_ident_with_escapes(name)
            || self.animated_custom_props.contains(name)
            || self.unstrippable_pseudo_custom_props.contains(name)
        {
            return QuoteUse::Unknown;
        }
        if let Some(own) = self
            .pseudo_custom_rules
            .get(name)
            .and_then(|slots| self.pseudo_custom_declared(element, name, &slots[slot]))
        {
            return own;
        }
        // CSS Custom Properties 1 §2: no matching rule targets this pseudo-element for
        // `name`, so its value inherits directly from the originating element.
        match custom_properties::custom_property_value_for_substitution(
            self.element_ctx(element),
            name,
        ) {
            CustomEnvironmentValue::Value { raw: inherited, .. } => {
                if inherited.to_ascii_lowercase().contains("var(") {
                    QuoteUse::Unknown
                } else {
                    dui_css::syntax::content_quote_use(&inherited)
                }
            }
            CustomEnvironmentValue::Missing | CustomEnvironmentValue::Invalid => fallback
                .filter(|text| !text.to_ascii_lowercase().contains("var("))
                .map_or(QuoteUse::Unknown, dui_css::syntax::content_quote_use),
            CustomEnvironmentValue::Unknown => QuoteUse::Unknown,
        }
    }

    pub(super) fn element_ctx(&self, element: usize) -> ElementCascadeCtx<'_> {
        ElementCascadeCtx {
            table: self.table,
            tree: self.tree,
            element,
            viewport: self.viewport,
            color_scheme: self.scheme,
        }
    }

    /// The quotes of the value the pseudo-element's own rules give the property, or `None`
    /// when no rule declares it.
    fn pseudo_custom_declared(
        &self,
        element: usize,
        name: &str,
        slot_rules: &[QuoteCandidate],
    ) -> Option<QuoteUse> {
        let prop_set = BTreeSet::from([name.to_owned()]);
        let mut yes: Vec<(Rank, QuoteUse)> = Vec::new();
        for candidate in slot_rules {
            let i = candidate.rule_index;
            let rule = &self.table.rules[i];
            if subject_mismatch(&rule.selector_ast, self.tree, element, 0) {
                continue;
            }
            let Some(contribution) = contribution(rule, &prop_set, None) else {
                continue;
            };
            let Some((_, owner)) = candidate.owner.get().and_then(Option::as_ref) else {
                return Some(QuoteUse::Unknown);
            };
            let state =
                rule_state_uncached(owner, self.table.rules.len() + i, self.element_ctx(element)).0;
            match state {
                Tri::No => {}
                Tri::Maybe => return Some(QuoteUse::Unknown),
                Tri::Yes => {
                    let value_use =
                        value_text::custom_declaration_raw_text(&contribution.from.text)
                            .map_or(QuoteUse::Unknown, dui_css::syntax::content_quote_use);
                    yes.push((rank(self.table, rule, &contribution), value_use));
                }
            }
        }
        let best = yes.iter().map(|(priority, _)| *priority).max()?;
        let mut result = QuoteUse::No;
        for (_, value_use) in yes.iter().filter(|(priority, _)| *priority == best) {
            match value_use {
                QuoteUse::Yes => return Some(QuoteUse::Yes),
                QuoteUse::Unknown => result = QuoteUse::Unknown,
                QuoteUse::No => {}
            }
        }
        Some(result)
    }

    fn resolved_quote_content_use(
        &self,
        element: usize,
        slot: usize,
        value: &sm::StyleValue,
    ) -> QuoteUse {
        let direct = quote_content_use(value);
        if direct != QuoteUse::Unknown {
            return direct;
        }
        let Some(raw) = raw_text(value) else {
            return QuoteUse::Unknown;
        };
        if !raw.to_ascii_lowercase().contains("var(") {
            return QuoteUse::Unknown;
        }
        self.resolve_pseudo_custom_var(element, slot, raw)
    }

    pub(super) fn possible(&self, element: usize) -> bool {
        if self.global_unknown {
            return true;
        }
        let record = self.tree.element(element);
        let classes = match &record.classes {
            ClassEvidence::Closed(classes) => Some(classes),
            ClassEvidence::Finite { yes, maybe } if maybe.is_empty() => Some(yes),
            ClassEvidence::Finite { .. } | ClassEvidence::PartiallyKnown(_) => None,
        };
        let Some(classes) = classes else {
            // The class index is only a performance structure. When class membership
            // is open we cannot enumerate the missing classes, so a quote-capable
            // pseudo rule anywhere remains possible on this host.
            return self.any_supported_quote_candidate;
        };
        let rules = self.index.common.iter().chain(
            classes
                .iter()
                .filter_map(|name| self.index.classes.get(name.as_str()))
                .flatten(),
        );
        let mut yes: [Vec<(Rank, QuoteUse)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        for candidate in rules {
            let i = candidate.rule_index;
            let rule = &self.table.rules[i];
            if subject_mismatch(&rule.selector_ast, self.tree, element, 0) {
                continue;
            }
            let Some(contribution) = contribution(rule, &self.properties, None) else {
                continue;
            };
            let Some((slot, owner)) = candidate.owner.get().and_then(Option::as_ref) else {
                if quote_content_use(&contribution.value).creates_quote() {
                    return true;
                }
                continue;
            };
            let use_ = self.resolved_quote_content_use(element, *slot, &contribution.value);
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
            match state {
                Tri::No => {}
                Tri::Maybe => {
                    if use_.creates_quote() {
                        return true;
                    }
                }
                Tri::Yes => {
                    yes[*slot].push((rank(self.table, rule, &contribution), use_));
                }
            }
        }
        // HTML Standard 15.3.4 expects q::before/after to generate open/close
        // quotes in the UA origin. Those rules are not part of the embedded UA
        // cascade because `content` is otherwise unmodeled; represent them here
        // as the lowest-origin fallback, not as positive generated text.
        let html_q = !record.namespace.is_svg() && record.tag == "q";
        yes.into_iter().enumerate().any(|(slot, candidates)| {
            if candidates.is_empty() {
                return html_q && slot < 2;
            }
            let Some(best) = candidates.iter().map(|(priority, _)| *priority).max() else {
                return false;
            };
            candidates
                .iter()
                .filter(|(priority, _)| *priority == best)
                .any(|(_, use_)| use_.creates_quote())
        })
    }

    pub(super) fn visit(&self, node: &sm::Node, out: &mut BTreeSet<String>) {
        if let sm::Node::Element(host) = node
            && let Some(&idx) = self.tree.by_id.get(&host.id)
        {
            let record = self.tree.element(idx);
            if !record.namespace.is_svg() && self.possible(idx) {
                out.insert(host.id.clone());
            }
        }
        for child in node.children() {
            self.visit(child, out);
        }
    }
}

/// Elements whose before/after/marker generated content can contain a quote
/// keyword, plus whether the negative proof itself is unavailable. A content
/// value that is only uncertain counts as possible: the layout proof may use
/// the set only as an absence proof, never as positive generated text.
pub(super) fn quote_content_evidence(
    root: &sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
) -> (BTreeSet<String>, bool) {
    let properties = BTreeSet::from(["content".into()]);
    let mut index = QuoteIndex::default();
    let mut pseudo_custom_rules: BTreeMap<String, [Vec<QuoteCandidate>; 3]> = BTreeMap::new();
    let mut unstrippable_pseudo_custom_props = BTreeSet::new();
    let mut any_supported_quote_candidate = false;
    // CSS Content 3 gives `content` discrete animation type. Keyframe values are
    // not represented in the built cascade, so any possibly animated `content`
    // (or an incomplete keyframe property census) closes the negative proof.
    let mut global_unknown = table.keyframes.iter().any(|frame| {
        frame.properties_unknown
            || frame
                .properties
                .iter()
                .any(|property| property == "content")
    });
    let animated_custom_props: BTreeSet<String> = table
        .keyframes
        .iter()
        .flat_map(|frame| frame.properties.iter())
        .filter(|property| property.starts_with("--"))
        .cloned()
        .collect();
    for (i, rule) in table.rules.iter().enumerate() {
        let targets_pseudo = dui_css::rule_targets_pseudo_element(rule);
        let owner = targets_pseudo.then(|| pseudo_owner_rule(rule)).flatten();
        if targets_pseudo {
            for declaration in &rule.declarations {
                if !declaration.css_property.starts_with("--") {
                    continue;
                }
                if let Some((slot, ref owner_rule)) = owner {
                    let cell = OnceCell::new();
                    let _ = cell.set(Some((slot, owner_rule.clone())));
                    pseudo_custom_rules
                        .entry(declaration.css_property.clone())
                        .or_default()[slot]
                        .push(QuoteCandidate {
                            rule_index: i,
                            owner: cell,
                        });
                } else {
                    unstrippable_pseudo_custom_props.insert(declaration.css_property.clone());
                }
            }
        }
        let Some(contribution) = contribution(rule, &properties, None) else {
            continue;
        };
        let use_ = quote_content_use(&contribution.value);
        if owner.is_some() {
            any_supported_quote_candidate |= use_.creates_quote();
            let cell = OnceCell::new();
            let _ = cell.set(owner);
            let candidate = QuoteCandidate {
                rule_index: i,
                owner: cell,
            };
            if let Some(name) = rule
                .selector_ast
                .compounds
                .last()
                .and_then(|subject| subject.classes.first())
            {
                index.classes.entry(name).or_default().push(candidate);
            } else {
                index.common.push(candidate);
            }
        } else if use_.creates_quote() && targets_pseudo {
            // A pseudo-element whose originating selector cannot be stripped is
            // not assignable to one host here. Keep every negative proof closed.
            global_unknown = true;
        }
    }
    let scan = QuoteScan {
        table,
        tree,
        viewport,
        scheme,
        index,
        properties,
        pseudo_custom_rules,
        unstrippable_pseudo_custom_props,
        animated_custom_props,
        any_supported_quote_candidate,
        global_unknown,
    };
    let mut elements = BTreeSet::new();
    scan.visit(root, &mut elements);
    (elements, global_unknown)
}
