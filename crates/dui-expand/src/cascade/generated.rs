//! Literal generated text belongs to the originating box. Never insert a DOM
//! child: that would change :empty, sibling paths and the source text inventory.
use super::{
    ClassEvidence, ElementTree, Rank, Tri, Viewport, contribution, rank, rule_state_uncached, sm,
    subject_mismatch,
};
use dui_css::syntax::ContentQuoteUse as QuoteUse;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

/// Index by a required class in the subject. Icon fonts frequently ship
/// thousands of rules even when a page uses just a handful of glyphs.
#[derive(Default)]
struct Index<'a> {
    common: Vec<Candidate>,
    classes: BTreeMap<&'a str, Vec<Candidate>>,
}

// A broad selector may match every host. Prepare its owner at most once,
// and avoid copying rules for unused icon classes.
struct Candidate {
    rule_index: usize,
    owner: OnceCell<Option<Box<sm::BuiltCssRule>>>,
}

fn owner_rule(rule: &sm::BuiltCssRule) -> Option<Box<sm::BuiltCssRule>> {
    pseudo_owner_rule(rule).map(|(_, owner)| owner)
}

/// Strip one trailing generated-content pseudo-element from the selector and
/// return its content slot together with the originating-element selector.
/// The cascade evaluator has no pseudo-element boxes: `before`, `after` and
/// `marker` all compete on their originating element here, while remaining
/// pseudo-elements or a parse error make the owner unproven.
pub(super) fn pseudo_owner_rule(rule: &sm::BuiltCssRule) -> Option<(usize, Box<sm::BuiltCssRule>)> {
    let mut owner = rule.clone();
    owner.declarations.clear();
    let subject = owner.selector_ast.compounds.last_mut()?;
    let pseudo = subject.pseudo_classes.pop()?;
    let slot = match pseudo.name.as_str() {
        "before" => 0,
        "after" => 1,
        "marker" => 2,
        _ => return None,
    };
    if pseudo.argument.is_some()
        || dui_css::rule_targets_pseudo_element(&owner)
        || owner.selector_ast.parse_error
    {
        return None;
    }
    Some((slot, Box::new(owner)))
}

fn side(name: &str) -> Option<usize> {
    match name {
        "before" => Some(0),
        "after" => Some(1),
        _ => None,
    }
}

struct Query<'a> {
    table: &'a sm::BuiltCssCascade,
    tree: &'a ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
    index: [Index<'a>; 2],
    properties: BTreeSet<String>,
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
                self.table,
                self.tree,
                element,
                self.viewport,
                self.scheme,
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

    fn visit(&self, node: &mut sm::Node) {
        if let sm::Node::Element(host) = node
            && let Some(&idx) = self.tree.by_id.get(&host.id)
        {
            let record = self.tree.element(idx);
            if !record.svg_namespace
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

fn quote_content_raw_text(value: &sm::StyleValue) -> Option<&str> {
    match value {
        sm::StyleValue::Keyword { value } => Some(value.as_str()),
        sm::StyleValue::Unresolved { text, .. } => Some(text.as_str()),
        sm::StyleValue::Token { resolved, .. } => {
            resolved.as_deref().and_then(quote_content_raw_text)
        }
        sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::Position { .. } => None,
    }
}

fn quote_content_use(value: &sm::StyleValue) -> QuoteUse {
    quote_content_raw_text(value).map_or(QuoteUse::Unknown, dui_css::syntax::content_quote_use)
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
    rule_index: usize,
    owner: OnceCell<Option<(usize, Box<sm::BuiltCssRule>)>>,
}

#[derive(Default)]
struct QuoteIndex<'a> {
    common: Vec<QuoteCandidate>,
    classes: BTreeMap<&'a str, Vec<QuoteCandidate>>,
}

struct QuoteScan<'a> {
    table: &'a sm::BuiltCssCascade,
    tree: &'a ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
    index: QuoteIndex<'a>,
    properties: BTreeSet<String>,
    pseudo_custom_rules: BTreeMap<String, [Vec<QuoteCandidate>; 3]>,
    unstrippable_pseudo_custom_props: BTreeSet<String>,
    animated_custom_props: BTreeSet<String>,
    any_supported_quote_candidate: bool,
    global_unknown: bool,
}

impl QuoteScan<'_> {
    fn resolve_pseudo_custom_var(&self, element: usize, slot: usize, raw: &str) -> QuoteUse {
        if self.pseudo_custom_rules.is_empty() && self.unstrippable_pseudo_custom_props.is_empty() {
            return match super::substitute_vars(
                raw,
                super::ElementCascadeCtx {
                    table: self.table,
                    tree: self.tree,
                    element,
                    viewport: self.viewport,
                    color_scheme: self.scheme,
                },
                &mut BTreeSet::new(),
                0,
            ) {
                super::Substitution::Value { text, .. } => {
                    dui_css::syntax::content_quote_use(&text)
                }
                super::Substitution::Invalid | super::Substitution::Unknown => QuoteUse::Unknown,
            };
        }
        let Some(inner) = standalone_var_inner(raw) else {
            return QuoteUse::Unknown;
        };
        let Some((name, fallback)) = super::split_var_content(inner) else {
            return QuoteUse::Unknown;
        };
        if !name.starts_with("--")
            || !dui_css::syntax::is_css_ident_with_escapes(name)
            || self.animated_custom_props.contains(name)
            || self.unstrippable_pseudo_custom_props.contains(name)
        {
            return QuoteUse::Unknown;
        }
        if let Some(slot_rules) = self.pseudo_custom_rules.get(name).map(|slots| &slots[slot]) {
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
                    return QuoteUse::Unknown;
                };
                let state = rule_state_uncached(
                    owner,
                    self.table.rules.len() + i,
                    self.table,
                    self.tree,
                    element,
                    self.viewport,
                    self.scheme,
                )
                .0;
                match state {
                    Tri::No => {}
                    Tri::Maybe => return QuoteUse::Unknown,
                    Tri::Yes => {
                        let value_use = super::custom_declaration_raw_text(&contribution.from.text)
                            .map_or(QuoteUse::Unknown, dui_css::syntax::content_quote_use);
                        yes.push((rank(self.table, rule, &contribution), value_use));
                    }
                }
            }
            if !yes.is_empty() {
                let Some(best) = yes.iter().map(|(priority, _)| *priority).max() else {
                    return QuoteUse::Unknown;
                };
                let mut result = QuoteUse::No;
                for (priority, value_use) in yes {
                    if priority != best {
                        continue;
                    }
                    match value_use {
                        QuoteUse::Yes => return QuoteUse::Yes,
                        QuoteUse::Unknown => result = QuoteUse::Unknown,
                        QuoteUse::No => {}
                    }
                }
                return result;
            }
        }
        // CSS Custom Properties 1 §2: no matching rule targets this pseudo-element for
        // `name`, so its value inherits directly from the originating element.
        match super::custom_property_value_for_substitution(
            self.table,
            self.tree,
            element,
            name,
            self.viewport,
            self.scheme,
        ) {
            super::CustomEnvironmentValue::Value { raw: inherited, .. } => {
                if inherited.to_ascii_lowercase().contains("var(") {
                    QuoteUse::Unknown
                } else {
                    dui_css::syntax::content_quote_use(&inherited)
                }
            }
            super::CustomEnvironmentValue::Missing | super::CustomEnvironmentValue::Invalid => {
                fallback
                    .filter(|text| !text.to_ascii_lowercase().contains("var("))
                    .map_or(QuoteUse::Unknown, dui_css::syntax::content_quote_use)
            }
            super::CustomEnvironmentValue::Unknown => QuoteUse::Unknown,
        }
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
        let Some(raw) = quote_content_raw_text(value) else {
            return QuoteUse::Unknown;
        };
        if !raw.to_ascii_lowercase().contains("var(") {
            return QuoteUse::Unknown;
        }
        self.resolve_pseudo_custom_var(element, slot, raw)
    }

    fn possible(&self, element: usize) -> bool {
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
                self.table,
                self.tree,
                element,
                self.viewport,
                self.scheme,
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
        let html_q = !record.svg_namespace && record.tag == "q";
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

    fn visit(&self, node: &sm::Node, out: &mut BTreeSet<String>) {
        if let sm::Node::Element(host) = node
            && let Some(&idx) = self.tree.by_id.get(&host.id)
        {
            let record = self.tree.element(idx);
            if !record.svg_namespace && self.possible(idx) {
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
fn quote_content_evidence(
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

pub(super) fn apply(
    root: &mut sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
) -> (BTreeSet<String>, bool) {
    let quote_evidence = quote_content_evidence(root, table, tree, viewport, scheme);
    let mut index = [Index::default(), Index::default()];
    let mut has_content = false;
    for (i, rule) in table.rules.iter().enumerate() {
        let Some(subject) = rule.selector_ast.compounds.last() else {
            continue;
        };
        for pseudo in &subject.pseudo_classes {
            let Some(slot) = side(&pseudo.name) else {
                continue;
            };
            if rule
                .declarations
                .iter()
                .all(|d| d.css_property == "box-sizing")
            {
                continue;
            }
            has_content |= rule
                .declarations
                .iter()
                .any(|d| d.css_property == "content");
            let candidate = Candidate {
                rule_index: i,
                owner: OnceCell::new(),
            };
            if let Some(name) = subject.classes.first() {
                index[slot].classes.entry(name).or_default().push(candidate);
            } else {
                index[slot].common.push(candidate);
            }
        }
    }
    if has_content {
        Query {
            table,
            tree,
            viewport,
            scheme,
            index,
            properties: BTreeSet::from(["content".into()]),
        }
        .visit(root);
    }
    quote_evidence
}
